//! A modal dialog inside the panel (`editingQueryID` / `editingChannelID` of the Swift `PanelView`, and
//! the alert of `SettingsView`). Only one dialog is open at a time, and the state of each kind is held as a discriminated union.
//!
//! The query editor holds a working copy of the query at the time it was opened and the form state, and writes to the store on every edit
//! (this corresponds to `InlineQueryEditor` and the `@State` of `QueryEditorView` in the Swift version).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{ChannelId, HostId};
use crate::queries::QueryConfig;
use crate::query_form::{Involvement, Kind, QueryForm};
use crate::settings_file::{ImportedSettings, SettingsFileError};

#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    QueryEditor(QueryEditorSession),
    ChannelEditor(ChannelEditorSession),
    /// Confirmation of importing a settings file (`NSAlert` in the Swift version). Nothing is stored until it is confirmed
    ImportConfirm(ImportedSettings),
    /// Notice of a failure to export or import a settings file (`NSAlert` in the Swift version)
    Notice(Notice),
}

/// Notice of a failure to export or import a settings file. The UI owns the text
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The current settings could not be turned into YAML
    ExportFailed { error: SettingsFileError },
    /// The exported YAML could not be saved to a file. The text is what the OS returned
    FileWriteFailed { message: String },
    /// The chosen file could not be read. The text is what the OS returned
    FileReadFailed { message: String },
    /// The file content was invalid as a settings file
    ImportInvalid { error: SettingsFileError },
}

// MARK: - Channel editor

/// SF Symbols that can be chosen as a channel icon (shapes with little fill, which are easy to tell apart in the menu bar)
pub const SYMBOL_PALETTE: [&str; 32] = [
    "tray.full",
    "eye",
    "paperplane",
    "smallcircle.filled.circle",
    "checkmark.circle",
    "exclamationmark.circle",
    "flag",
    "star",
    "tag",
    "bookmark",
    "bolt",
    "flame",
    "person.2",
    "bubble.left",
    "shippingbox",
    "hammer",
    "ladybug",
    "curlybraces",
    "terminal",
    "wrench.adjustable",
    "arrow.triangle.branch",
    "clock",
    "calendar",
    "folder",
    "doc.text",
    "envelope",
    "lock",
    "key",
    "server.rack",
    "cpu",
    "leaf",
    "sparkles",
];

/// The channel settings dialog. The name and toggle values are held by the store (`AppState::channels`), and only the deletion step is kept here
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelEditorSession {
    pub channel_id: ChannelId,
    pub delete: DeleteStage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteStage {
    Idle,
    /// Choosing the destination of the channel's queries (the first step of deletion)
    ChoosingDestination {
        destination: Option<ChannelId>,
    },
}

// MARK: - Query editor

/// The edit mode of the condition. Either the form or direct entry of the search expression (advanced)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum EditorMode {
    Form,
    Raw,
}

/// An edit to the query editor. The value is applied to the store at once
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(
    export,
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum QueryEdit {
    Name {
        name: String,
    },
    /// The host to fetch from. `null` is github.com (the Swift version represents this with an unset `hostID`)
    Host {
        #[ts(type = "string | null")]
        host_id: Option<HostId>,
    },
    Channel {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
    /// The kind in form mode
    Kind {
        kind: Kind,
    },
    /// The target in form mode. `null` means unspecified
    Involvement {
        involvement: Option<Involvement>,
    },
    /// The labels in form mode (the comma-separated input text as it is)
    IncludeLabels {
        text: String,
    },
    ExcludeLabels {
        text: String,
    },
    /// The repository in form mode
    Repo {
        repo: String,
    },
    /// The search expression in advanced mode
    SearchQuery {
        text: String,
    },
    /// Switches the edit mode of the condition. Switching from advanced to form works only when the search expression can be parsed
    Mode {
        mode: EditorMode,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueryEditorSession {
    /// The working copy of the query being edited (the same content as the store)
    pub query: QueryConfig,
    pub mode: EditorMode,
    pub form: QueryForm,
    pub include_labels_text: String,
    pub exclude_labels_text: String,
    /// The search expression could not be parsed when switching to the form
    pub shows_form_unavailable_hint: bool,
}

impl QueryEditorSession {
    /// Opens the dialog. Starts in form mode if the search expression can be parsed, and in advanced mode if not
    pub fn open(query: QueryConfig) -> Self {
        let mut session = Self {
            query,
            mode: EditorMode::Form,
            form: QueryForm::default(),
            include_labels_text: String::new(),
            exclude_labels_text: String::new(),
            shows_form_unavailable_hint: false,
        };
        session.load_form_from_query();
        session
    }

    /// Applies the edit. A change in form mode rebuilds the search expression and applies it to the working copy
    pub fn apply(&mut self, edit: QueryEdit) {
        match edit {
            QueryEdit::Name { name } => self.query.name = name,
            QueryEdit::Host { host_id } => self.query.host_id = host_id,
            QueryEdit::Channel { channel_id } => self.query.channel_id = channel_id,
            QueryEdit::Kind { kind } => self.edit_form(|session| session.form.kind = kind),
            QueryEdit::Involvement { involvement } => {
                self.edit_form(|session| session.form.involvement = involvement);
            }
            QueryEdit::IncludeLabels { text } => self.edit_form(|session| {
                session.form.include_labels = parse_labels(&text);
                session.include_labels_text = text;
            }),
            QueryEdit::ExcludeLabels { text } => self.edit_form(|session| {
                session.form.exclude_labels = parse_labels(&text);
                session.exclude_labels_text = text;
            }),
            QueryEdit::Repo { repo } => self.edit_form(|session| session.form.repo = repo),
            QueryEdit::SearchQuery { text } => {
                // The search expression is one line. Line breaks would break the form parsing (whitespace-separated) and the YAML export, so they become spaces
                let text = text.replace(['\r', '\n'], " ");
                if self.mode == EditorMode::Raw && self.query.search_query != text {
                    self.query.search_query = text;
                    self.shows_form_unavailable_hint = false;
                }
            }
            QueryEdit::Mode { mode } => self.switch_mode(mode),
        }
    }

    /// Edits a form item. Does nothing in a mode that does not show the form
    fn edit_form(&mut self, edit: impl FnOnce(&mut Self)) {
        if self.mode != EditorMode::Form {
            return;
        }
        let previous = self.form.clone();
        edit(self);
        self.rebuild_if_form_changed(&previous);
    }

    /// When the form changes, rebuilds the search expression (`onChange(of: form)` in the Swift version)
    fn rebuild_if_form_changed(&mut self, previous: &QueryForm) {
        if self.mode == EditorMode::Form && self.form != *previous {
            self.query.search_query = self.form.build_query();
        }
    }

    fn switch_mode(&mut self, mode: EditorMode) {
        if mode == self.mode {
            return;
        }
        match mode {
            EditorMode::Raw => self.mode = EditorMode::Raw,
            EditorMode::Form => {
                // Advanced to form: a search expression that cannot be parsed cannot be represented in the form, so it stays in advanced mode
                if QueryForm::parsing(&self.query.search_query).is_some() {
                    self.load_form_from_query();
                    self.shows_form_unavailable_hint = false;
                } else {
                    self.shows_form_unavailable_hint = true;
                }
            }
        }
    }

    /// Loads the search expression into the form (`loadFormFromQuery` in the Swift version).
    /// If the loaded form differs from the previous form, `onChange(of: form)` rebuilds the search expression,
    /// so a search expression whose parse result differs from the default form is rewritten to its canonical form when opened.
    /// The label input text is applied to the form again by `onChange` only when it changes
    fn load_form_from_query(&mut self) {
        let Some(parsed) = QueryForm::parsing(&self.query.search_query) else {
            self.mode = EditorMode::Raw;
            return;
        };
        let previous = self.form.clone();
        let previous_include = self.include_labels_text.clone();
        let previous_exclude = self.exclude_labels_text.clone();
        self.include_labels_text = parsed.include_labels.join(", ");
        self.exclude_labels_text = parsed.exclude_labels.join(", ");
        self.form = parsed;
        self.mode = EditorMode::Form;
        self.rebuild_if_form_changed(&previous);

        let before_sync = self.form.clone();
        if self.include_labels_text != previous_include {
            self.form.include_labels = parse_labels(&self.include_labels_text);
        }
        if self.exclude_labels_text != previous_exclude {
            self.form.exclude_labels = parse_labels(&self.exclude_labels_text);
        }
        self.rebuild_if_form_changed(&before_sync);
    }
}

/// Splits comma-separated labels. Drops empty elements and trims surrounding whitespace (spaces and tabs)
pub fn parse_labels(text: &str) -> Vec<String> {
    text.split(',')
        .map(|label| label.trim_matches(is_inline_whitespace).to_owned())
        .filter(|label| !label.is_empty())
        .collect()
}

/// Foundation's `CharacterSet.whitespaces` (space characters and tab; no line breaks)
fn is_inline_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

#[cfg(test)]
mod tests;
