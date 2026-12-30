# MetaEye bots

A Discord and Telegram bot that walks you through one question at a time on a topic you pick. There is no AI model behind it, and it is not medical or psychological advice.

## 1. Get the tokens

- **Discord:** in the [Developer Portal](https://discord.com/developers/applications), create an application and copy the token from **Bot**. Under **OAuth2 > URL Generator**, select `bot` and `applications.commands`, then open the URL to invite the bot.
- **Telegram:** message [@BotFather](https://t.me/BotFather), send `/newbot` and copy the token.

Keep tokens out of chats and Git.

## 2. Run

Needs Rust 1.89 or newer. Run from the repository root. Set one token or both:

    export DISCORD_BOT_TOKEN=your-token
    export TELEGRAM_BOT_TOKEN=your-token
    cargo run --release

Success looks like `discord: ready as ...` and `telegram: ready as @...`. Stop with Ctrl+C.

With Docker, set the same variables and run `docker compose up --build -d`.

## 3. Use

Start with `/start` or `/help`. Every reply ends with a **Next** block listing the keywords and commands you can send.

    /start
    ├─ stuck   goal → where you stop → next step known? (yes / no) → one step
    ├─ decide  decision → options → what matters → leaning? (yes / no) → one step
    ├─ belief  rule → source → for → against → still helps? (yes / partly / no) → one step
    └─ focus   goal → distraction → side track? (park it / drop it) → one step

| Command | Does |
|---|---|
| `/start` | Choose a topic (clears the current one) |
| `/answer text:...` | Answer, or type a keyword |
| `/back` | Go back one question |
| `/summary` | Show your answers |
| `/stop` | End and forget the session |
| `/help` | Show every topic's questions |

| Where | How to answer | Who sees the reply |
|---|---|---|
| Discord | Buttons or `/answer` | Only you |
| Telegram private chat | Buttons or plain text | You |
| Telegram group | Buttons or `/answer` | The whole group |

## 4. Update a running bot

The old version keeps running while you update. In a second window:

    sh scripts/update.sh

It pulls, rebuilds and tells you whether to restart.

| What changed | Rebuild | Restart |
|---|---|---|
| Docs only | No | No |
| Questions, buttons, commands or any code in `src/` | Yes | Yes |
| Dependencies (`Cargo.toml`, `Cargo.lock`) | Yes | Yes |
| Files in `contracts/` or `proto/` | Automatic | Yes |
| Token, `HOST` or `PORT` | No | Yes |

- Restarting clears all open sessions.
- After a restart, send `/start`. Old buttons no longer lead anywhere.
- New Discord commands register at startup. If the old list still shows, reload the Discord app.
- With Docker: `git pull`, then `docker compose up --build -d`.

## Good to know

- Answers are kept in memory and lost on restart.
- Anyone who can reach the bot can use it; there is no allowlist or rate limit.
- The bots work only while the program is running.
- A local HTTP API also starts on `127.0.0.1:8080`. It has no authentication, so do not expose it.
- The Docker image builds and runs. Not yet tested: live replies with real tokens, Termux.
