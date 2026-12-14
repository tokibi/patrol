//! Work the shell runs as a result of an operation.
//!
//! The core only decides. Work that touches the OS (starting polling, login items, registering shortcuts,
//! file dialogs) is the shell's job. `Core::dispatch` and others return these in the order to run them.

use crate::locale::Locale;
use crate::shell_settings::{Shortcut, WindowStyle};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Calls `PollingService::invalidate_schedule`, then interrupts the sleeping wait and runs the next tick at once.
    /// The per-host schedule is invalidated so that hosts whose time has not come are fetched again too
    RefreshNow,
    /// Registers or removes auto-launch at login. When it fails, the shell reports the actual state
    /// with `Action::SyncLaunchAtLogin` and the display is reverted
    SetLaunchAtLogin(bool),
    /// Registers the global shortcut. `None` removes it
    RegisterShortcut(Option<Shortcut>),
    /// Shows the app as the given surface
    ApplyWindowStyle(WindowStyle),
    /// Writes the content of the settings file to the location chosen in the save dialog.
    /// If the write fails, reports it with `Action::SettingsFileFailed`
    ExportSettings { text: String },
    /// Has the user choose the settings file to import in an open dialog, and passes the content with `Action::SettingsFileRead`.
    /// If it cannot be read, reports it with `Action::SettingsFileFailed`. If the dialog is closed without a choice, passes nothing
    ImportSettingsRequested,
    /// The language changed. The shell switches the display of native menus to the new language
    ApplyLocale(Locale),
    /// Hides the floating panel (Esc, the same as the global shortcut does)
    HidePanel,
    /// Quits the app
    Quit,
}
