#!/usr/bin/env bash
# Starts the app beside a server and 19 simulated organizations on this computer. The data is removed when the app closes.
# Usage: demo.sh [region|shops|offices] [--role member|administrator] [--seed NUMBER]
set -euo pipefail

cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-../../target}

pnpm tauri build --debug --no-bundle
cargo build --locked -p guild-lab
exec "$target/debug/guild-lab" demo "$@" --app "$target/debug/federated-guild"
