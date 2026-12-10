#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Every test runs in a disposable home, so no platform layout can reach the developer's own
# configuration, state, sessions or server: macOS and Windows ignore the XDG variables.
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
isolated_home="$(mktemp -d "${TMPDIR:-/tmp}/cj-test-home.XXXXXX")"
trap 'rm -rf "$isolated_home"' EXIT
export HOME="$isolated_home"
export XDG_CONFIG_HOME="$HOME/.config" XDG_STATE_HOME="$HOME/.local/state"
export XDG_CACHE_HOME="$HOME/.cache" XDG_DATA_HOME="$HOME/.local/share"
while IFS='=' read -r name _; do
    case "$name" in CJ_* | CODE_JOURNAL_*) unset "$name" ;; esac
done < <(env)

cargo fmt --check
cargo test --locked
cargo build --locked
node --test integrations/opencode/tests/*.test.mjs
CODE_JOURNAL_AUTO_SYNC=off PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -p 'test_*.py'
