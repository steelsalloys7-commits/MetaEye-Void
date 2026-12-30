# MetaEye bots

A Discord and Telegram bot that answers with a reflection question chosen by keywords. There is no AI model behind it, and it is not medical or psychological advice.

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

| Where | Send | Who sees the reply |
|---|---|---|
| Discord | `/reflect text:...` or `/help` | Only you |
| Telegram private chat | any text | You |
| Telegram group | `/reflect ...` or `/help` | The whole group |

Include "off topic" to park a side thought.

## Good to know

- Parked thoughts are kept in memory and lost on restart.
- Anyone who can reach the bot can use it; there is no allowlist or rate limit.
- The bots work only while the program is running.
- A local HTTP API also starts on `127.0.0.1:8080`. It has no authentication, so do not expose it.
- The Docker image builds and runs. Not yet tested: live replies with real tokens, Termux.
