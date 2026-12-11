#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Every test runs in a disposable home, so no platform layout can reach the developer's own
# configuration, state, sessions or server: macOS and Windows ignore the XDG variables.
# Toolchain managers keep the developer's folders: mise shims and command wrappers need their
# installs, global configuration and trusted-config state, or they refuse to start.
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export MISE_CONFIG_DIR="${MISE_CONFIG_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/mise}"
export MISE_DATA_DIR="${MISE_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/mise}"
export MISE_STATE_DIR="${MISE_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/mise}"
if [ -n "${XDG_CACHE_HOME:-}" ]; then mise_cache="$XDG_CACHE_HOME/mise"
elif [ "$(uname -s)" = Darwin ]; then mise_cache="$HOME/Library/Caches/mise"
else mise_cache="$HOME/.cache/mise"; fi
export MISE_CACHE_DIR="${MISE_CACHE_DIR:-$mise_cache}"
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
