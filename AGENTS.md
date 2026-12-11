# AGENTS.md

Patrol is a macOS menu bar app that watches GitHub. It has a Rust core (`crates/core`), a React UI (`src/ui`) and a Tauri shell (`src-tauri`). `pnpm verify` checks the layering, the design tokens, the bindings, the comment language and the core's injected I/O. This file holds only the rules that no check can catch.

## Rules

- Put decisions in the core: what to show, the order, the counts and what to persist. The UI renders `ViewState` and sends `Action`. The shell connects both to the OS.
- The core sends kinds and values, such as an error kind or a count, and never a sentence. The UI writes the words in both catalogs under `src/ui/shared/i18n/messages/`.
- Model state so that an invalid combination cannot be written. Use an enum, not several independent booleans.
- Patrol only reads GitHub. Do not add a write such as a merge, an approval or a comment. Do not commit, log or persist a token.
- Ask the operator before you add a dependency, or change the minimum macOS or the Rust toolchain.
- Write the failing test first. Assert what a user of the code can observe.
- Commit through the pre-commit hook, which runs `pnpm verify`. Do not pass `--no-verify`. Run `pnpm e2e` before you push.
- Run the app with the `make` targets (`make dev`, `make build`, `make run`), not with `pnpm tauri` directly.

## Area notes

- **Swift compatibility.** The core was ported from a Swift app and keeps its behaviour, store keys and JSON shapes, odd corners included, because Patrol still reads data that the Swift app wrote. Do not rename a stored key or change a stored shape. Add a new key instead.
- **English copy.** Use Title Case for buttons, menu items, dialog and pane titles, section headers and tabs. Use sentence case for everything else.
- **Terms.** Name a new concept in Japanese and English together, and check that neither name collides with a GitHub term. Keep GitHub's own terms untranslated, such as Draft and check. Old names stay in store keys and core type names. Do not rename them.
- **Colour.** Colour marks only what needs the user's action, and a coloured element leads to that action.
- **Stories.** Add a story for each state a component can show, such as empty, error, long text and each dialog mode. A story gets its state from the core: add it to `e2e/story-states.ts`.
- **Core tests.** After you change core logic, run `pnpm mutate -- --in-diff <diff file>`. Kill each surviving mutant with a test. Exclude a mutant only when it is equivalent, with a comment that says why.
