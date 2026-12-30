//! Telegram long polling. Telegram has no embeds, so cards become HTML messages.

use std::sync::Arc;
use std::time::Duration;

use needle_discord_metacog::card::{Card, FOOTER};
use needle_discord_metacog::MetacogAssistantEngine;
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
    let mut out = format!("<b>{}</b>\n{}", escape(card.title), escape(&card.body));
    for (name, value) in &card.fields {
        out.push_str(&format!("\n\n<b>{}</b>\n{}", escape(name), escape(value)));
    }
    out.push_str(&format!("\n\n<i>{}</i>", escape(FOOTER)));
    out
}

/// Returns the text to reflect on, or `None` when the bot should stay silent.
/// An empty string asks for help.
fn command_text<'a>(text: &'a str, private: bool, username: &str) -> Option<&'a str> {
    if !text.starts_with('/') {
        return private.then_some(text);
    }
    let (command, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let (command, target) = command.split_once('@').unwrap_or((command, username));
    if !target.eq_ignore_ascii_case(username) {
        return None;
    }
    match command {
        "/reflect" => Some(rest),
        "/start" | "/help" => Some(""),
        _ => private.then_some(""),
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

pub async fn run(token: String, engine: Arc<MetacogAssistantEngine>) {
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
    println!("telegram: ready as @{}", me.username);

    let mut offset = 0i64;
    loop {
        let request = serde_json::json!({
            "offset": offset, "timeout": 30, "allowed_updates": ["message"]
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
            let Some(message) = update.message else { continue };
            let Some(text) = message.text.as_deref() else { continue };
            let private = message.chat.kind == "private";
            let Some(input) = command_text(text, private, &me.username) else {
                continue;
            };
            let user = message.from.map_or(0, |u| u.id);
            let session = format!("telegram:{}:{user}", message.chat.id);
            let card = Card::reflect(&engine, &session, input);
            let body = serde_json::json!({
                "chat_id": message.chat.id, "text": render(&card), "parse_mode": "HTML"
            });
            if let Err(e) = call::<serde_json::Value>(&http, &token, "sendMessage", body).await {
                eprintln!("telegram: reply failed: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_routed() {
        assert_eq!(command_text("/reflect a rule", false, "me_bot"), Some("a rule"));
        assert_eq!(command_text("/reflect@Me_Bot x", false, "me_bot"), Some("x"));
        assert_eq!(command_text("/reflect@other_bot x", false, "me_bot"), None);
        assert_eq!(command_text("just chatting", false, "me_bot"), None);
        assert_eq!(command_text("just me", true, "me_bot"), Some("just me"));
        assert_eq!(command_text("/start", true, "me_bot"), Some(""));
    }

    #[test]
    fn html_is_escaped() {
        let card = Card {
            title: "T",
            body: "<b>&".into(),
            fields: Vec::new(),
        };
        assert!(render(&card).contains("&lt;b&gt;&amp;"));
    }
}
