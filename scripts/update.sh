#!/usr/bin/env sh
# Pull the latest code, rebuild, and say whether the running bot must be restarted.
set -eu
cd "$(dirname "$0")/.."
bin="${CARGO_TARGET_DIR:-target}/release/needle-discord-metacog"

old=$(git rev-parse HEAD)
before=$(sha256sum "$bin" 2>/dev/null || true)
git pull --ff-only
cargo build --release --locked
after=$(sha256sum "$bin")

if [ "$before" != "$after" ]; then
    echo "REBUILT - RESTART REQUIRED: press Ctrl+C in the bot window, then start the bot again."
elif ! git diff --quiet "$old" HEAD -- contracts proto; then
    echo "RESTART REQUIRED: startup files changed."
else
    echo "NO RESTART NEEDED."
fi
