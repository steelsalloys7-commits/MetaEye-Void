//! Telegram long polling. Telegram has no embeds, so cards become HTML messages.

use std::sync::Arc;
use std::time::Duration;

use needle_discord_metacog::card::{Card, FOOTER};
use needle_discord_metacog::flow::{Flow, COMMANDS};
use serde::de::DeserializeOwned;
use serde::Deserialize;

#[derive(Deserialize)]
struct ApiReply<T> {
    ok: bool,
    result: Option<T>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct Update {
    update_id: i64,
    message: Option<Message>,
    callback_query: Option<Callback>,
}

#[derive(Deserialize)]
struct Callback {
    id: String,
    from: User,
    data: Option<String>,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    chat: Chat,
    from: Option<User>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct Chat {
    id: i64,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct User {
    id: i64,
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn render(card: &Card) -> String {
    let mut out = format!("<b>{}</b>\n{}", escape(&card.title), escape(&card.body));
    for (name, value) in &card.fields {
        out.push_str(&format!("\n\n<b>{}</b>\n{}", escape(name), escape(value)));
    }
    out.push_str(&format!("\n\n<i>{}</i>", escape(FOOTER)));
    out
}

/// Returns (command, argument), or `None` when the bot should stay silent.
fn parse<'a>(text: &'a str, private: bool, username: &str) -> Option<(&'a str, &'a str)> {
    let Some(rest) = text.strip_prefix('/') else {
        return private.then_some(("answer", text));
    };
    let (command, arg) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let (command, target) = command.split_once('@').unwrap_or((command, username));
    if !target.eq_ignore_ascii_case(username) {
        return None;
    }
    let known = COMMANDS.iter().any(|(name, _)| *name == command);
    // In groups, leave other bots' commands alone.
    (known || private).then_some((command, arg))
}

async fn send(http: &reqwest::Client, token: &str, chat: i64, card: Card) {
    let mut body = serde_json::json!({
        "chat_id": chat, "text": render(&card), "parse_mode": "HTML"
    });
    if !card.buttons.is_empty() {
        let rows: Vec<_> = card
            .buttons
            .iter()
            .map(|(label, id)| serde_json::json!([{ "text": label, "callback_data": id }]))
            .collect();
        body["reply_markup"] = serde_json::json!({ "inline_keyboard": rows });
    }
    if let Err(e) = call::<serde_json::Value>(http, token, "sendMessage", body).await {
        eprintln!("telegram: reply failed: {e}");
    }
}

async fn call<T: DeserializeOwned>(
    http: &reqwest::Client,
    token: &str,
    method: &str,
    body: serde_json::Value,
) -> Result<T, String> {
    let url = format!("https://api.telegram.org/bot{token}/{method}");
    // `without_url` keeps the token out of error messages and logs.
    let reply: ApiReply<T> = http
        .post(url)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?
        .json()
        .await
        .map_err(|e| e.without_url().to_string())?;
    match (reply.ok, reply.result) {
        (true, Some(result)) => Ok(result),
        _ => Err(reply.description.unwrap_or_else(|| "request failed".into())),
    }
}

pub async fn run(token: String, flow: Arc<Flow>) {
    #[derive(Deserialize)]
    struct Me {
        username: String,
    }

    let http = match reqwest::Client::builder().timeout(Duration::from_secs(40)).build() {
        Ok(http) => http,
        Err(e) => return eprintln!("telegram: {e}"),
    };
    let me: Me = match call(&http, &token, "getMe", serde_json::json!({})).await {
        Ok(me) => me,
        Err(e) => return eprintln!("telegram: stopped: {e}"),
    };
    let commands: Vec<_> = COMMANDS
        .iter()
        .map(|(name, description)| serde_json::json!({ "command": name, "description": description }))
        .collect();
    let body = serde_json::json!({ "commands": commands });
    if let Err(e) = call::<bool>(&http, &token, "setMyCommands", body).await {
        eprintln!("telegram: command menu not set: {e}");
    }
    println!("telegram: ready as @{}", me.username);

    let mut offset = 0i64;
    loop {
        let request = serde_json::json!({
            "offset": offset, "timeout": 30, "allowed_updates": ["message", "callback_query"]
        });
        let updates: Vec<Update> = match call(&http, &token, "getUpdates", request).await {
            Ok(updates) => updates,
            Err(e) => {
                eprintln!("telegram: {e}; retrying in 5 s");
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
        };
        for update in updates {
            offset = update.update_id + 1;
            if let Some(press) = update.callback_query {
                let body = serde_json::json!({ "callback_query_id": press.id });
                if let Err(e) = call::<bool>(&http, &token, "answerCallbackQuery", body).await {
                    eprintln!("telegram: {e}");
                }
                if let (Some(data), Some(message)) = (press.data, press.message) {
                    let session = format!("telegram:{}:{}", message.chat.id, press.from.id);
                    let card = flow.press(&session, &data);
                    send(&http, &token, message.chat.id, card).await;
                }
                continue;
            }
            let Some(message) = update.message else { continue };
            let Some(text) = message.text.as_deref() else { continue };
            let private = message.chat.kind == "private";
            let Some((command, arg)) = parse(text, private, &me.username) else {
                continue;
            };
            let user = message.from.map_or(0, |u| u.id);
            let session = format!("telegram:{}:{user}", message.chat.id);
            let card = flow.command(&session, command, arg);
            send(&http, &token, message.chat.id, card).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_routed() {
        assert_eq!(parse("/answer a rule", false, "me_bot"), Some(("answer", "a rule")));
        assert_eq!(parse("/back@Me_Bot", false, "me_bot"), Some(("back", "")));
        assert_eq!(parse("/back@other_bot", false, "me_bot"), None);
        assert_eq!(parse("/unknown", false, "me_bot"), None);
        assert_eq!(parse("just chatting", false, "me_bot"), None);
        assert_eq!(parse("my answer", true, "me_bot"), Some(("answer", "my answer")));
    }

    #[test]
    fn html_is_escaped() {
        let card = Card {
            title: "T".into(),
            body: "<b>&".into(),
            fields: Vec::new(),
            buttons: Vec::new(),
        };
        assert!(render(&card).contains("&lt;b&gt;&amp;"));
    }
}
