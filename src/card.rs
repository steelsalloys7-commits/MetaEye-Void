//! Platform-neutral reply card, rendered as a Discord embed or a Telegram message.

use crate::MetacogAssistantEngine;

pub const MAX_INPUT_CHARS: usize = 1000;
pub const FOOTER: &str = "Reflection aid with fixed replies. Not medical or psychological advice.";

pub struct Card {
    pub title: &'static str,
    pub body: String,
    pub fields: Vec<(&'static str, String)>,
}

impl Card {
    pub fn help() -> Self {
        Self {
            title: "MetaEye",
            body: "Send /reflect followed by a sentence about a rule, belief or block. \
                   Say \"off topic\" to park a tangent. Add \"z\u{e1}mek\" or other Czech \
                   keywords for a Czech reply where available."
                .into(),
            fields: Vec::new(),
        }
    }

    pub fn reflect(engine: &MetacogAssistantEngine, session: &str, text: &str) -> Self {
        let text: String = text.trim().chars().take(MAX_INPUT_CHARS).collect();
        if text.is_empty() {
            return Self::help();
        }
        let (reply, state, _, _, _) = engine.process_turn(session, &text, "EN", 0, false);
        let mut fields = vec![("Mode", state.active_mode.replace('_', " ").to_lowercase())];
        let parked = &state.act_r_buffer.parking_buffer;
        if !parked.is_empty() {
            // Show the newest five; each entry is at most 48 characters.
            let list: Vec<String> = parked.iter().rev().take(5).map(|p| format!("- {p}")).collect();
            fields.push(("Parked", list.join("\n")));
        }
        Self {
            title: "Reflection",
            body: reply,
            fields,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CactusNeedleEngine, MetricsExporter};
    use std::sync::Arc;

    #[test]
    fn card_keeps_parked_tangents_per_session() {
        let engine = MetacogAssistantEngine::new(
            Arc::new(CactusNeedleEngine::initialize_default().unwrap()),
            Arc::new(MetricsExporter::default()),
        );
        let card = Card::reflect(&engine, "a", "this is off topic");
        assert!(card.fields.iter().any(|f| f.0 == "Parked"));
        let other = Card::reflect(&engine, "b", "audit this rule");
        assert!(other.fields.iter().all(|f| f.0 != "Parked"));
        assert_eq!(Card::reflect(&engine, "a", "  ").title, "MetaEye");
    }
}
