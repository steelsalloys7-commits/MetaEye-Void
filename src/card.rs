//! Platform-neutral reply card, rendered as a Discord embed or a Telegram message.

pub const MAX_INPUT_CHARS: usize = 1000;
pub const FOOTER: &str = "Guided self-questions. Not medical or psychological advice.";

#[derive(Debug)]
pub struct Card {
    pub title: String,
    pub body: String,
    pub fields: Vec<(String, String)>,
    /// (label, id) pairs; the id is passed back to `Flow::press`.
    pub buttons: Vec<(String, String)>,
}
