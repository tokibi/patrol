# AGENTS.md

Patrol is a macOS menu bar app that watches GitHub. It is being migrated from Swift to Tauri: a Rust core, a React UI and a thin Tauri shell. The Swift app in `App/` and `Core/` stays, untouched, until the last step of the migration. Do not edit it as part of Tauri work (`project.yml`, `Makefile` and `spike/` likewise). Throwaway experiments live in `spike/`.

## Code structure

Decisions live in the Rust core. The UI only renders the core's `ViewState` and sends the user's intent back as an `Action`. The shell connects both to the OS.

| Path | Role |
| --- | --- |
| `crates/core/` | Package `patrol-core`. The core: `ViewState` (everything the UI draws), `Action` (every user intent) and `Core` (`dispatch(&mut self, Action)` and `view(&self) -> ViewState`). No tauri or objc dependencies, `#![forbid(unsafe_code)]`. Time, processes and the environment come in as arguments or traits: `clippy.toml` bans `SystemTime::now`, `Instant::now`, `Command::new` and `env::var` in this crate. The directory is `crates/core`, not `core/`, because macOS is case-insensitive and `Core/` is the Swift module |
| `src-tauri/` | Package `patrol`. The Tauri shell: tray item (`tray.rs`), the NSPanel and its placement and show/hide rules (`panel.rs`, `panel/nspanel.rs`), the global shortcut (`main.rs`), and the IPC between core and UI (`ipc.rs`). Holds the `Core` in managed state behind a `Mutex`. `debug.rs` is compiled only in debug builds |
| `src/ui/shared/core/` | The only place that may import `@tauri-apps/api`. Provides `useViewState()` and `dispatch(action)`. `generated/` holds the TS types that ts-rs generates from the Rust types (committed, never edited by hand) |
| `src/main.tsx`, `src/ui/app/` | Entry point and app shell (`app.css` loads Tailwind and the tokens) |
| `src/ui/pages/` | One folder per screen. A page reads state with `useViewState`, sends actions with `dispatch`, and composes widgets |
| `src/ui/widgets/` | One folder per screen region. Takes props, does not talk to the core |
| `src/ui/shared/` | Code used by any page or widget. `ui/theme.css` holds the role tokens (font size, radius, shadow, colors) |
| `lint/` | oxlint JS plugin that rejects raw font sizes, radii and shadows |
| `scripts/bindings.sh`, `scripts/check-bindings.sh` | Generate the TS types, and check that the committed ones are current |

IPC: `view_state` returns the current `ViewState` for the initial load. `dispatch(action)` calls the core and then emits the event `state` with the new `ViewState`. `useViewState` reads `view_state` once and then follows `state`.

## Core and UI rule

- Put decisions in the core: what to show, ordering, counts, what to persist. The UI renders `ViewState` and sends `Action`; it holds no business logic.
- Keep copy, colors and layout in the UI.
- The core takes external values (time, environment, processes) as arguments or traits so tests can replace them.
- Model state so that invalid combinations cannot be represented. Do not stack independent booleans.
- In the UI, import only downward: `app` → `pages` → `widgets` → `shared`. Pages do not import other pages, and widgets do not import other widgets; the layer above composes them. `pnpm fallow` enforces this.
- `@tauri-apps/*` may be imported only under `src/ui/shared/core/`. `pnpm check` (oxlint `no-restricted-imports`) rejects it elsewhere.
- Specify font size, corner radius and shadow by role, never by value: `text-display` … `text-meta`, `rounded-nested` / `rounded-control` / `rounded-surface` / `rounded-full` / `rounded-none`, and `shadow-surface` / `shadow-overlay`. The roles are defined in `src/ui/shared/ui/theme.css`; `pnpm check` rejects raw values (`lint/design-token-plugin.ts`).
- Use `pnpm tauri` only through the scripts below. Never write to the UserDefaults domain `com.tokibi.Patrol`: it belongs to the installed Swift app.

## Adding state or an action

1. Change the Rust types: add the field to `ViewState` in `crates/core/src/view_state.rs`, or a variant to `Action` in `crates/core/src/action.rs`, and handle it in `Core::dispatch` (`crates/core/src/core.rs`) with a unit test.
2. Run `pnpm bindings`. It regenerates `src/ui/shared/core/generated/` through ts-rs. Commit the result.
3. Use the new field in the UI, and the new action through `dispatch`.

`pnpm check` fails when the committed bindings are stale: `scripts/check-bindings.sh` generates into a temp directory and compares, so it does not depend on git state. `Action` is an internally tagged serde enum (`{ "type": "selectChannel", "channelId": "..." }`), and fields are camelCase.

## Verification

All verification steps are defined in `package.json` scripts. Git hooks and CI only invoke these scripts and do not define their own checks.

| When | Trigger | Script |
| --- | --- | --- |
| commit | `.githooks/pre-commit` | `pnpm verify` |
| CI | `.github/workflows/ci.yml` (manual only, because of the Actions billing limit) | `pnpm verify` |

Do not bypass the pre-commit hook with `--no-verify`.

| Script | What it runs | Config |
| --- | --- | --- |
| `pnpm check` (auto-fix with `pnpm fix`) | `ultracite check`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and the bindings staleness check | `oxlint.config.ts`, `oxfmt.config.ts`, `ignore-patterns.ts`, `crates/core/clippy.toml` |
| `pnpm fallow` | Layer boundaries, dead code, duplication | `.fallowrc.json` |
| `pnpm test` | `vitest run` and `cargo test --workspace` | `vite.config.ts` |
| `pnpm build` | `tsc --noEmit && vite build` (output to `dist-web/`) | `tsconfig.json`, `vite.config.ts` |
| `pnpm verify` | `check`, `fallow`, `test`, `build` in that order | |
| `pnpm bindings` | Regenerates the TS types from the Rust types | `.cargo/config.toml` (`TS_RS_EXPORT_DIR`) |

Vite's output goes to `dist-web/`, not `dist/`: `dist/` holds the Swift app's release zips.

## Setup

- Node.js 24 or later, and pnpm (the version in `packageManager`).
- Rust: `rust-toolchain.toml` pins 1.100.1, which rustup installs on first use (`rustup toolchain install`). Tauri 2.13 needs rustc 1.92 or later, and macOS 27.2 refuses proc-macro dylibs built by 1.92, so do not lower the pin.
- `pnpm install` runs the `prepare` script, which sets `core.hooksPath` to `.githooks`.
- `pnpm tauri dev` runs the app with the Vite dev server. `pnpm tauri build --bundles app` builds `target/release/bundle/macos/Patrol Dev.app`.
- Debug builds only: `PATROL_OPEN_ON_LAUNCH=1` opens the panel about 1.5 s after launch, and `PATROL_DISPATCH_ON_LAUNCH=<channelId>` dispatches `SelectChannel` once about 3 s after launch. They are for screenshots and round-trip checks without clicking. Run the binary directly (`target/debug/patrol`, or the one inside the bundle) to see stderr.

## Dev and release builds

`src-tauri/tauri.conf.json` is the dev build: identifier `com.tokibi.Patrol.dev`, product name `Patrol Dev`. A dev build never shares data or notification settings with the installed Swift Patrol (`com.tokibi.Patrol`).

`src-tauri/tauri.release.conf.json` overrides them for a release: identifier `com.tokibi.Patrol`, product name `Patrol`. Pass it with `--config`:

```sh
pnpm tauri build --bundles app --config src-tauri/tauri.release.conf.json
```

## Change rules

- Add new checks to `package.json` scripts; do not edit `.githooks/` or `ci.yml` directly.
- Whenever relaxing a lint rule or adding an ignore, document the reason in the config file.
- Write code comments in Japanese, in the plain style of the existing Swift code.
