# MetaEye-Void: use cases and status

The engine today is keyword rules plus fixed replies. It has no language model, speech recognition or voice synthesis.
It is a reflection aid, not a medical, psychological or diagnostic tool.

## Run the bots

Set one or both tokens in the environment (never commit them), then start the app:

    export DISCORD_BOT_TOKEN=...    # Discord Developer Portal
    export TELEGRAM_BOT_TOKEN=...   # @BotFather
    cargo run --release

- Discord: invite with the `bot` and `applications.commands` scopes, then use `/reflect` or `/help`. Replies are embeds visible only to you.
- Telegram: in a private chat send any text; in groups use `/reflect text`. Group replies are visible to the whole group.

## Use cases it can support now (bots and local HTTP API)

| Use case | Who | How it works today | Limit |
|---|---|---|---|
| Guided self-reflection | You, journaling | A sentence about a rule, belief or block returns one follow-up question (EN, partly CZ) | Fixed replies |
| Tangent parking | Study or design session | "off topic", "drift", "tangent" store the sentence in a parking list | Kept in memory only, lost on restart |
| Term disambiguation | Writing, research notes | "disambiguate", "NLP" ask which meaning is intended | Always logs the term "metaprogram" |
| Rule-routing prototype | Developer | Test how utterances map to five tools, with `/metrics` counters | Keyword matching |

Example:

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
- The Czech shorthand reply says the macro is verified and saved; nothing is saved.
- There is no confirmation step before a shorthand is marked verified.
- `/api/embed` returns a token-hash vector, not a model embedding.
- `README_DEPLOYMENT_CS.md` overstates what is implemented.
- No LICENSE file, although `Cargo.toml` says MIT OR Apache-2.0.
