# MetaEye-Void: use cases and status

The bots follow a fixed question tree; the local HTTP API uses keyword rules. The project has no language model, speech recognition or voice synthesis.
It is a reflection aid, not a medical, psychological or diagnostic tool.

## Run the bots

Set one or both tokens in the environment (never commit them), then start the app:

    export DISCORD_BOT_TOKEN=...    # Discord Developer Portal
    export TELEGRAM_BOT_TOKEN=...   # @BotFather
    cargo run --release

- Discord: invite with the `bot` and `applications.commands` scopes, then use `/start` or `/help`, and answer with buttons or `/answer`. Replies are embeds visible only to you.
- Telegram: in a private chat send `/start`, then type answers; in groups use `/answer`. Group replies are visible to the whole group.

## Use cases it supports now (bots)

| Use case | Keyword | What it walks through |
|---|---|---|
| Getting unstuck on a task | `stuck` | Goal, blocker, next step or missing help |
| Making a decision | `decide` | Options, what matters, risk or outside view |
| Checking a belief or rule | `belief` | Source, evidence both ways, rewrite |
| Recovering lost focus | `focus` | Goal, distraction, park or drop it |

Every topic ends with one step for the next 10 minutes and a summary. English only, kept in memory.

## Local HTTP API

Keyword rules with five tools and `/metrics` counters, for developers testing routing.

    curl -s localhost:8080/api/metacog/turn -d '{"session_id":"s1","user_id":"me","utterance":"this is off topic","language":"EN"}'

## Planned use cases (not built)

| Use case | Needs |
|---|---|
| Discord voice assistant | songbird receive, speech-to-text, text-to-speech |
| Saved personal shorthand | SQLite persistence (`contracts/schema.sql`), confirm-before-save flow |
| Model-based replies and embeddings | Cactus runtime (Needle moved to github.com/cactus-compute/cactus) |
| gRPC API | Server for `proto/needle_discord_metacog.proto` |

## Suggested order

1. Live test of both bots with real tokens.
2. SQLite persistence with explicit confirmation.
3. Real model behind the existing tool interface.
4. Voice.

## Open problems

- Bots need an always-on host. `fly.toml` stops idle machines, and Leapcell or Fly deployment is untested.

- No authentication. Keep the server on 127.0.0.1; do not deploy publicly (`fly.toml`, Docker and `leapcell.yaml` bind to all interfaces).
- `TokenManager` is an FNV hash, not PASETO, and must not protect anything.
- Sessions live in memory (at most 1000) and are lost on restart.
- Anyone who can reach the bot can use it; there is no allowlist or rate limit.
- HTTP API: the Czech shorthand reply says the macro is verified and saved; nothing is saved.
- HTTP API: there is no confirmation step before a shorthand is marked verified.
- `/api/embed` returns a token-hash vector, not a model embedding.
- `README_DEPLOYMENT_CS.md` overstates what is implemented.
- No LICENSE file, although `Cargo.toml` says MIT OR Apache-2.0.
