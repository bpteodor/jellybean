#!/usr/bin/env bash
# Runs every linter and test. Exits non-zero on the first failure.
# Agents must run this before checking off a subtask (see CLAUDE.md).
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }

if [ ! -d node_modules ]; then
  step "npm ci"
  npm ci
fi

step "cargo fmt --check"
cargo fmt --all -- --check

step "cargo clippy (deny warnings)"
cargo clippy --workspace --all-targets --locked -- -D warnings

step "cargo test"
cargo test --workspace --locked

step "eslint + prettier"
npm run --silent lint

step "vue-tsc"
npm run --silent typecheck

step "vitest"
npx vitest run

step "playwright (UI end to end, WebKit)"
npx playwright install webkit >/dev/null
npx playwright test

printf '\n\033[1;32mAll checks passed.\033[0m\n'
