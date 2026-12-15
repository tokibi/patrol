# AGENTS.md

Patrol is a macOS menu bar app that watches GitHub. It has a Rust core (`crates/core`), a React UI (`src/ui`) and a Tauri shell (`src-tauri`). `pnpm verify` checks the layering, the design tokens, the bindings, the comment language and the core's injected I/O. This file holds only the rules that no check can catch.

## Rules

- Put decisions in the core: what to show, the order, the counts and what to persist. The UI renders `ViewState` and sends `Action`. The shell connects both to the OS.
- The core sends kinds and values, such as an error kind or a count, and never a sentence. The UI writes the words in both catalogs under `src/ui/shared/i18n/messages/`.
- Model state so that an invalid combination cannot be written. Use an enum, not several independent booleans.
- Patrol only reads GitHub. Do not add a write such as a merge, an approval or a comment. Do not commit, log or persist a token.
- Ask before you add a dependency, or change the minimum macOS or the Rust toolchain.
- Write the failing test first. Assert what a user of the code can observe.
- Commit through the pre-commit hook, which runs `pnpm verify` unless only docs are staged. Do not pass `--no-verify`. Run `pnpm e2e` before you push.
- Run the app with the `make` targets (`make dev`, `make build`, `make run`), not with `pnpm tauri` directly.
