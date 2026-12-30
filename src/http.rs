//! Minimal HTTP/1.1 handling for the four routes in `contracts/openapi.yaml`.

use needle_discord_metacog::{
    compute_needle_3072_embedding, MetacogAssistantEngine, MetricsExporter, EMBEDDING_DIM,
};
use serde::Deserialize;
use tokio::io::{AsyncRead, AsyncReadExt};

const MAX_REQUEST_BYTES: usize = 16 * 1024;

pub struct Request {
    pub method: String,
    pub path: String,
    pub body: Vec<u8>,
}

pub async fn read_request<R: AsyncRead + Unpin>(stream: &mut R) -> Result<Request, &'static str> {
    const BAD: &str = "400 Bad Request";
    const TOO_LARGE: &str = "413 Content Too Large";
    let mut data = Vec::new();
    let mut chunk = [0u8; 2048];
    loop {
        if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = std::str::from_utf8(&data[..end]).map_err(|_| BAD)?;
            let mut lines = head.split("\r\n");
            let mut first = lines.next().ok_or(BAD)?.split_whitespace();
            let method = first.next().ok_or(BAD)?.to_string();
            let path = first.next().ok_or(BAD)?.to_string();
            let mut length = 0usize;
            for (name, value) in lines.filter_map(|l| l.split_once(':')) {
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.trim().parse().map_err(|_| BAD)?;
                }
            }
            let start = end + 4;
            if length > MAX_REQUEST_BYTES {
                return Err(TOO_LARGE);
            }
            if data.len() >= start + length {
                let body = data[start..start + length].to_vec();
                return Ok(Request { method, path, body });
            }
        }
        if data.len() > MAX_REQUEST_BYTES {
            return Err(TOO_LARGE);
        }
        let n = stream.read(&mut chunk).await.map_err(|_| BAD)?;
        if n == 0 {
            return Err(BAD);
        }
        data.extend_from_slice(&chunk[..n]);
    }
}

#[derive(Deserialize)]
struct TurnRequest {
    session_id: String,
    user_id: String,
    utterance: String,
    language: String,
    #[serde(default)]
    prosodic_pause_ms: u32,
}

#[derive(Deserialize)]
struct EmbedRequest {
    text: String,
}

fn respond(status: &str, content_type: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn json(status: &str, value: serde_json::Value) -> String {
    respond(status, "application/json", &value.to_string())
}

pub fn error(status: &str, message: &str) -> String {
    json(status, serde_json::json!({ "error": message }))
}

pub fn route(req: &Request, metacog: &MetacogAssistantEngine, metrics: &MetricsExporter) -> String {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/healthz") => json("200 OK", serde_json::json!({ "status": "OK" })),
        ("GET", "/metrics") => respond(
            "200 OK",
            "text/plain; version=0.0.4",
            &metrics.render_prometheus(),
        ),
        ("POST", "/api/metacog/turn") => {
            let Ok(turn) = serde_json::from_slice::<TurnRequest>(&req.body) else {
                return error("400 Bad Request", "expected session_id, user_id, utterance, language");
            };
            if turn.utterance.trim().is_empty() || !matches!(turn.language.as_str(), "EN" | "CZ") {
                return error("400 Bad Request", "utterance must be non-empty and language EN or CZ");
            }
            // Scope sessions per user so two users cannot share one by accident.
            let session = format!("{}:{}", turn.user_id, turn.session_id);
            let (vocal, scratchpad, run, confirm, _) = metacog.process_turn(
                &session,
                &turn.utterance,
                &turn.language,
                turn.prosodic_pause_ms,
                false,
            );
            let suppressed: Vec<_> = run.suppressed_calls.iter().map(|c| c.name.as_str()).collect();
            json(
                "200 OK",
                serde_json::json!({
                    "channel_1_vocal": vocal,
                    "channel_2_scratchpad": scratchpad,
                    "confidence": run.confidence,
                    "requires_human_confirmation": confirm,
                    "suppressed_calls": suppressed,
                }),
            )
        }
        ("POST", "/api/embed") => {
            match serde_json::from_slice::<EmbedRequest>(&req.body) {
                // Token-hashing placeholder, not a Needle model embedding.
                Ok(e) if !e.text.is_empty() => json(
                    "200 OK",
                    serde_json::json!({
                        "dimension": EMBEDDING_DIM,
                        "vector": compute_needle_3072_embedding(&e.text),
                    }),
                ),
                _ => error("400 Bad Request", "expected non-empty text"),
            }
        }
        _ => error("404 Not Found", "unknown route"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use needle_discord_metacog::CactusNeedleEngine;
    use std::sync::Arc;

    fn call(method: &str, path: &str, body: &str) -> String {
        let metrics = Arc::new(MetricsExporter::default());
        let needle = Arc::new(CactusNeedleEngine::initialize_default().unwrap());
        let engine = MetacogAssistantEngine::new(needle, metrics.clone());
        let req = Request {
            method: method.into(),
            path: path.into(),
            body: body.as_bytes().to_vec(),
        };
        route(&req, &engine, &metrics)
    }

    #[test]
    fn turn_uses_the_request_body() {
        let body = r#"{"session_id":"s","user_id":"u","utterance":"this is off topic","language":"EN"}"#;
        let out = call("POST", "/api/metacog/turn", body);
        assert!(out.contains("parking buffer"));
    }

    #[test]
    fn rejects_bad_input_and_unknown_routes() {
        assert!(call("POST", "/api/metacog/turn", "{}").starts_with("HTTP/1.1 400"));
        assert!(call("POST", "/api/embed", r#"{"text":""}"#).starts_with("HTTP/1.1 400"));
        assert!(call("GET", "/nothing", "").starts_with("HTTP/1.1 404"));
    }

    #[tokio::test]
    async fn reads_a_body_split_across_packets() {
        let (mut client, mut server) = tokio::io::duplex(8);
        let writer = tokio::spawn(async move {
            use tokio::io::AsyncWriteExt;
            client
                .write_all(b"POST /api/embed HTTP/1.1\r\nContent-Length: 11\r\n\r\nhello world")
                .await
                .unwrap();
        });
        let req = read_request(&mut server).await.unwrap();
        assert_eq!(req.body, b"hello world");
        writer.await.unwrap();
    }
}
