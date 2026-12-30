use std::env;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::signal::unix::{signal, SignalKind};

use needle_discord_metacog::flow::Flow;
use needle_discord_metacog::{
    sanitize_runtime_environment, verify_qssu_contracts, CactusNeedleEngine,
    MetacogAssistantEngine, MetricsExporter,
};

mod bots;
mod http;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runtime_ctx = sanitize_runtime_environment();

    let openapi_spec = std::fs::read_to_string("contracts/openapi.yaml")?;
    let database_schema = std::fs::read_to_string("contracts/schema.sql")?;
    let proto_spec = std::fs::read_to_string("proto/needle_discord_metacog.proto")?;

    // QSS-U Contract Guard: halts immediately on missing or malformed contracts (State A)
    verify_qssu_contracts(&openapi_spec, &database_schema, &proto_spec)?;

    let metrics = Arc::new(MetricsExporter::default());
    let needle = Arc::new(CactusNeedleEngine::initialize_default()?);
    let metacog = Arc::new(MetacogAssistantEngine::new(needle, metrics.clone()));

    // Each bot starts only when its token is set.
    let flow = Arc::new(Flow::default());
    let token = |name: &str| env::var(name).ok().filter(|t| !t.trim().is_empty());
    if let Some(t) = token("DISCORD_BOT_TOKEN") {
        tokio::spawn(bots::discord::run(t, flow.clone()));
    }
    if let Some(t) = token("TELEGRAM_BOT_TOKEN") {
        tokio::spawn(bots::telegram::run(t, flow.clone()));
    }

    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    // Loopback by default: the API has no authentication yet.
    let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let bind_addr = format!("{host}:{port}");
    let listener = TcpListener::bind(&bind_addr).await?;

    println!(
        "{{\"status\":\"STATE_B_ACTIVE\",\"bind\":\"{bind_addr}\",\"telemetry_disabled\":{}}}",
        runtime_ctx.telemetry_disabled
    );

    // As PID 1 in a container the process gets no default SIGTERM handling.
    let mut terminate = signal(SignalKind::terminate())?;

    loop {
        let (mut socket, _) = tokio::select! {
            accepted = listener.accept() => accepted?,
            _ = terminate.recv() => break,
            _ = tokio::signal::ctrl_c() => break,
        };
        let metrics_ref = metrics.clone();
        let metacog_ref = metacog.clone();

        tokio::spawn(async move {
            let request = tokio::time::timeout(Duration::from_secs(5), http::read_request(&mut socket));
            let response = match request.await {
                Ok(Ok(req)) => http::route(&req, &metacog_ref, &metrics_ref),
                Ok(Err(status)) => http::error(status, "invalid request"),
                Err(_) => http::error("408 Request Timeout", "request timed out"),
            };
            let _ = socket.write_all(response.as_bytes()).await;
        });
    }
    Ok(())
}
