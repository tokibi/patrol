# Patrol

English | [日本語](README.ja.md)

Patrol is a macOS app that monitors GitHub Pull Requests and Issues with your search queries, detects changes in CI, reviews, and comments, and records them in an activity history.
The number of matching items appears in the menu bar, while only the changes you choose trigger macOS notifications.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/panel-dark.webp" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/panel-light.webp" />
  <img alt="The Patrol app below the menu bar: channels and queries in the sidebar, the matching pull requests in the middle, and the activity history on the right" src="docs/images/panel-light.webp" />
</picture>

## Features

- **Custom Queries**: Define what to watch using GitHub search syntax, via either a structured form or raw query input.
- **Channel-Based Output Control**: Group multiple queries into channels to control menu bar visibility and macOS notification rules per channel.
- **YAML Settings Export / Import**: Export and import channel and query configurations as YAML for backups or migrating to another Mac.
- **Diff Events & Activity History**: Automatically detects new matches, CI failures/recoveries, review approvals/change requests, and new comments, recording them in an unread/archived history alongside notifications.
- **GitHub Enterprise Server Support**: Monitor any number of GHES hosts alongside `github.com` in parallel, each with its own polling interval.
- **Read-Only**: Never performs write operations. Authentication tokens are obtained from GitHub CLI and kept in memory only.
- **English and Japanese**: The app and its notifications follow your macOS language, or the language you choose in Settings.

## How It Works (Queries & Channels)

Patrol separates **Queries** (what to monitor) from **Channels** (how results are displayed and notified).

### Queries and Channels

Every query belongs to exactly one channel. Grouping multiple queries into a single channel lets them share an icon, menu bar count, and notification rules. Queries you only want to browse inside the app can be placed in a channel with both menu bar display and notifications turned off (such as a muted channel).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/queries-and-channels-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/queries-and-channels-light.svg" />
  <img alt="Relationship between queries and channels" src="docs/images/queries-and-channels-light.svg" />
</picture>

### Menu Bar vs. Notifications

Each poll produces two distinct streams: **currently matching Pull Requests and Issues (current state)** and **changes since the previous poll (diffs)**.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/state-and-diff-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/state-and-diff-light.svg" />
  <img alt="Difference between menu bar display and notifications" src="docs/images/state-and-diff-light.svg" />
</picture>

- **The menu bar shows the current count**: Each channel with menu bar display enabled appears as an icon paired with the number of currently matching Pull Requests and Issues (not an unread notification count). If the same item matches multiple queries in the same channel, it is counted once. Clicking a channel's icon opens the app with that channel selected.
- **Notifications come from diffs recorded in Activity**: Changes since the last poll (new matches, CI failures/recoveries, approvals/change requests, and new comments) are always recorded in the Activity history regardless of notification settings. Among those recorded changes, only event types enabled on the owning channel trigger macOS notifications. Duplicate changes for the same item within a channel are collapsed into a single notification.

## Requirements

- macOS 14 Sonoma or later (Apple Silicon and Intel)
- [GitHub CLI](https://cli.github.com/) installed and authenticated for each host you want to monitor

To install and authenticate GitHub CLI via Homebrew:

```sh
brew install gh
gh auth login
```

If you also use GitHub Enterprise Server, authenticate that host as well:

```sh
gh auth login --hostname github.example.com
```

Patrol keeps tokens obtained from GitHub CLI strictly in memory and never sends a token to any host other than the one it came from.

## Installation

Patrol is not distributed on the App Store. You can install a prebuilt release from GitHub Releases or build it from source.

### Using a Prebuilt Release

1. Download `Patrol-VERSION-macOS.zip` and its matching `.sha256` file from the [latest GitHub Release](../../releases/latest).
2. Verify the checksum in Terminal:

   ```sh
   cd ~/Downloads
   shasum -a 256 -c Patrol-VERSION-macOS.zip.sha256
   ```

3. Extract the zip archive and move `Patrol.app` to your `Applications` folder.
4. Open `Patrol.app`. It does not appear in the Dock; its icon appears in the menu bar.

### Building from Source

Required build tools:

- Node.js 24+ and [pnpm](https://pnpm.io/) (matching `packageManager` in `package.json`)
- [rustup](https://rustup.rs/) (the required toolchain is installed automatically on the first build)
- Xcode Command Line Tools (`xcode-select --install`)

Build and install to `/Applications/Patrol.app` (replaces any running instance and launches Patrol in the menu bar):

```sh
git clone https://github.com/tokibi/patrol.git
cd patrol
pnpm install
make install
```

To install to a different folder:

```sh
make install INSTALL_DIR="$HOME/Applications"
```

To update later:

```sh
git pull
pnpm install
make install
```
