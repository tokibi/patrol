# AGENTS.md

Patrol is a macOS menu bar app that watches GitHub: a Rust core, a React UI and a thin Tauri shell. It was migrated from a Swift app (SwiftUI and a Swift package). The Swift code, its build files and the spike that measured the screen were removed after the migration; the last commit that holds them is `ce58ee4`. The comments that say "the Swift app" describe behaviour that was kept on purpose.

## Code structure

Decisions live in the Rust core. The UI only renders the core's `ViewState` and sends the user's intent back as an `Action`. The shell connects both to the OS.

| Path | Role |
| --- | --- |
| `crates/core/` | Package `patrol-core`. The core: `ViewState` (everything the UI draws), `Action` (every user intent) and `Core` (the port of the decision logic of the former Swift `AppController`, see "Core API and the tick protocol"), plus the models ported from the former Swift `Core` module (see "Core modules"). No tauri or objc dependencies, `#![forbid(unsafe_code)]`. Time, processes and the environment come in as arguments or traits: `clippy.toml` bans `SystemTime::now`, `Instant::now`, `Command::new` and `env::var` in this crate. The directory is `crates/core`, not `core/`, because macOS is case-insensitive and `Core/` is the Swift module |
| `src-tauri/` | Package `patrol`. The Tauri shell: the OS adapters for the core's traits and the glue to Tauri. Tray item and menu bar label (`tray.rs`, `menu_bar_label.rs`), the NSPanel and its placement and show/hide rules (`panel.rs`, `panel/nspanel.rs`), the global shortcut (`shortcut.rs`), the login item (`login_item.rs`), the settings file dialogs (`settings_dialog.rs`), the IPC between core and UI (`ipc.rs`), and the adapters listed in "Shell modules". Holds the `Core` in managed state behind a `Mutex`. `debug.rs` is compiled only in debug builds |
| `src/ui/shared/core/` | The only place that may import `@tauri-apps/api`. Provides `useViewState()` and `dispatch(action)`. `generated/` holds the TS types that ts-rs generates from the Rust types (committed, never edited by hand) |
| `src/main.tsx`, `src/ui/app/` | Entry point and app shell (`app.css` loads Tailwind and the tokens) |
| `src/ui/pages/` | One folder per screen. A page reads state with `useViewState`, sends actions with `dispatch`, and composes widgets. Today only `panel/` (see "UI structure") |
| `src/ui/widgets/` | One folder per screen region: `sidebar/`, `feed/`, `activity/`, `pane-resize/`. Takes props, does not talk to the core |
| `src/ui/shared/` | Code used by any page or widget. `ui/theme.css` holds the role tokens (font size, radius, shadow, colors). `i18n/` holds the English and Japanese copy (see "Languages") |
| `e2e/`, `playwright.config.ts` | Playwright (WebKit) tests of the panel UI, the smoke test of every story, and the README screenshots, see "E2E tests" and "Storybook" |
| `.storybook/`, `src/**/*.stories.tsx`, `src/ui/shared/storybook/` | Storybook: the config, a story next to every component, and the helpers the stories share (state access, surfaces). See "Storybook" |
| `crates/core/examples/e2e_view_state.rs` | Loads a fixture into a `MemoryStore`, applies actions (and, with `tickFailure`, a failed tick for the status card) and prints the `ViewState` as JSON. `systemLocale` (`"en"` or `"ja"`, default `"ja"`) is the OS language the core sees. With `--menu-bar` it prints the core's menu bar segments (`Core::menu_bar`) instead. The e2e tests, the stories and the README screenshots build every screen state with it |
| `lint/` | oxlint JS plugin that rejects raw font sizes, radii and shadows |
| `scripts/bindings.sh`, `scripts/check-bindings.sh` | Generate the TS types, and check that the committed ones are current |
| `scripts/package-release.sh`, `Makefile` | The universal release build, its checks and the zip with its SHA-256 (see "Dev and release builds"). The `Makefile` only wraps the scripts of `package.json` and this one |

## UI structure

The panel is one page. It renders `ViewState` and sends `Action` through `dispatch`; every interaction goes to the core (selection, jumps, collapsing, checks, activity tab, archive, pane drags, drag and drop with semantic drop targets, refresh). The only UI-side state is transient: the pointer position of a drag in progress and the hover.

```
app/app.tsx
  pages/panel/panel-page.tsx      Panel: the full-height sidebar, and on its right the status banner above one card (the channel
  |                               header with the feed and the activity, or the settings pane). Pane widths come from
  |                               layout.panelWidth; every callback becomes a dispatch.
  |                               dialog-host.tsx picks the dialog the core opened and keeps its last content for the 150 ms closing motion.
  +- widgets/sidebar/             Sidebar: the title row (app name, sync, add channel, settings), channel and query rows with the
  |                               item count (CountBadge, shared). use-reorder.ts reads pointer positions, reorder.ts and
  |                               drop-target.ts turn them into the semantic drop targets (unit tested)
  +- widgets/status-banner/       StatusBanner: the banner for authError / rateLimited / networkError, shown on both screens
  +- widgets/channel-header/      ChannelHeader: the selected channel, its settings button, and the activity toggle with the
  |                               unread count (feed.header.unreadActivityCount, sent even while the activity is hidden)
  +- widgets/feed/                Feed: query group cards (host issue in the header, a search error strip with 修正), pull request
  |                               and issue rows (ItemMetaLine), check summary and list, reviewers, labels. Scrolls to the
  |                               core's jump target, then reports it handled
  +- widgets/activity/            Activity: tabs, archive, day groups and event rows on a timeline
  +- widgets/pane-resize/         PaneResizeHandle: pointer capture, screenX delta, one report per frame, a layer over the
  |                               whole panel during a drag (keeps the resize cursor when the pointer leaves the handle)
  +- widgets/query-editor/        QueryEditor: the query dialog (form or raw search string, mode switch, hint, preview with copy)
  +- widgets/channel-editor/      ChannelEditor: name, SymbolPalette (the core's 32 symbols), toggles, the three delete footers
  +- widgets/alerts/              ImportConfirm and Notice (Swift's NSAlert, drawn in the panel)
  +- widgets/settings/            SettingsPane: switch, ShortcutRecorder (one keycap per element of shortcut.keys), HostRows,
  |                               AddHostRow, file buttons
  shared/ui/                      Primitives (SmallButton, PushButton, DialogFrame, ...) and the rendering rules (below)
  shared/core/                    useViewState, dispatch, openUrl (the only importer of @tauri-apps/api), generated/ types
  shared/i18n/                    LocaleProvider, useMessages, useLocale, the ja and en catalogs, the settings file error sentences
```

Widgets take props only, so they do not import `dispatch`; the page maps their callbacks to actions. The exception is the dialog and settings widgets: nearly every control is one `Action`, so they take `onAction: (action: Action) => void` and build the `Action` themselves; the page passes `dispatch`. A widget that must be clickable as a whole puts an `absolute inset-0` button behind its content and lifts the real links and buttons above it with `relative` (a button cannot contain a button or a link). `SymbolIcon` is `pointer-events-none` so the icons never swallow that click. Widgets read their copy with `useMessages()` and the locale with `useLocale()` from `shared/i18n`; that is not a way to the core, so it does not break the props-only rule.

### Rendering rules

The spike was a throwaway Tauri prototype that measured the Swift panel. The text and layout rules it found are kept here and in the code that applies them. The UI redesign (PR #2) replaced the measured colours, type scale and dialog chrome with its own values; those rows describe the current values.

| Rule | Where |
| --- | --- |
| Colors are CSS variables with a light and a dark value (`--ink`, `--chrome`, `--panel`, ...). The chrome (outer frame, sidebar) and the panel (the right-hand card) are two tones. Text in `--ink-secondary`, `--ink-tertiary` and the status colours is at least 4.5:1 on the chrome and the panel in both schemes (the redesign's lighter values were hard to read). Placeholders use the lighter `--ink-placeholder`, so they do not look like values. Notice strips and timeline nodes use opaque colours, so the grey behind them does not tint them | `shared/ui/theme.css` |
| Type roles, size / line height in px: heading 16/20, title 13.5/18, body 13/16, meta 12/16, micro 11/15. Headings share `tracking-heading`; pane title rows share `h-header` (44 px) | `shared/ui/theme.css` |
| Native scrollbars hidden; an overlay thumb is drawn | `scroll-area.tsx` |
| Two-line titles break like Core Text (`pushOut`), by measuring in the DOM | `typography.ts`, `title-link.tsx` |
| Check names truncate in the middle, measured in the DOM | `typography.ts`, `middle-truncated.tsx` |
| Text widths snap to device pixels (`data-snap`, applied by `useSnappedText`) | `typography.ts`, `use-typography.ts` |
| `text-spacing-trim: normal; text-autospace: no-autospace` on the body, `text-autospace: normal` only on two-line titles; no `-webkit-font-smoothing: antialiased`, which draws text thinner than the system does; the focus ring shows only for keyboard focus (`:focus-visible`) | `app/app.css`, `title-link.tsx` |
| Relative times use Apple's formatting, recomputed on a 15 s timer (the core carries no clock for the UI). The units and their boundaries were fitted to Apple's formatter; the words come from `Intl.RelativeTimeFormat`, which matches Apple's output in both languages | `format.ts` (`relativeTime`, tested against 570 Apple samples per language in `relative-time.samples.tsv` and `relative-time.samples.en.tsv`), `use-now.ts` |
| The grouped Form and the controls it draws (pop-up button, switch, bordered button, text field, menu). Structural selectors (row separators, control heights, the switch's pseudo-elements, the dialog motion) live in `native-form.css`; fonts and radii stay roles in the TSX. **That file is outside Tailwind's layers, so its rules beat utility classes on the same element**: put a property in the CSS file or in the class, not both | `shared/ui/native-form.css`, `form.tsx`, `popup-button.tsx`, `switch.tsx`, `text-field.tsx`, `push-button.tsx` |
| Dialog chrome: dimmed backdrop, 48 px title row with an icon and close, 1 px rule. The dialog is at most the panel's height: the content takes the rest of it, the editor body scrolls and the footer stays visible (`dialogs.spec.ts` checks every dialog state at the 600 px panel). Esc closes, Return presses the `data-default` button (also in the raw search field, whose value is one line), a 150 ms scale/fade. The pop-up menu is HTML, in a portal with `position: fixed`; the selected item opens over the button's value, and a press outside only closes it (the click is swallowed) | `dialog-frame.tsx`, `popup-button.tsx` |
| Esc closes the topmost layer: `useEscape(handler, ESCAPE_LAYER.x)`; dialog above the add-host field above the settings pane. Layers are explicit because effects of a child run before its parent's | `use-escape.ts` |
| Two-step delete (4 s) is UI state; only the confirmed `deleteQuery` / `deleteChannel` goes to the core | `destructive-button.tsx` |
| A text field keeps its own draft and sends an `Action` per change. The core's value is copied in only while the field is not focused, because the reply is asynchronous | `text-field.tsx` |
| SF Symbols come from `patrol-symbol://`; the PNG is the symbol's natural box times the scale, so the span takes that box | `symbol-icon.tsx` |

`TitleLink` and `MiddleTruncated` have no React children: a layout effect writes their text, because the passes above mutate the DOM text and must not fight React's reconciliation. `observeResize` (`shared/ui/resize.ts`) re-runs them when the width changes.

## Languages

The panel, the notifications, the seeded data and the status item's menu come in English and Japanese. The core holds no words: it decides which language applies and sends kinds and values, and the UI and the shell write the words.

- **Which language.** The shell reads the OS preferred languages once at launch (`NSLocale.preferredLanguages`, `system_locale.rs`) and passes `Core::new` the first one that is English or Japanese, or English when none is (macOS picks a bundle localization the same way). The choice in Settings → General (`Language`: system, English, 日本語) is persisted under `language`, and `Core::locale()` resolves it against the OS language. `ViewState.locale` is the resolved locale and `settings.language` is the choice.
- **Where the copy lives.**

  | Copy | Owner |
  | --- | --- |
  | The panel: every label, dialog, setting, relative time, and the sentence of each settings file error | `src/ui/shared/i18n/messages/ja.ts` and `en.ts`. `ja.ts` defines the shape, so a key missing from `en.ts` is a type error |
  | The name of a new channel or query | The UI catalogs; the UI sends it in `AddChannel { name }` / `AddQuery { name }` |
  | macOS notification titles, the names of the channels and queries made on the first launch, the status item's right-click menu | `src-tauri/src/copy.rs`. The core passes kinds (`NotificationTitle`) and asks for `InitialNames` with its locale |
  | The settings file's header comment | Fixed in English (`settings_file.rs`); it is part of the file format, not copy |
  | AppKit's own UI (the open and save panels) | macOS, in the OS language (`CFBundleLocalizations` in `src-tauri/Info.plist`) |
  | stderr logs and the debug hooks | Japanese only |

- **Data keeps its language.** The default channels and the preset queries are written to the store on the first launch, with names in the language of that moment, and are not renamed later. Names the user typed are never translated.
- **Errors are data.** The core sends `QueryError`, `HostErrorKind`, `SettingsFileError` and `NoticeView` variants with their values; the UI writes the sentence. GitHub's own search errors (`QueryError::Search`) and the OS's file errors are shown as they came. Snapshots written before this change hold Swift's Japanese strings (`errorMessage`, `message`); the readers in `models.rs` map the known ones back to kinds.
- **In the UI** a widget reads its copy with `useMessages()`, and the formatters take the locale (`relativeTime`, `dayBucketLabel`, `shortTime`). `PanelPage` provides the core's locale and keeps `<html lang>` equal to it.
- **Adding copy.** Add the key to both catalogs. English uses Title Case for buttons, menu items, dialog and pane titles, section headers and tabs, and sentence case for everything else.

## E2E tests

`pnpm e2e` runs Playwright with WebKit against `vite --mode e2e`. There is no shell: `shared/core/bridge.ts` branches on `import.meta.env.MODE === "e2e"` to `e2e-bridge.ts`, which exposes `window.__patrolE2e` (`setViewState`, the recorded `dispatched` actions and `opened` URLs). Vite removes the branch in the production build; check with `grep -r __patrolE2e dist-web` after `pnpm build`.

- **States come from the real core.** `e2e/core-state.ts` runs the `e2e_view_state` example (a fixture plus a list of `Action`s) and the test injects the JSON. The UI has no state-building code of its own. The example is built once per process and a private copy of its binary is run directly (a state costs milliseconds, not a `cargo run`; the copy is checked to start, because macOS kills a binary that another process's `cargo build` relinks at that moment).
- **Time is fixed** with `page.clock`, the time zone is `Asia/Tokyo`, and the color scheme is set per test with `emulateMedia`.
- **The tests run in Japanese** because the example's `systemLocale` defaults to `"ja"`. A test of the English panel patches the fixture with `systemLocale: "en"`.
- **README screenshots.** `pnpm screenshots` runs the skipped `README screenshots` tests of `panel.spec.ts` with `PATROL_README_SCREENSHOTS=1`. It renders `e2e/fixtures/readme-en.json` and `readme-ja.json` (the same data in each language) in light and dark, and `e2e/readme-frame.ts` puts each panel on a desktop background below a menu bar that shows the core's segments (`coreMenuBar`). It writes `docs/images/panel-light.webp`, `panel-dark.webp`, `panel-ja-light.webp` and `panel-ja-dark.webp`, named like the diagrams, and the READMEs pick one with `<picture>`. The images are WebP at quality 90 (about 15% of the PNG size, no visible difference), encoded by `cwebp`: install it with `brew install webp`. Change both fixtures together.
- **SF Symbols** are rendered locally by `e2e/scripts/render-symbol.swift` and served by `e2e/symbols.ts` at `/__symbols/`, cached in the git-ignored `e2e/.cache/` (the licence forbids committing them). macOS only.
- `e2e/dialog-states.ts` lists every dialog and settings state (query form, raw, hint, one host; channel normal, new, delete stages; import confirm, notices; settings with shortcut, recording, add host) as fixture + `Action`s (+ a `patch` of fixture keys). `dialogs.spec.ts` and `settings.spec.ts` render each in light and dark and drive the controls, asserting the dispatched actions. `dialogs.spec.ts` also checks that each dialog and its default button fit inside the 600 px panel. The demo fixture is a legacy-format store, so the core seeds a muted channel; the "delete blocked" state patches `channels.v1.mutedSeeded`.
- Assertions are on observable behavior: what the panel shows and which actions it sends.
- `e2e/storybook.spec.ts` is the smoke test of Storybook, see below. `playwright.config.ts` starts both dev servers (port 1421 for the app, 6007 for Storybook).
- Install the browser once with `pnpm exec playwright install webkit`.

## Storybook

Every UI component has a story, so the components can be browsed and reworked in isolation. Storybook 11 with `@storybook/react-vite` (it supports Vite 8, React 19 and TypeScript 7; with TypeScript 7.0 Storybook cannot read prop types, so the Controls panel shows the args of each story and no prop table).

- `pnpm storybook` serves it on http://127.0.0.1:6006 and does not open a browser. `pnpm storybook:build` writes `storybook-static/` (git-ignored, excluded from lint). Icons render only in the dev server (see SF Symbols below).
- **A new component gets a story in the same commit.** Put `<component>.stories.tsx` next to it, titled `<layer>/<folder>/<Component>` (`shared/ui/PushButton`, `widgets/feed/Feed`). Add a story for each meaningful state (empty, error, collapsed and expanded, long text, every dialog mode). Log callbacks with `fn()` from `storybook/test`. Stories follow the layering of the component they sit next to (a widget story imports only `shared`), and the smoke test fails when one throws or logs a console error.
- **Data comes from the real core, never from hand-built `ViewState`s.** `e2e/story-states.ts` lists named states (fixture + `Action`s + optional fixture `patch`, and it includes the dialog and settings states of `e2e/dialog-states.ts`). `.storybook/core-states.ts` is a Vite plugin: the virtual module `virtual:patrol-view-states` runs the `e2e_view_state` example for every name each time the dev server or the build loads it, so the data cannot drift from the core (restart Storybook after changing the core). Stories read it through `src/ui/shared/storybook/core-states.ts` (`viewState`, `mainScreen`, `activityOf`, `settingsOf`, `dialogOf`, `queryGroups`, `pullRequest`, `issue`, `activityRow`) and pass slices to the widget. To get a new state, add it to `STORY_STATES`. Primitives in `shared/ui` take plain props.
- **Bridge.** `.storybook/vite-plugins.ts` replaces `shared/core/bridge.ts` with `.storybook/mock-bridge.ts`: `dispatch` and `openUrl` go to the Actions panel, and `PanelPage` gets the state named by the story parameter `viewState`. The `Action`s do not change the state, because no core runs in the browser.
- **Look.** `preview.tsx` loads `app.css`. The toolbar toggle (system, light, dark) rewrites the `prefers-color-scheme` media rules of the loaded CSS (`.storybook/theme.ts`), because the theme in `theme.css` is a media query. `Date.now()` is fixed to the demo fixture's "now" (`.storybook/fixed-clock.ts`), so relative times are stable. A second toolbar global, `locale` (日本語 by default, English), wraps every story in `LocaleProvider`; the data stays the Japanese demo data. `PanelPage` stories follow the state's own `locale`. `shared/storybook/surfaces.tsx` puts a component on the surface it has in the panel (`onChrome`, `onCard`, `onDialog`).
- **SF Symbols** take the e2e path: `symbol-icon.tsx` uses `/__symbols/` when `MODE === "e2e"` or `import.meta.env.STORYBOOK === "true"`, and the dev server serves them through `e2e/symbols.ts` from the git-ignored `e2e/.cache/`. They are never part of `storybook-static/` (the licence).
- **Smoke test.** `e2e/storybook.spec.ts` opens one preview iframe of the dev server, switches through every story with the Storybook channel, and fails on a story that does not finish rendering or on any console error or page error (except Safari's `ResizeObserver loop` notice, which the title measuring pass causes). It runs with `pnpm e2e` (about 30 s), not in `verify`, because it needs WebKit and macOS like the rest of e2e.
- `.storybook/` has its own fallow zone (`storybook`, which may read `e2e`, `ui-shared` and `ui-app/app.css`). Story files sit in the zone of their component.

## Core modules

The modules were ported one by one from the Swift `Core/Sources/Core/` files, which are no longer in the tree (see `ce58ee4`). The "Swift source" column names the file a module came from. Behaviour, normalization, seeded defaults and migrations were kept 1:1, odd corners included, and the tests in `crates/core/tests/swift_compat.rs` and `swift_import.rs` keep reading data that the Swift app wrote.

| Module | Swift source | Contents |
| --- | --- | --- |
| `models` | `Models.swift` | `LabelTag`, `LatestComment`, `PullRequest` (`Check`, `Reviewer`), `Issue`, `WorkItem`, `QuerySnapshot` (with `QueryError`), `HostIssue` (with `HostErrorKind`), `Snapshot`. The errors are data, not Swift's Japanese messages; reading still accepts the Swift app's `errorMessage` and `message` (see "Languages") |
| `channels` | `Channels.swift` | `ChannelConfig`, `ChannelConfigStore` (seeds the default and muted channels once) |
| `queries` | `Queries.swift` | `QueryConfig`, `QueryConfigStore`, `reassigning_channel` |
| `hosts` | `Hosts.swift` | `GitHubHost`, `HostStore`, and `GitHubEndpoint` (defined in `GitHubClient.swift` in Swift, here because `GitHubHost::endpoint` returns it) |
| `query_form` | `QueryForm.swift` | `QueryForm`: form model and its search string |
| `settings_file` | `SettingsFile.swift` | YAML settings file `export` / `decode`. `settings_file/yaml.rs` ports the Yams composer, resolver and constructor on top of `libyaml-safer` so the output is byte-identical to the Swift app's and errors point to the same line. Errors are `SettingsFileError { line, kind }`, one `SettingsFileErrorKind` per message the Swift app wrote; the UI writes the sentence. `export` writes the fixed header comment `# Patrol channels and queries` in every language (the Swift app wrote a Japanese one; reading ignores comments) |
| `ids` | (Swift `UUID`) | `QueryId`, `ChannelId`, `HostId`, `TimelineEventId` newtypes, and `IdGenerator` |
| `date` | (Swift `Date` coding) | serde adapter for persisted dates |
| `kv_store` | (Swift `UserDefaults`) | `KeyValueStore` and the in-memory `MemoryStore` |
| `github` | `PollingService.swift` (`GitHubFetching`), `GitHubClient.swift`, `TokenProvider.swift` (`TokenError`) | The contract shared with polling: `GitHubFetching`, `GitHubClientError`, `QueryFetchResult`, `TokenError` |
| `github::client` | `GitHubClient.swift` | `GitHubClient` (implements `GitHubFetching`: `viewer_login`, `fetch_queries`) and the `TokenSource` trait it takes the token from. Builds the batched GraphQL document and request, maps HTTP status to `GitHubClientError` |
| `github::decode` (private) | `GitHubClient.swift` (response decoding) | Reads the GraphQL response and normalizes it: latest check run per name, check order (ties by name in NFC scalar order, which is Swift's `String <`; names that are canonically equivalent are one name), rollup state correction, the two latest-comment streams, per-query error isolation |
| `github::transport` | (Swift `URLSession`) | `HttpTransport` trait and `HttpRequest` / `HttpResponse` / `TransportError` |
| `auth` | `Auth/` | `CommandRunner` trait with `CommandError` (`CommandRunning`, `CommandError`, `CommandFailure`) and `TokenProvider` (caches `gh auth token` per hostname behind a `Mutex`), plus `HostTokenSource`, the per-host `TokenSource` |
| `polling` | `Polling/SnapshotDiff.swift`, `SnapshotStore.swift`, `PollingService.swift` | `polling::snapshot_diff` (`Event`, `events`), `polling::snapshot_store` (`SnapshotStore`, key `snapshot.v1`), `polling::service` (`PollingService`, `TickOutcome`, `TickError`, the `TokenRefresher` trait, `ClientFactory`, `Clock`). `PollingService` is a plain struct with `&mut self` methods (`tick`, `next_tick_delay`, `invalidate_schedule`); the shell serializes access. It depends only on `GitHubFetching`; hosts are fetched concurrently with `futures::future::join_all` (no async runtime in the core) |
| `timeline` | `Timeline.swift` | `TimelineEvent` (`make` takes the id as an argument), `TimelineEntry`, `TimelineStore` (key `timeline.v1`, newest first, `MAX_EVENTS` = 200) |
| `notifier` | `Notifier.swift` | `contents(events, channels)` → `NotificationContent` (channel toggles, de-duplication per channel, item and kind). The title is a `NotificationTitle` kind; the shell writes its words |
| `locale` | (none) | `Locale` (`en`, `ja`), `Language` (`system`, `en`, `ja`), `LanguageStore` (key `language`) and `InitialNames`, the names of the data made on the first launch, which the shell passes in. See "Languages" |
| `app_state` | `AppState.swift` | `AppState` (plain struct, turned into `ViewState` by `Core::view`), `AppStatus` (kind only: `AuthError` carries no message, the copy belongs to the UI), `BadgeSegment`. Persists `selectedChannelID` and `collapsedSections` through `KeyValueStore`. `channel_item_count` is the per-channel count that `badge_segments` also uses |
| `core` | `App/AppController.swift` | `Core`, `TickInput`, `MenuBarState` / `MenuBarSegment`, `LocalOffset` and `polling_service`: the decisions around each poll tick and the user operations. `core/sidebar_ops.rs`, `core/dialog_ops.rs` and `core/settings_ops.rs` hold the `Action` handlers by area; `core/fixture.rs` and `core/panel_tests/` hold the test fixture and the panel tests |
| `action` | (intents in the SwiftUI views) | `Action`: every user intent of the panel, with `ChannelEdit` and `FileFailure`. Deserialize + TS only |
| `effect` | (side effects in `AppController`) | `Effect`: what the shell must do after an operation (see "Effects") |
| `layout` | `PanelView`, `PaneResizeHandle`, `SidebarView` | `PaneWidths`, `PaneHandle`, the clamping ranges and the panel width. dx is rounded and a boundary drag keeps the sum of its two panes |
| `panel_state` | `PanelView` `@State`, `AppController.DefaultsKey` | `PanelState`: screen, dialog, pane widths, activity visibility and tab, jump target, collapsed sidebar groups and expanded checks. Persists the UI prefs (see "Persisted keys") |
| `sidebar_tree` | `SidebarView`, `SidebarReorderHandle` | `channel_groups` (display grouping with the trailing unaffiliated group), `moved_queries` and `moved_channels` (the drag rules; the UI sends semantic drop targets, never coordinates) |
| `dialog` | `QueryEditorView`, `ChannelEditor*`, `SymbolPalettePicker` | `Dialog` (a union: query editor, channel editor, import confirmation, notice), `QueryEditorSession` (QueryForm canonicalisation, comma-label splitting, the mode-switch hint) and `SYMBOL_PALETTE` |
| `shell_settings` | `SettingsView`, `KeyboardShortcuts` | `ShellSettings`: launch at login and the global shortcut, which the core persists and the shell applies |
| `shortcut_keys` | `KeyboardShortcuts`' recorder | The one key table: Carbon key code and `KeyboardEvent.code`. `record(code, modifiers)` decides what a pressed key means (Esc cancels the recording, Backspace/Delete clears the value and the recording goes on, command/option/control required except F1 to F20, shift alone is not enough, unknown keys rejected; it follows `RecorderCocoa.swift` of KeyboardShortcuts, and leaves out its AppKit-only checks: conflicts with the app menu and the system shortcuts, and the sandboxed macOS 15.0/15.1 restriction), `keys` gives the keycaps to display, one element each (the modifiers in ⌃⌥⇧⌘ order, then the key, e.g. `["⌥", "⌘", "P"]`). The shell parses `code_for_carbon` as the plugin's `Code` |
| `view_state` | `PanelView`, `SidebarView`, `FeedView`, `ActivityView`, `ItemRows`, `CheckViews`, `SettingsView` | `ViewState` and its tree, one file per area (`sidebar`, `feed`, `activity`, `settings`, `dialog`). Built by `Core::view` from a `ViewContext` |
| `collections` | (Swift `Dictionary(uniquingKeysWith:)`) | `first_by_key` |
| `swift_import` | (Swift `UserDefaults`) | `PlistValue`, `convert(key, value)`, the `PreferencesSource` trait and `import_on_first_launch`: the first-launch import of the Swift app's data (see "Importing the Swift app's data") |

Rules for ported modules:

- **Persistence goes through `KeyValueStore`.** The core never touches files. The trait is `get(key) -> Option<String>` and `set(key, value)`, and every value is JSON text. Each store takes an `Arc<dyn KeyValueStore>` in its constructor. Keep the Swift key names (`channels.v1`, `channels.v1.mutedSeeded`, `sections.v1`, `hosts.v1`, ...) so the Swift app's UserDefaults can be imported by copying values key by key: a `Data` value becomes its JSON text, a `Bool` becomes `true` / `false`. The shell implements the trait (`FileStore`: JSON files under Application Support); tests use `MemoryStore`.
- **Persisted JSON keeps the Swift `Codable` keys and shapes** (`{type, value}` for `WorkItem`, `hostID`, `avatarURL`, ...), including the defaults for missing keys in the custom `init(from:)`. `nil` optionals are omitted, as Swift does.
- **Dates** use `#[serde(with = "crate::date")]`: written as ISO 8601, read as ISO 8601 or as the Swift reference-date `Double` (seconds since 2001-01-01).
- **IDs** are newtypes over `Uuid`, parsed in either case (hyphenated form only, like `UUID(uuidString:)`) and written in uppercase.
- **Time and randomness are injected.** `settings_file::decode` takes an `IdGenerator` where Swift called `UUID()`; `TimelineEvent::make` takes the event id; `PollingService` takes a `Clock` (`Box<dyn Fn() -> DateTime<Utc>>`) where Swift injected `now`.
- **No HTTP and no processes in the core.** The core talks to the network only through `HttpTransport` and starts processes only through `CommandRunner` (clippy bans `Command::new`). The shell implements both (`ReqwestTransport`, `ProcessCommandRunner`) and passes them to `GitHubClient::new` and `TokenProvider::new`. Tests use test doubles: `StubTransport` (`github/transport.rs`) and `FakeRunner` (`auth/command_runner.rs`), which stand in for the Swift `URLProtocol` stub and `FakeRunner`. The rules `ProcessCommandRunner` follows (127 means not found, stderr is trimmed, pipes are drained before waiting) are written on the `CommandRunner` trait for the shell implementation.
- **Requests and decoding match Swift.** The GraphQL document is byte-for-byte the one Swift sent, and the variables, headers and batching (one request per host) are the same, because API behaviour and rate-limit cost depend on them. Only JSON string escaping differs (Swift's `JSONEncoder` writes `/` as `\/`). `search_document_matches_the_swift_document` pins the document. Errors Swift threw as `URLError` or `DecodingError` become `GitHubClientError::Transport`.
- **`KeyValueStore` cannot delete a key.** Where Swift removed a `UserDefaults` key (`SnapshotStore::clear`, an unset `selectedChannelID`), the core writes the JSON text `null`, and reading treats `null` like a missing key.
- Do not use `serde_yaml`-style typed parsing for the settings file. Swift's reading rules (YAML 1.1 booleans, quoting, line numbers in errors) come from Yams/libyaml, so keep them on the libyaml port.

### Core API and the tick protocol

`Core` (`crates/core/src/core.rs`) owns `AppState`, the stores, the `Clock` and the `IdGenerator`. It is synchronous and never holds a lock across an `await`: the shell keeps it behind a `Mutex` and runs the poll loop itself.

```rust
Core::new(store: Arc<dyn KeyValueStore>, clock: Clock, ids: Box<dyn IdGenerator + Send + Sync>,
          system_locale: Locale, initial_names: fn(Locale) -> InitialNames) -> Core
core.locale() -> Locale                 // the saved Language resolved against the OS locale
core.dispatch(Action) -> Vec<Effect>   // every panel intent (see `action.rs`); the effects run in order
core.view() -> ViewState                // locale, status, layout, sidebar, screen (main: feed + activity, or settings), dialog
core.startup_effects() -> Vec<Effect>   // run once at launch (registers the saved shortcut)
core.with_local_offset(LocalOffset)     // UTC offset of the user's time zone, for the activity's day groups (default UTC)
core.menu_bar() -> MenuBarState         // segments in channel order
core.begin_tick() -> TickInput          // re-reads queries, hosts and channels from the stores
core.finish_tick(TickOutcome) -> Vec<NotificationContent>
polling_service(transport, runner, clock) -> PollingService
```

The shell runs one loop iteration like this:

1. Lock the core, call `begin_tick`, unlock.
2. Run `PollingService::tick(&input.configs, &input.hosts)` outside the lock.
3. Lock the core, call `finish_tick(outcome)`, unlock, then deliver the returned notifications and emit the new `ViewState` and `MenuBarState`.
4. Sleep for `PollingService::next_tick_delay()`, interruptibly.

`Effect::RefreshNow` (from `RefreshNow`, the host and import operations, and closing the query editor) means: call `PollingService::invalidate_schedule()`, then interrupt the sleep so the next tick runs at once. `Core::new` loads the saved snapshot and timeline for the first paint; the snapshot does not go to the diff, so a restart does not notify about changes made while the app was closed.

Operations that stay outside `Action`: `reload_channels`, `export_settings_file`, `decode_settings_file` (takes ids from the generator, saves nothing) and `apply_imported_settings`. The settings-file actions (`ExportSettings`, `ImportSettings`, `SettingsFileRead`, `SettingsFileFailed`, `ConfirmImport`) call them.

### Effects

`Core::dispatch` returns `Vec<Effect>` (`effect.rs`). The shell runs them in order (`ipc::run_effects`):

| Effect | Meaning |
|---|---|
| `RefreshNow` | `invalidate_schedule()`, then wake the loop |
| `SetLaunchAtLogin(bool)` | Register or remove the login item. On failure the shell reports the real state with `Action::SyncLaunchAtLogin` |
| `RegisterShortcut(Option<Shortcut>)` | Register the global shortcut (`None` removes it). `Shortcut` is a Carbon key code and modifiers |
| `ExportSettings { text }` | Write `text` to a file the user picks. On failure send `Action::SettingsFileFailed` |
| `ImportSettingsRequested` | Let the user pick a file and send its text with `Action::SettingsFileRead`; on failure `SettingsFileFailed` |
| `Quit` | `app.exit(0)`. Sent by `Action::Quit`, which the panel dispatches on command-Q (`use-quit-key.ts`; the Swift app has a hidden button for it). Not checked in the real app (no key events allowed in the run): if the OS menu claims command-Q first, it quits as well. A recorder that is recording takes the key first |
| `ApplyLocale(Locale)` | Relabel the native right-click menu of the status item (`tray::apply_locale`). Sent by `Action::SetLanguage` |

The shell implements all seven (see "Settings effects"). The core persists a setting the shell applies (`launchAtLogin`, the shortcut) and shows it from `ViewState`, so the UI never keeps its own copy.

### Persisted keys

UI prefs go through `KeyValueStore` under the Swift `UserDefaults` key names, so the import copies them. Values are JSON: a number, a bool, or an array of uppercase UUID strings. An unset key is written as `null`.

| Key | JSON | Owner | Meaning |
|---|---|---|---|
| `selectedChannelID` | string or `null` | `app_state` | Selected channel |
| `collapsedSections` | array of query ids | `app_state` | Collapsed query groups in the feed |
| `collapsedSidebarChannels` | array of strings (channel id, or `unaffiliated`) | `panel_state` | Collapsed sidebar groups |
| `sidebarWidth` | integer | `panel_state` | Sidebar width, 160 to 400, default 200 |
| `workColumnWidth` | integer | `panel_state` | Feed width, min 300, default 390 |
| `rightPaneWidth` | integer | `panel_state` | Activity width, 260 to 700, default 390 |
| `rightPaneVisible` | bool | `panel_state` | Activity pane visible, default true |
| `launchAtLogin` | bool | `shell_settings` | Launch at login |
| `KeyboardShortcuts_togglePopover` | string holding `{"carbonKeyCode":..,"carbonModifiers":..}`, or `null` | `shell_settings` | Global shortcut, in the format of the Swift KeyboardShortcuts library |
| `language` | `"system"`, `"en"` or `"ja"` | `locale` | Language chosen in the settings, default `system`. Not a Swift key, so the import never writes it |

Widths are written when a drag ends (`EndPaneDrag`), not on every move. First-run fallbacks read keys that the import copies: the feed width falls back to `popoverWidth` minus the sidebar, the activity width to `notificationColumnWidth`, and the visibility to `notificationsPaneVisible` or `timelinePaneVisible`. Everything else on the screen (open dialog, current screen, activity tab, expanded checks, jump target) is in memory only and resets on restart.

The core does not port the legacy `UserDefaults` migrations (`migrateLegacy*` in `AppController`). The Rust app imports data that the Swift app has already migrated, so those keys are never read.

The fallback "tray" icon for the menu bar without segments, and the copy for each status kind, are the shell's and the UI's job.

IPC: `view_state` returns the current state for the initial load as a `ViewStateUpdate` (`{ revision, view }`). `dispatch(action)` calls the core and then emits the event `state` with the new `ViewStateUpdate`. `useViewState` reads `view_state` once and then follows `state`. The revision is assigned by the shell (see "Revisions") and the response and the events share one sequence. The bridge (`shared/core/bridge.ts`) drops an update whose revision is not newer than the one it has, and hands only `view` to the callers, so `e2e-bridge.ts` and the Storybook mock bridge, which feed a bare `ViewState`, are unchanged.

## Shell modules

`src-tauri/src/` implements the core's traits against the OS. Each adapter is its own module with tests. Migration step 5b built them and step 5c wired them to the real `Core` (see "Wiring and the polling loop").

| Module | Implements | Notes |
| --- | --- | --- |
| `http_transport` | `HttpTransport` (`ReqwestTransport`) | Ephemeral: no cookie store, no cache. 15 s connect and read timeouts (Swift's `timeoutIntervalForRequest` is an idle timeout, not a total one) and a 60 s total timeout (`REQUEST_TOTAL_TIMEOUT`, from the start of the request to the end of the body), because a server that drips bytes never trips the idle ones and `join_all` in the core would wait for that host forever. **Redirects are never followed** (`Policy::none()`): a followed redirect carries the `Authorization` header to the redirect target, so a host could leak the token. A 3xx comes back as an `HttpResponse` and the core turns it into an error. Sets `User-Agent: Patrol/<version>` because the GitHub API rejects requests without one (URLSession added one itself). TLS is the system's (`native-tls`), so keychain CAs of GHES hosts are trusted |
| `command_runner`, `login_path` | `CommandRunner` (`ProcessCommandRunner`) | `/usr/bin/env <executable> <args>`, so `env` resolves PATH. Exit 127 and a failed spawn mean `ExecutableNotFound`; other non-zero exits are `Failed` with trimmed stderr; stdout and stderr are drained before waiting. **A child that runs longer than 30 s (`COMMAND_TIMEOUT`, for example `gh` stuck on a keychain prompt) is killed and reaped, and the call returns `Failed { stderr: "<command> が…以内に終わらなかった" }`**, which the core turns into `NotLoggedIn` and so the auth banner for that host (`ExecutableNotFound` would wrongly say that gh is not installed). The timeout covers reading the pipes too. **The child's PATH is the user's login-shell PATH, which differs from the Swift app on purpose.** A GUI-launched app (Finder, login item) only gets `PATH=/usr/bin:/bin:/usr/sbin:/sbin`, so `gh` from Homebrew or a mise shim is not found. `LoginPath` (`login_path.rs`) runs `$SHELL -i -l -c` (`/bin/zsh` if `SHELL` is unset; stdin is null) once at startup in the background and takes the text between two unique markers, because rc files may print other output. The command is `/usr/bin/printf START; /usr/bin/printenv PATH; /usr/bin/printf END`: external commands only, so it means the same in sh, bash, zsh and fish (`${PATH}` is not fish syntax, and fish's `PATH` is a list that it exports colon-joined). Tests run real `/bin/sh` and `/bin/zsh` with `HOME` and `ZDOTDIR` on a temp directory, and fish when it is installed `-i` is needed because mise is activated in the interactive rc. It is killed after 5 s. On failure, timeout or empty output it logs the reason to stderr and the runner keeps the inherited PATH. Only a success is cached: after a failure the next `get` asks again, but at most once per minute, so a slow rc at login does not leave `gh` unfound for the whole session and a broken rc does not add 5 s to every poll. The runner waits for the resolution (bounded by that timeout) before its first child, so the first `gh auth token` already gets the right PATH, and passes it with `Command::env("PATH", ...)`: the app's own environment is never changed (`set_var` is unsafe) |
| `file_store` | `KeyValueStore` (`FileStore`) | One file per key, `<escaped key>.json`, under `app.path().app_data_dir()` (`~/Library/Application Support/<identifier>/`). Temp file in the same directory, then rename. Keys are escaped (`%XX` for everything except `[A-Za-z0-9_-]` and non-leading `.`), so a key can never leave the directory. **The store never reads or writes UserDefaults**: importing the Swift app's values is a separate, read-only step (`swift_preferences`, see "Importing the Swift app's data") |
| `notification`, `notification/user_notifications` | `NotificationContent` delivery (`NotificationPresenter`) | `UNUserNotificationCenter` through `objc2-user-notifications` directly, as the Swift `UserNotificationPresenter` did (the `user-notify` crate cannot set a sound). `start` (main thread) sets a `define_class!` delegate, which is leaked on purpose because the center holds it weakly, and asks for authorization `[.alert, .sound]`. The delegate opens the `url` of the `userInfo` on a click of the notification itself, through `ipc::is_openable`, and presents `[.banner, .sound]` while the app is frontmost. `present` sends the title, body, `userInfo` and `UNNotificationSound.default`. Without a bundle id (`cargo run`) and off macOS, `start` logs once and `present` does nothing. Tests build the real `UNMutableNotificationContent` (no bundle needed) and check the sound, the `userInfo` and that the delegate class registers. Delivery itself is checked by hand: `PATROL_NOTIFY_ON_LAUNCH=<url>` in a bundled debug build |
| `menu_bar_label`, `menu_bar_label/appkit` | (Swift `MenuBarLabel`, `statusItemClicked`) | `menu_bar_label.rs` is OS independent: it draws the core's `MenuBarState` directly (no segments means the fallback icon), `layout` (6 pt between segments, hit ranges), `hit_test`, `resolve_click`. `appkit.rs` draws the template `NSImage` with a drawing handler (SF Symbols at 13 pt medium, `NSAttributedString` counts, 18 pt high). Unlike the Swift app, it shows no CI failure warning. Never draw it in the webview |
| `tray` | status item | `set_label(app, MenuBarState)` sets the image on the `NSStatusItem` button, then calls `tray.set_title(None)` so tray-icon's click view follows the new width. The core connection is `StatusItemCallbacks` (`selected_channel`, `on_select`, `on_refresh`); `for_core(app)` connects them to the core (the selection is the `selected` channel of `Core::view`, the other two go through `ipc::apply`). Left click: select the clicked segment; if the panel is open and the channel differs only select, otherwise toggle the panel. Right click: the native menu 今すぐ同期 / Patrolを終了 (Sync Now / Quit Patrol in English; the words are in `copy.rs`, chosen by the core's locale at launch and on `Effect::ApplyLocale`) |
| `symbol_scheme`, `appkit_symbol` | custom URI scheme `patrol-symbol` | `patrol-symbol://localhost/<name>?size=13&weight=medium&scale=2` returns the system SF Symbol as a black PNG (404 for unknown names, 400 for a bad query), cached in memory, with `Access-Control-Allow-Origin: *` because `mask-image` fetches in CORS mode. **SF Symbols images are never bundled (licence)**: the UI gets every icon from this scheme. In the UI use `SymbolIcon` (`src/ui/shared/ui/symbol-icon.tsx`), which tints with `mask-image` and `currentColor`. `tauri.conf.json` has `csp: null`; if a CSP is added, allow `patrol-symbol:` in `img-src` |
| `tooltip` | (AppKit tooltip delay) | The webview's `title` tooltips are AppKit tooltips, whose delay (1.5 s by default) the web side cannot change. `main` calls `shorten_initial_delay` first, which registers `NSInitialToolTipDelay` = 400 ms with `registerDefaults`: the registration domain is in memory only, so nothing is written to any UserDefaults domain |
| `copy` | the shell's words | The words the shell shows outside the webview, in English and Japanese: `initial_names` (passed to `Core::new`), `notification_title` (`NotificationPresenter::present` takes the locale that `polling_loop` reads with `finish_tick`) and `MenuText` |
| `system_locale` | the core's `system_locale` | `current()` reads `NSLocale.preferredLanguages` once at launch and turns it into a `Locale` with `Locale::from_preferred_languages` (the rule is the core's). English off macOS. The result goes to stderr |
| `swift_preferences` | `PreferencesSource` (`CfPreferences`) | Reads the Swift app's UserDefaults domain through CFPreferences (`CFPreferencesCopyKeyList` / `CFPreferencesCopyValue`, current user and any host, so no fall-back to the global domain) and turns each CF value into a `PlistValue`. **Read-only: it never calls a setter or `CFPreferencesSynchronize`.** `import_swift_data(store)` runs the import, see below |

| `panel` | show/hide rules of the NSPanel | `PanelState::visible` (an `AtomicBool`) is the one place that knows whether the panel is shown. `panel::show` and `panel::hide` are the only functions that show or hide it (the shortcut, the tray click, the blur and the close request all go through `toggle` / `hide`), and they update it, so `is_visible` can be called from any thread; `NSPanel.isVisible` is main-thread only. `nspanel::convert` turns `hidesOnDeactivate` off, because AppKit would otherwise hide the panel itself when the app is deactivated, without going through `hide`. It also adds a local event monitor that sets the WebView's current cursor again on every mouse move over the panel: the panel does not activate the app, so another app stays frontmost and the cursor falls back to the arrow on each move (a short flicker remains). A new way to show or hide the panel must go through `panel.rs` |
| `login_item` | `Effect::SetLaunchAtLogin` | `SMAppService.mainApp` register / unregister through `objc2-service-management`, as Swift does. `is_enabled()` is `status == .enabled` (`requiresApproval` counts as off) |
| `shortcut` | `Effect::RegisterShortcut` | Carbon to plugin conversion only (`convert`: `code_for_carbon(..).parse::<Code>()` and the modifier bits) and `register`. The key table is the core's `shortcut_keys`. See "Settings effects" |
| `settings_dialog` | `Effect::ExportSettings`, `Effect::ImportSettingsRequested` | `NSSavePanel` (default name `patrol-settings.yaml`) and `NSOpenPanel`, both limited to `yaml` / `yml`. See "Settings effects" |

macOS-only code sits behind `cfg(target_os = "macos")` with a plain fallback elsewhere. objc2 crate versions match what Tauri 2.13 pulls in (objc2 0.6, objc2-app-kit 0.3, objc2-foundation 0.3).

Debug builds read more environment variables (see `debug.rs`): `PATROL_REFRESH_ON_LAUNCH=<seconds>` dispatches `RefreshNow` that many seconds after launch, `PATROL_NOTIFY_ON_LAUNCH=<url>` posts a test notification, `PATROL_PROBE_COMMAND=gh` prints the inherited PATH and runs `<command> --version` through `ProcessCommandRunner`, `PATROL_ACTION_FILE=<path>` dispatches the `Action` JSON of any file that appears there.

## Settings effects

- **Launch at login.** `ipc::sync_launch_at_login` reads the real status and sends `Action::SyncLaunchAtLogin` to the core. It runs in `setup` and in `ipc::apply` before `OpenSettings` / `ToggleSettings`, so the settings show what the OS says, not the saved value (a login item is per bundle, so the value imported from the Swift app is usually wrong). If `register` / `unregister` fails, `set_launch_at_login` logs the error and syncs the same way, which turns the toggle back. The core has no notice kind for this, as in Swift (which only prints).
- **Shortcut.** The core stores `{carbonKeyCode, carbonModifiers}` and shows `settings.shortcut.keys`. The key table is `patrol_core::shortcut_keys` (Carbon key code and `KeyboardEvent.code`; modifier bits cmd 256, shift 512, option 2048, control 4096). `shortcut::convert` maps a stored value to the plugin's `(Modifiers, Code)`: a key code that is not in the table, or a modifier bit that is not one of the four, is not registered and is logged (dropping a bit would register a different combination). `register` calls `unregister_all` first, then registers the new one. There is no hard-coded shortcut: Swift's `togglePopover` has no default, so a shortcut exists only after the core says `RegisterShortcut(Some(..))` (saved value at launch, or a recording). A registration the OS refuses (another app owns it) is only logged.
- **Recording.** The settings recorder is a button that sends `StartRecordingShortcut` on focus, `RecordShortcutKey { code, modifiers }` for each key while `recordingShortcut` is true, and `StopRecordingShortcut` on blur. The core decides the result (see `shortcut_keys::record`) and ends the recording (Esc or a new shortcut; Delete only clears the value), and the UI blurs the field. `Core::dispatch` sends `RegisterShortcut(None)` when a recording starts (otherwise the key pressed to record the current shortcut would toggle the panel) and `RegisterShortcut(saved)` when it ends, including when the settings screen is left. The clear button sends `SetShortcut { shortcut: null }`. An unmodified Tab is not sent, so it moves the focus out. Keys the app's menu claims (for example command-W) may never reach the webview; this was not checked in the real app.
- **Settings file dialogs.** Both run on the main thread, on a short-lived thread plus `run_on_main_thread`, so they never run inside the IPC command that asked. The result goes back through `ipc::apply`: `SettingsFileRead { text }` or `SettingsFileFailed { Read | Write, message }`. Closing the panel without choosing sends nothing.
- **Keeping the panel open.** A modal takes the key window, which would hide the panel through `panel::on_blur`. `panel::run_modal` raises `PanelState::modal_depth` and activates the app (`activateIgnoringOtherApps`, which the OS may refuse), and `on_blur` ignores the loss while it is above 0. When the depth returns to 0 and the panel is open, the panel gets the key back. This is Swift's `runModalKeepingPanel`. Use `run_modal` for any new modal.
- **Driving them in a debug build.** `PATROL_ACTION_FILE=<path>` makes `debug.rs` poll the path; when the file appears, its JSON (one `Action`, for example `{"type":"exportSettings"}`) is dispatched and the file is deleted. The `state emitted` log line shows the screen, the launch at login value, the shortcut and the dialog. Keys sent by `CGEvent` reach a hotkey only if the modifier keys are sent as their own events too. Keys do not reach a panel while the app is inactive, so click inside the dialog first. Set `HOME` to a scratch directory to keep a test run away from the dev data directory.

## Wiring and the polling loop

`main.rs` builds everything in `setup`, where the app handle exists, and manages it: `CoreState(Mutex<Core>)` (store `FileStore::for_app`, clock `chrono::Utc::now`, ids `RandomIdGenerator` in `random_ids.rs`, uuid v4 lives in the shell only; the OS language from `system_locale::current`, the first-launch names `copy::initial_names`), `Refresher`, `NotificationPresenter` and the tray. `tray::build` reads the core, so `CoreState` is managed before it. Then `polling_loop::run` is spawned with `tauri::async_runtime::spawn`, and it owns the `PollingService` (`polling_service(ReqwestTransport, ProcessCommandRunner::new(login_path), clock)`). An empty store makes the core seed Swift's default channels and queries, named in the core's locale at that moment.

One loop iteration (`src-tauri/src/polling_loop.rs`):

1. If `Refresher` has a pending request, call `invalidate_schedule()`.
2. `tick_once`: lock, `begin_tick`, unlock; `PollingService::tick` with no core lock held; lock, `finish_tick`, unlock. It returns the notifications, the locale to write their titles in (read under the same lock as `finish_tick`) and the log line (`polled: queries=[a/b/c] events=N` or `tick failed: <error>`, the same text as Swift), which the loop prints to stderr.
3. `ipc::publish`: take a `Snapshot` (`view()`, `menu_bar()` and a revision), then set the tray label, fit the panel width and emit `state`. They always change together, so every state change goes through it.
4. `NotificationPresenter::present` for each notification.
5. Sleep for `next_tick_delay()` seconds with `tokio::select!` against `Refresher`'s `Notify`.

`ipc::apply(app, action)` is the one path for a user operation (IPC `dispatch`, tray clicks, debug hooks): `Core::dispatch`, then `run_effects` (`Effect::RefreshNow` calls `Refresher::request()`; the other effects are in "Settings effects"), then `publish`. `Refresher::request` sets a flag and calls `Notify::notify_one`; the loop takes the flag after it wakes and calls `invalidate_schedule()` itself, so the `PollingService` needs no lock. A request that arrives during a tick is kept (the flag and the `Notify` permit) and the next iteration starts at once, with all hosts due.

### Revisions

`publish` runs on IPC threads, the tray (main thread) and the polling loop at the same time, so two of them can interleave: one takes a state, another takes a newer one and delivers it, then the first delivers the old one and the screen goes back. A publish lock would not do: the tray, window and emit calls can wait on the main thread, and `publish` also runs on the main thread. So every state carries a revision and every consumer drops an older one (`revision.rs`):

- `Revisions::snapshot(&Mutex<Core>)` takes the revision while it holds the `Core` lock, so the order of revisions is the order of state changes. `view_state` takes its snapshot the same way, so the initial load and the `state` events share one sequence. Nothing is held after it returns.
- `LatestRevision::admit(revision)` is true only for a revision newer than any seen before. Each consumer owns one and calls it on the thread that applies the effect, so the order is decided where the effect happens: the UI bridge (in the webview), `tray::set_label` (inside `with_inner_tray_icon`, on the main thread, together with the click geometry) and `panel::fit_to_width` (hands the work to the main thread with `run_on_main_thread`, without waiting for it).
- A new consumer of `ViewState` must take a `Snapshot` from `Revisions` and admit it the same way. Do not call `Core::view()` for something that is shown on the screen.

## Importing the Swift app's data

On the first launch the Tauri app copies the Swift app's UserDefaults (domain `com.tokibi.Patrol`) into its own `KeyValueStore`, so users keep their channels, queries, hosts, activity history and panel preferences. The decisions are in the core (`swift_import.rs`: the allowlist, the conversion and the run conditions); the shell (`swift_preferences.rs`) only reads CFPreferences and turns CF values into `PlistValue`.

**When it runs.** `main.rs` calls `swift_preferences::import_swift_data` before `Core::new`. `import_on_first_launch` does nothing when the marker key `importedFromSwift.v1` is `true`, and, with no marker, does nothing when any allowlisted key already exists in the store (so Tauri data is never overwritten and the marker is not written). Otherwise it writes the marker as `"importing"`, then each converted key, then the marker as `true`. A second run is a no-op. A crash between the keys leaves the marker at `"importing"`, and the next launch imports again from the start and overwrites the keys (safe because the import runs before `Core::new`, so no Tauri data can have been made from the partial state). The marker is checked first: `true` means done, `"importing"` means redo, and with no marker the existing-data rule above applies. The summary goes to stderr as counts only (`imported`, `absent`: not in the Swift domain, `invalid`: wrong type or broken JSON, `ignored`: in the domain but not on the allowlist), never values.

**Read-only, in every build.** Dev builds (`com.tokibi.Patrol.dev`, their own data dir) read the real `com.tokibi.Patrol` domain too, so the dev app can be tried on real data. Nothing writes to that domain. In debug builds only, `PATROL_SWIFT_DOMAIN=<domain>` replaces the source domain for manual tests (a domain you filled with `defaults write`). Tests read a plist file through its absolute path as the domain and never touch the real one.

**Conversion.** `convert(key, PlistValue)` returns the JSON text the core's stores read, or `None` (not on the allowlist, wrong plist type, broken JSON, an array with a non-string element, a non-finite real):

| Kind | Plist type | Stored value |
| --- | --- | --- |
| JSON data | `Data` (Swift `JSONEncoder` output) | the UTF-8 text as is, after a JSON validity check |
| JSON text | `String` | the text as is, after a JSON validity check |
| Text | `String` | a JSON string |
| String array | `Array` of `String` | a JSON array of strings |
| Number | integer or real | a JSON number (`200.0` stays `200.0`, `390` stays `390`) |
| Flag | `Bool` | `true` / `false` |

Allowlist (18 keys):

| Key | Kind | Read by |
| --- | --- | --- |
| `channels.v1`, `sections.v1`, `hosts.v1`, `timeline.v1`, `snapshot.v1` | JSON data | the core's stores |
| `channels.v1.mutedSeeded` | Flag | `ChannelConfigStore` (the seed flag) |
| `selectedChannelID` | Text | `AppState` |
| `collapsedSections` | String array | `AppState` (query ids) |
| `sidebarWidth`, `workColumnWidth`, `rightPaneWidth` | Number | panel layout (`AppController.DefaultsKey`) |
| `rightPaneVisible` | Flag | panel layout |
| `collapsedSidebarChannels` | String array | sidebar groups |
| `popoverWidth`, `notificationColumnWidth` | Number | the Swift app's first-run fallbacks for the widths |
| `notificationsPaneVisible`, `timelinePaneVisible` | Flag | the Swift app's first-run fallback for `rightPaneVisible` |
| `KeyboardShortcuts_togglePopover` | JSON text | the global shortcut (the KeyboardShortcuts library stores a JSON string such as `{"carbonKeyCode":..,"carbonModifiers":..}`; interpreting it is the shell's job) |

Not imported: legacy keys the Swift app only deletes (`pollInterval`, `graphQLURL`, `restBaseURL`, `notifyNewNotification`; the core does not port those migrations), keys nothing reads any more (`collapsedNotificationHosts`, `notificationGroupHeights`, `timelineColumnWidth`, `rightPaneTab`), and OS or library keys (`AppleShowScrollBars`, `NSWindow Frame ...`, `NSStatusItem ...`, `com_apple_SwiftUI_...`) and `displayMode`, which no code reads.

To add a key, add it to `IMPORT_KEYS` with the kind that matches the Swift type and the code that reads it, and add a row above.

## Core and UI rule

- Put decisions in the core: what to show, ordering, counts, what to persist. The UI renders `ViewState` and sends `Action`; it holds no business logic.
- Keep copy, colors and layout in the UI. The core sends kinds and values (an error kind, a host name, a count), never a sentence for the UI; the UI's copy lives in the `shared/i18n` catalogs in both languages.
- The core takes external values (time, environment, processes) as arguments or traits so tests can replace them.
- Model state so that invalid combinations cannot be represented. Do not stack independent booleans.
- In the UI, import only downward: `app` → `pages` → `widgets` → `shared`. Pages do not import other pages, and widgets do not import other widgets; the layer above composes them. `pnpm fallow` enforces this.
- `@tauri-apps/*` may be imported only under `src/ui/shared/core/`. `pnpm check` (oxlint `no-restricted-imports`) rejects it elsewhere.
- Specify font size, corner radius and shadow by role, never by value: the `--text-*`, `--radius-*` and `--shadow-*` tokens in `src/ui/shared/ui/theme.css` (for example `text-body`, `rounded-control`, `shadow-card`), plus `rounded-full` / `rounded-none`. The list is not repeated here, so it cannot go stale; `pnpm check` rejects raw values (`lint/design-token-plugin.ts`).
- A new UI component comes with its story (see "Storybook"), and a state the story needs comes from the core (`e2e/story-states.ts`), not from a hand-written `ViewState`.
- Use `pnpm tauri` only through the scripts below. Never write to the UserDefaults domain `com.tokibi.Patrol`: it belongs to the Swift app that may still be installed. Only the import reads it, read-only.

## Adding state or an action

1. Change the Rust types: add the field to the `ViewState` tree in `crates/core/src/view_state/` (the file of its area; `Core::view` builds the root), or a variant to `Action` in `crates/core/src/action.rs`, and handle it in `Core::dispatch` (`crates/core/src/core.rs`, handlers in `core/*_ops.rs`) with a unit test in `core/panel_tests/`. If the shell must act, add an `Effect`.
2. Run `pnpm bindings`. It regenerates `src/ui/shared/core/generated/` through ts-rs. Commit the result.
3. Use the new field in the UI, and the new action through `dispatch`.

`pnpm check` fails when the committed bindings are stale: `scripts/check-bindings.sh` generates into a temp directory and compares, so it does not depend on git state. `Action` is an internally tagged serde enum (`{ "type": "selectChannel", "channelId": "..." }`, `{ "type": "refreshNow" }`), and fields are camelCase.

## Verification

All verification steps are defined in `package.json` scripts. Git hooks and CI only invoke these scripts and do not define their own checks.

| When | Trigger | Script |
| --- | --- | --- |
| commit | `.githooks/pre-commit` | `pnpm verify` |
| CI | `.github/workflows/ci.yml` (manual only, because of the Actions billing limit) | `pnpm verify` |
| release | `.github/workflows/release.yml` (a `v*` tag) | `pnpm verify`, then `make package` |
| before push | run by agent | `pnpm e2e` |

`pnpm e2e` runs the Playwright (WebKit) tests of the panel against the real core's `ViewState` and the smoke test of every Storybook story, see "E2E tests" and "Storybook". It is not part of `verify`: it needs the WebKit browser and macOS for the SF Symbols (`playwright.config.ts`, `e2e/`).

Do not bypass the pre-commit hook with `--no-verify`.

| Script | What it runs | Config |
| --- | --- | --- |
| `pnpm check` (auto-fix with `pnpm fix`) | `ultracite check`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and the bindings staleness check | `oxlint.config.ts`, `oxfmt.config.ts`, `ignore-patterns.ts`, `crates/core/clippy.toml` |
| `pnpm fallow` | Layer boundaries, dead code, duplication | `.fallowrc.json` |
| `pnpm test` | `vitest run` and `cargo test --workspace` | `vite.config.ts` |
| `pnpm build` | `tsc --noEmit && vite build` (output to `dist-web/`) | `tsconfig.json`, `vite.config.ts` |
| `pnpm verify` | `check`, `fallow`, `test`, `build` in that order | |
| `pnpm e2e` | `playwright test` (the panel tests and the Storybook smoke test) | `playwright.config.ts` |
| `pnpm storybook` | `storybook dev` on port 6006, no browser opened | `.storybook/` |
| `pnpm storybook:build` | `storybook build` (output to `storybook-static/`) | `.storybook/` |
| `pnpm screenshots` | Retakes the README screenshots (`docs/images/panel-*.webp`, needs `cwebp`), see "E2E tests" | `playwright.config.ts` |
| `pnpm bindings` | Regenerates the TS types from the Rust types | `.cargo/config.toml` (`TS_RS_EXPORT_DIR`) |
| `pnpm mutate` | `cargo mutants --package patrol-core`: mutation testing of the core, about 1,060 mutants. It takes about 4 hours with one job and about 35 minutes with `pnpm mutate -j4`. Kill every surviving mutant with a test. Exclude one only when it is truly equivalent, with a comment giving the reason. Not part of `verify`. Pass `--in-diff <file>` to limit it to a diff | `.cargo/mutants.toml` |

Vite's output goes to `dist-web/`. `dist/` holds the release zips of `make package`.

## Setup

- Node.js 24 or later, and pnpm (the version in `packageManager`).
- Rust: `rust-toolchain.toml` pins 1.100.1, which rustup installs on first use (`rustup toolchain install`). Tauri 2.13 needs rustc 1.92 or later, and macOS 27.2 refuses proc-macro dylibs built by 1.92, so do not lower the pin.
- `pnpm install` runs the `prepare` script, which sets `core.hooksPath` to `.githooks`.
- `make dev` (`pnpm tauri dev`) runs the app with the Vite dev server. `make build` builds the debug bundle `target/debug/bundle/macos/Patrol Dev.app`, and `make run` / `make restart` open it. `make help` lists every target.
- Debug builds only: `PATROL_OPEN_ON_LAUNCH=1` opens the panel about 1.5 s after launch, and `PATROL_DISPATCH_ON_LAUNCH=<channelId>` (a channel UUID) dispatches `SelectChannel` once about 3 s after launch. They are for screenshots and round-trip checks without clicking. Run the binary directly (`target/debug/patrol`, or the one inside the bundle) to see stderr.

## Dev and release builds

`src-tauri/tauri.conf.json` is the dev build: identifier `com.tokibi.Patrol.dev`, product name `Patrol Dev`. A dev build never shares data or notification settings with the installed Patrol (`com.tokibi.Patrol`).

`src-tauri/tauri.release.conf.json` overrides them for a release: identifier `com.tokibi.Patrol`, product name `Patrol`. Pass it with `--config`:

```sh
pnpm tauri build --bundles app --config src-tauri/tauri.release.conf.json
```

`make release` runs that command and `make install` copies the result to `/Applications` (it quits the running Patrol first, and the Swift Patrol if it is installed there). `make package VERSION=1.0.0 BUILD_NUMBER=1` (`scripts/package-release.sh`) builds a universal app (`--target universal-apple-darwin`, which needs the `aarch64` and `x86_64` Rust targets; the script adds them), sets the version and `CFBundleVersion` from the arguments, checks the identifier, `LSUIElement`, both architectures and the ad-hoc signature, and writes `dist/Patrol-<version>-macOS.zip` and its `.sha256`.

The release is ad-hoc signed (`signingIdentity` is `-` in `tauri.conf.json`, which the release config inherits). There is no Developer ID, no notarization and no signing secret. `src-tauri/Info.plist` adds `LSUIElement`, so the app never shows in the Dock, not even at launch.

`.github/workflows/release.yml` runs on a `v*` tag: `pnpm verify`, `make package` with the version of the tag and the run number as the build number, then `gh release create` with the zip and the checksum.

## Change rules

- Add new checks to `package.json` scripts; do not edit `.githooks/` or `ci.yml` directly.
- Whenever relaxing a lint rule or adding an ignore, document the reason in the config file.
- Write code comments in Japanese, in the plain style of the existing code.
