# <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.png" /><img src="docs/images/logo-light.png" alt="" height="39" align="absmiddle" /></picture> Patrol

English | [日本語](README.ja.md)

Patrol is a macOS app that watches GitHub pull requests and issues matching your search queries and records what changes.
The menu bar shows how many items match, and only the kinds of changes you choose trigger notifications.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/panel-dark.webp" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/panel-light.webp" />
  <img alt="The Patrol app below the menu bar: channels and queries in the sidebar, the matching pull requests in the middle, and the activity history on the right" src="docs/images/panel-light.webp" />
</picture>

## Features

- **Custom Queries**: Define what to watch using GitHub search syntax, via either a structured form or raw query input.
- **Per-Channel Display & Notifications**: Group multiple queries into channels to control menu bar visibility and macOS notification rules per channel.
- **YAML Settings**: Edit channel and query configurations as YAML in Settings, or paste YAML you copied. Export and import them as a file for backups or migrating to another Mac.
- **Diff Events & Activity History**: Automatically detect new matches, CI failures/recoveries, approvals/change requests, and new comments. Record every change in an Activity history with unread and archived views, and notify on the kinds you choose.
- **GitHub Enterprise Server Support**: Monitor any number of GHES hosts alongside `github.com` in parallel, each with its own polling interval.
- **Read-Only**: Never writes to GitHub. Authentication tokens are obtained from GitHub CLI and kept in memory only.

## How It Works

Patrol separates **queries**, which decide what to watch, from **channels**, which decide how results are shown and when you are notified.

### Queries and Channels

Every query belongs to exactly one channel. Grouping multiple queries into a single channel lets them share an icon, menu bar count, and notification rules. Queries you only want to browse inside the app can be placed in a channel with both menu bar display and notifications turned off (such as a muted channel).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/queries-and-channels-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/queries-and-channels-light.svg" />
  <img alt="Relationship between queries and channels" src="docs/images/queries-and-channels-light.svg" />
</picture>

### Menu Bar vs. Notifications

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/state-and-diff-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/state-and-diff-light.svg" />
  <img alt="Difference between menu bar display and notifications" src="docs/images/state-and-diff-light.svg" />
</picture>

- **The menu bar shows the current count**
  - Each channel with menu bar display enabled appears as an icon paired with the number of currently matching pull requests and issues (not an unread notification count).
  - If the same item matches multiple queries in the same channel, it is counted once.
  - Clicking a channel's icon opens the app with that channel selected.
- **Notifications come from diffs recorded in Activity**
  - Changes since the previous poll (new matches, CI failures/recoveries, approvals/change requests, and new comments) are always recorded in the Activity history regardless of notification settings.
  - Only change types enabled on the query's channel trigger macOS notifications.
  - Duplicate changes for the same item within a channel are collapsed into a single notification.

## Requirements

- macOS 14 Sonoma or later (Apple Silicon and Intel)
- [GitHub CLI](https://cli.github.com/) installed and authenticated for each host you want to monitor

To install and authenticate GitHub CLI via Homebrew:

```sh
brew install gh
gh auth login
```

If you also use GitHub Enterprise Server, make sure that host is authenticated as well:

```sh
gh auth login --hostname github.example.com
```

Patrol keeps tokens obtained from GitHub CLI strictly in memory and never sends a token to any host other than the one it came from.

## Installation

Patrol is not distributed on the App Store. You can install it with Homebrew, install a prebuilt release from GitHub Releases, or build it from source.

### Using Homebrew

```sh
brew install --cask tokibi/tap/patrol
```

Patrol is not notarized by Apple, so the cask removes the quarantine attribute when it installs the app. You can open it right after installing.

### Using a Prebuilt Release

1. Download `Patrol-VERSION-macOS.zip` and its matching `.sha256` file from the [latest GitHub Release](../../releases/latest).
2. Verify the checksum in Terminal:

   ```sh
   cd ~/Downloads
   shasum -a 256 -c Patrol-VERSION-macOS.zip.sha256
   ```

3. Extract the zip archive and move `Patrol.app` to your `Applications` folder.
4. Patrol is not notarized by Apple, so macOS blocks it from opening. Remove the quarantine attribute in Terminal:

   ```sh
   xattr -d com.apple.quarantine /Applications/Patrol.app
   ```

5. Open `Patrol.app`. It runs in the menu bar, not in the Dock.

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
