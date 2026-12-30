//! Question-and-answer tree shared by both bots. To change what the bot asks, edit `NODES`.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::card::{Card, MAX_INPUT_CHARS};
use crate::MAX_SESSIONS;

/// (command, description), in the order shown to users.
pub const COMMANDS: [(&str, &str); 6] = [
    ("start", "Choose a topic"),
    ("answer", "Answer the current question"),
    ("back", "Go back one question"),
    ("summary", "Show your answers so far"),
    ("stop", "End and forget this session"),
    ("help", "How it works"),
];

const TOPICS: [(&str, &str); 4] = [
    ("Stuck on a task", "stuck"),
    ("Make a decision", "decide"),
    ("Check a belief", "belief"),
    ("Lost focus", "focus"),
];

/// Kept short so a full summary fits one message on both platforms.
const SUMMARY_ANSWER_CHARS: usize = 100;

enum Next {
    /// Free text, then continue at this node.
    Text(&'static str),
    /// Pick one button; each leads to its own node.
    Choice(&'static [(&'static str, &'static str)]),
}

struct Node {
    id: &'static str,
    question: &'static str,
    next: Next,
}

const END: &str = "end";
/// Every path finishes on this question.
const LAST: &str = "step";

macro_rules! text {
    ($id:expr, $q:expr, $next:expr) => {
        Node { id: $id, question: $q, next: Next::Text($next) }
    };
}
macro_rules! choice {
    ($id:expr, $q:expr, $opts:expr) => {
        Node { id: $id, question: $q, next: Next::Choice($opts) }
    };
}

const NODES: &[Node] = &[
    text!("stuck", "What are you trying to get done?", "stuck.where"),
    text!("stuck.where", "Where exactly do you stop?", "stuck.clear"),
    choice!("stuck.clear", "Do you know what the next step is?", &[("Yes", "stuck.why"), ("No", "stuck.missing")]),
    text!("stuck.why", "What makes that step hard to start?", "step"),
    text!("stuck.missing", "What information or help is missing?", "step"),
    text!("decide", "What do you need to decide?", "decide.options"),
    text!("decide.options", "What are your options?", "decide.matters"),
    text!("decide.matters", "What matters most in this choice?", "decide.lean"),
    choice!("decide.lean", "Are you already leaning one way?", &[("Yes", "decide.risk"), ("No", "decide.friend")]),
    text!("decide.risk", "What could make that option a mistake?", "step"),
    text!("decide.friend", "What would you advise a friend in your place?", "step"),
    text!("belief", "State the rule or belief in one sentence.", "belief.source"),
    text!("belief.source", "Where did it come from?", "belief.for"),
    text!("belief.for", "What evidence supports it?", "belief.against"),
    text!("belief.against", "What evidence goes against it?", "belief.still"),
    choice!("belief.still", "Does it still help you today?", &[("Yes", "belief.limit"), ("Partly", "belief.rewrite"), ("No", "belief.rewrite")]),
    text!("belief.limit", "When would it stop helping?", "step"),
    text!("belief.rewrite", "How would you rewrite it so it fits now?", "step"),
    text!("focus", "What was your main goal?", "focus.pull"),
    text!("focus.pull", "What pulled you away?", "focus.keep"),
    choice!("focus.keep", "Is that side track worth keeping?", &[("Park it", "focus.when"), ("Drop it", "step")]),
    text!("focus.when", "When will you come back to it?", "step"),
    text!("step", "What is one step you can take in the next 10 minutes?", END),
];

fn node(id: &str) -> Option<&'static Node> {
    NODES.iter().find(|n| n.id == id)
}

#[derive(Default)]
struct Session {
    at: &'static str,
    /// (node answered, answer)
    trail: Vec<(&'static str, String)>,
}

#[derive(Default)]
pub struct Flow {
    sessions: Mutex<HashMap<String, Session>>,
}

fn card(title: &str, body: &str) -> Card {
    Card { title: title.into(), body: body.into(), fields: Vec::new(), buttons: Vec::new() }
}

/// The typed keyword of a topic or choice is its lowercase name.
fn keywords<'a>(words: impl Iterator<Item = &'a str>) -> String {
    words.map(str::to_lowercase).collect::<Vec<_>>().join(", ")
}

fn topic_keywords() -> String {
    keywords(TOPICS.iter().map(|t| t.1))
}

/// Appends the block telling the user what can be sent now.
fn with_next(mut c: Card, reply: String, commands: &str) -> Card {
    c.fields.push(("Next".into(), format!("{reply}\nCommands: {commands}")));
    c
}

/// One topic's questions, in order, with where each choice leads.
fn outline(start: &str) -> String {
    let question = |id: &str| node(id).map_or("", |n| n.question);
    let mut lines = Vec::new();
    let mut at = start;
    while let Some(n) = node(at).filter(|n| n.id != LAST) {
        lines.push(format!("{}. {}", lines.len() + 1, n.question));
        match n.next {
            Next::Text(next) => at = next,
            Next::Choice(options) => {
                for (label, to) in options {
                    let then = if *to == LAST { "the last question" } else { question(to) };
                    lines.push(format!("   {} → {then}", label.to_lowercase()));
                }
                break;
            }
        }
    }
    lines.push(format!("Last: {}", question(LAST)));
    lines.join("\n")
}

fn menu(note: &str) -> Card {
    let mut c = card("What do you want to work on?", note);
    c.buttons = TOPICS.iter().map(|(l, id)| (l.to_string(), format!("t:{id}"))).collect();
    let reply = format!("Tap a button or type a keyword: {}", topic_keywords());
    with_next(c, reply, "/help")
}

fn help() -> Card {
    let mut c = card(
        "How it works",
        "First send /start or a topic keyword, then answer one question at a time. \
         Type your reply, or use /answer where plain messages are not read (Discord, groups).",
    );
    for (label, id) in TOPICS {
        c.fields.push((format!("{id} - {label}"), outline(id)));
    }
    let list: Vec<String> = COMMANDS.iter().map(|(n, d)| format!("/{n} - {d}")).collect();
    c.fields.push(("Commands".into(), list.join("\n")));
    with_next(c, format!("Keywords: {}", topic_keywords()), "/start")
}

fn answers(session: &Session) -> Vec<(String, String)> {
    session
        .trail
        .iter()
        .filter_map(|(id, answer)| {
            let short: String = answer.chars().take(SUMMARY_ANSWER_CHARS).collect();
            node(id).map(|n| (n.question.to_string(), short))
        })
        .collect()
}

fn ask(session: &Session) -> Card {
    let Some(n) = node(session.at) else {
        let mut c = card("Summary", "Done.");
        c.fields = answers(session);
        let reply = format!("New topic keywords: {}", topic_keywords());
        return with_next(c, reply, "/start, /back, /stop, /help");
    };
    let mut c = card(&format!("Question {}", session.trail.len() + 1), n.question);
    let reply = match n.next {
        Next::Text(_) => "Type your answer, or use /answer.".to_string(),
        Next::Choice(options) => {
            c.buttons = options
                .iter()
                .enumerate()
                .map(|(i, (label, _))| (label.to_string(), format!("c:{}:{i}", n.id)))
                .collect();
            let words = keywords(options.iter().map(|o| o.0));
            format!("Tap a button or type a keyword: {words}")
        }
    };
    let commands = if session.trail.is_empty() {
        "/back, /stop, /help"
    } else {
        "/back, /summary, /stop, /help"
    };
    with_next(c, reply, commands)
}

/// Starts a topic, replacing any session the user already has.
fn begin(sessions: &mut HashMap<String, Session>, user: &str, topic: &str) -> Option<Card> {
    let (_, id) = TOPICS.iter().find(|t| t.1.eq_ignore_ascii_case(topic))?;
    if sessions.len() >= MAX_SESSIONS && !sessions.contains_key(user) {
        if let Some(old) = sessions.keys().next().cloned() {
            sessions.remove(&old);
        }
    }
    let s = sessions.entry(user.into()).or_default();
    *s = Session { at: id, trail: Vec::new() };
    Some(ask(s))
}

impl Flow {
    /// Handles a command; plain private-chat text arrives as `answer`.
    pub fn command(&self, user: &str, command: &str, arg: &str) -> Card {
        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        match command {
            "start" => {
                sessions.remove(user);
                menu("Pick a topic.")
            }
            "stop" => {
                sessions.remove(user);
                let c = card("Stopped", "Your answers were cleared.");
                with_next(c, format!("Keywords: {}", topic_keywords()), "/start, /help")
            }
            "answer" => {
                let text: String = arg.trim().chars().take(MAX_INPUT_CHARS).collect();
                // With no question open, a topic keyword starts that topic.
                if sessions.get(user).is_none_or(|s| s.at == END) {
                    if let Some(c) = begin(&mut sessions, user, &text) {
                        return c;
                    }
                }
                let Some(s) = sessions.get_mut(user) else {
                    return menu("Pick a topic first.");
                };
                match node(s.at).map(|n| &n.next) {
                    Some(&Next::Text(next)) if !text.is_empty() => {
                        s.trail.push((s.at, text));
                        s.at = next;
                    }
                    Some(&Next::Choice(options)) => {
                        let picked = options.iter().find(|o| o.0.eq_ignore_ascii_case(&text));
                        if let Some(&(label, next)) = picked {
                            s.trail.push((s.at, label.into()));
                            s.at = next;
                        }
                    }
                    _ => {}
                }
                ask(s)
            }
            "back" => {
                let Some(s) = sessions.get_mut(user) else {
                    return menu("Nothing to go back to.");
                };
                match s.trail.pop() {
                    Some((previous, _)) => {
                        s.at = previous;
                        ask(s)
                    }
                    None => menu("Pick a topic."),
                }
            }
            "summary" => match sessions.get(user) {
                Some(s) if !s.trail.is_empty() => {
                    // The current question's "Next" block still applies.
                    let mut c = ask(s);
                    if s.at != END {
                        c.body = format!("Current question: {}", c.body);
                        c.title = "Summary".into();
                        let next = c.fields.pop();
                        c.fields = answers(s);
                        c.fields.extend(next);
                    }
                    c
                }
                Some(s) => ask(s),
                None => menu("No answers yet. Pick a topic."),
            },
            _ => help(),
        }
    }

    /// Handles a button press. Buttons from earlier questions repeat the current one.
    pub fn press(&self, user: &str, id: &str) -> Card {
        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(topic) = id.strip_prefix("t:") {
            return begin(&mut sessions, user, topic).unwrap_or_else(|| menu("Pick a topic."));
        }
        let Some(s) = sessions.get_mut(user) else {
            return menu("That button has expired. Pick a topic.");
        };
        if let (Some(n), Some((node_id, index))) =
            (node(s.at), id.strip_prefix("c:").and_then(|r| r.rsplit_once(':')))
        {
            if let Next::Choice(options) = n.next {
                let picked = index.parse::<usize>().ok().and_then(|i| options.get(i));
                if let (true, Some(&(label, next))) = (node_id == n.id, picked) {
                    s.trail.push((n.id, label.into()));
                    s.at = next;
                }
            }
        }
        ask(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(n: &Node) -> Vec<&'static str> {
        match n.next {
            Next::Text(t) => vec![t],
            Next::Choice(o) => o.iter().map(|(_, t)| *t).collect(),
        }
    }

    #[test]
    fn every_branch_is_connected_and_ends() {
        let mut seen = Vec::new();
        let mut queue: Vec<&str> = TOPICS.iter().map(|t| t.1).collect();
        while let Some(id) = queue.pop() {
            if id == END || seen.contains(&id) {
                continue;
            }
            let n = node(id).unwrap_or_else(|| panic!("missing node {id}"));
            seen.push(id);
            queue.extend(targets(n));
        }
        assert_eq!(seen.len(), NODES.len(), "unreachable or duplicate node");
        // A walk longer than the node count would mean a loop.
        fn depth(id: &str, left: usize) {
            if id != END {
                assert!(left > 0, "loop at {id}");
                targets(node(id).unwrap()).into_iter().for_each(|t| depth(t, left - 1));
            }
        }
        TOPICS.iter().for_each(|t| depth(t.1, NODES.len()));
    }

    #[test]
    fn keywords_work_and_every_reply_says_what_is_next() {
        let flow = Flow::default();
        let next = |c: &Card| {
            let (name, value) = c.fields.last().unwrap();
            assert_eq!(name, "Next");
            value.clone()
        };
        assert!(next(&flow.command("u", "start", "")).contains("stuck, decide, belief, focus"));
        assert_eq!(flow.command("u", "answer", "Focus").body, "What was your main goal?");
        flow.command("u", "answer", "ship");
        let choice = flow.command("u", "answer", "email");
        assert!(next(&choice).contains("park it, drop it"));
        assert!(next(&flow.command("u", "summary", "")).contains("park it, drop it"));
        let last = flow.command("u", "answer", "DROP IT");
        assert_eq!(last.body, "What is one step you can take in the next 10 minutes?");
        next(&flow.command("u", "stop", ""));
        let help = flow.command("u", "help", "");
        next(&help);
        assert!(help.fields.iter().all(|f| f.1.chars().count() <= 1024));
        let size: usize = help.fields.iter().map(|f| f.0.len() + f.1.len()).sum();
        assert!(size + help.body.len() < 3500);
    }

    #[test]
    fn conversation_advances_branches_and_goes_back() {
        let flow = Flow::default();
        flow.press("u", "t:stuck");
        assert_eq!(flow.command("u", "answer", "ship it").body, "Where exactly do you stop?");
        let choice = flow.command("u", "answer", "tests");
        assert_eq!(choice.buttons.len(), 2);
        // Typing does not skip a choice question.
        assert_eq!(flow.command("u", "answer", "maybe").body, choice.body);
        let no = choice.buttons[1].1.clone();
        assert_eq!(flow.press("u", &no).body, "What information or help is missing?");
        // An old button does not move the conversation.
        assert_eq!(flow.press("u", &no).body, "What information or help is missing?");
        assert_eq!(flow.command("u", "back", "").body, choice.body);
        flow.press("u", &no);
        flow.command("u", "answer", "docs");
        let end = flow.command("u", "answer", "write one test");
        assert_eq!(end.title, "Summary");
        // Five answers and the "Next" block.
        assert_eq!(end.fields.len(), 6);
        flow.command("u", "stop", "");
        assert_eq!(flow.command("u", "answer", "x").buttons.len(), TOPICS.len());
    }
}
