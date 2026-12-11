//! Dialog operations (`InlineQueryEditor` / `InlineChannelEditor` of the Swift `PanelView`).
//! Edits apply to the target of the open dialog, and values are applied to the store at once

use crate::action::ChannelEdit;
use crate::channels::ChannelConfig;
use crate::dialog::{
    ChannelEditorSession, DeleteStage, Dialog, QueryEdit, QueryEditorSession, SYMBOL_PALETTE,
};
use crate::ids::{ChannelId, QueryId};
use crate::queries::reassigning_channel;
use crate::Effect;

use super::Core;

impl Core {
    /// Opens the query editor. Does not open for a query that does not exist.
    /// If opening rewrites the search expression to its canonical form (`QueryEditorSession::open`), also applies that to the store
    pub(super) fn open_query_editor(&mut self, query_id: QueryId) {
        let Some(query) = self
            .query_store
            .load(&self.initial_names())
            .into_iter()
            .find(|query| query.id == query_id)
        else {
            return;
        };
        let session = QueryEditorSession::open(query.clone());
        if session.query != query {
            self.save_edited_query(&session);
        }
        self.panel.dialog = Some(Dialog::QueryEditor(session));
    }

    /// Opens the channel editor. Does not open for a channel that does not exist
    pub(super) fn open_channel_editor(&mut self, channel_id: ChannelId) {
        if !self
            .channel_store
            .load(&self.initial_names())
            .iter()
            .any(|channel| channel.id == channel_id)
        {
            return;
        }
        self.panel.dialog = Some(Dialog::ChannelEditor(ChannelEditorSession {
            channel_id,
            delete: DeleteStage::Idle,
        }));
    }

    /// Closes the dialog. The query editor makes the app fetch again, so that changes to the search expression and the items of a new query
    /// are fetched without waiting for the next tick.
    /// The channel editor reflects in the sidebar the queries that were moved by a deletion
    pub(super) fn close_dialog(&mut self) -> Vec<Effect> {
        let Some(dialog) = self.panel.dialog.take() else {
            return Vec::new();
        };
        match dialog {
            Dialog::QueryEditor(_) => {
                self.state.configs = self.query_store.load(&self.initial_names());
                vec![Effect::RefreshNow]
            }
            Dialog::ChannelEditor(_) => {
                self.state.configs = self.query_store.load(&self.initial_names());
                Vec::new()
            }
            Dialog::ImportConfirm(_) | Dialog::Notice(_) => Vec::new(),
        }
    }

    pub(super) fn edit_query(&mut self, edit: QueryEdit) {
        let Some(Dialog::QueryEditor(session)) = &mut self.panel.dialog else {
            return;
        };
        let before = session.query.clone();
        session.apply(edit);
        if session.query != before {
            let session = session.clone();
            self.save_edited_query(&session);
        }
    }

    /// Writes the query being edited to the query with the same id in the store
    fn save_edited_query(&mut self, session: &QueryEditorSession) {
        let mut queries = self.query_store.load(&self.initial_names());
        let Some(slot) = queries
            .iter_mut()
            .find(|query| query.id == session.query.id)
        else {
            return;
        };
        *slot = session.query.clone();
        self.query_store.save(&queries);
        self.state.configs = queries;
    }

    /// Deletes the query in the open query editor and closes it
    pub(super) fn delete_query(&mut self) -> Vec<Effect> {
        let Some(Dialog::QueryEditor(session)) = &self.panel.dialog else {
            return Vec::new();
        };
        let query_id = session.query.id;
        let mut queries = self.query_store.load(&self.initial_names());
        queries.retain(|query| query.id != query_id);
        self.query_store.save(&queries);
        self.close_dialog()
    }

    pub(super) fn edit_channel(&mut self, edit: &ChannelEdit) {
        let Some(Dialog::ChannelEditor(session)) = &self.panel.dialog else {
            return;
        };
        let channel_id = session.channel_id;
        let mut channels = self.channel_store.load(&self.initial_names());
        let Some(channel) = channels.iter_mut().find(|channel| channel.id == channel_id) else {
            return;
        };
        let before = channel.clone();
        apply_channel_edit(channel, edit);
        if *channel != before {
            self.channel_store.save(&channels);
            self.reload_channels();
        }
    }

    /// First step of deletion. Proceeds only when the channel has queries and there is another channel that can be the destination
    pub(super) fn begin_channel_delete(&mut self) {
        let Some(Dialog::ChannelEditor(session)) = &self.panel.dialog else {
            return;
        };
        let channel_id = session.channel_id;
        let has_members = self
            .state
            .configs
            .iter()
            .any(|config| config.channel_id == channel_id);
        let has_destination = self
            .state
            .channels
            .iter()
            .any(|channel| channel.id != channel_id);
        if has_members && has_destination {
            if let Some(Dialog::ChannelEditor(session)) = &mut self.panel.dialog {
                session.delete = DeleteStage::ChoosingDestination { destination: None };
            }
        }
    }

    /// Chooses the destination. The channel being deleted and channels that do not exist cannot be chosen
    pub(super) fn choose_delete_destination(&mut self, destination: Option<ChannelId>) {
        let Some(Dialog::ChannelEditor(session)) = &self.panel.dialog else {
            return;
        };
        if !matches!(session.delete, DeleteStage::ChoosingDestination { .. }) {
            return;
        }
        let channel_id = session.channel_id;
        let valid = destination.is_none_or(|id| {
            id != channel_id && self.state.channels.iter().any(|channel| channel.id == id)
        });
        if valid {
            if let Some(Dialog::ChannelEditor(session)) = &mut self.panel.dialog {
                session.delete = DeleteStage::ChoosingDestination { destination };
            }
        }
    }

    pub(super) fn cancel_channel_delete(&mut self) {
        if let Some(Dialog::ChannelEditor(session)) = &mut self.panel.dialog {
            session.delete = DeleteStage::Idle;
        }
    }

    /// Deletes the channel in the open channel editor and closes it.
    /// To avoid queries with no channel, the queries are moved to the destination before the channel is deleted
    pub(super) fn delete_channel(&mut self) {
        let Some(Dialog::ChannelEditor(session)) = &self.panel.dialog else {
            return;
        };
        let (channel_id, stage) = (session.channel_id, session.delete);
        let queries = self.query_store.load(&self.initial_names());
        if queries.iter().any(|query| query.channel_id == channel_id) {
            let DeleteStage::ChoosingDestination {
                destination: Some(destination),
            } = stage
            else {
                return;
            };
            self.query_store
                .save(&reassigning_channel(&queries, channel_id, destination));
        }
        let mut channels = self.channel_store.load(&self.initial_names());
        channels.retain(|channel| channel.id != channel_id);
        self.channel_store.save(&channels);
        self.reload_channels();
        self.close_dialog();
    }
}

fn apply_channel_edit(channel: &mut ChannelConfig, edit: &ChannelEdit) {
    match edit {
        ChannelEdit::Name { name } => channel.name.clone_from(name),
        ChannelEdit::Symbol { symbol } => {
            if SYMBOL_PALETTE.contains(&symbol.as_str()) {
                channel.symbol_name.clone_from(symbol);
            }
        }
        ChannelEdit::ShowsInMenuBar { enabled } => channel.shows_in_menu_bar = *enabled,
        ChannelEdit::NotifyOnNewMatch { enabled } => channel.notify_on_new_match = *enabled,
        ChannelEdit::NotifyOnCiChange { enabled } => channel.notify_on_ci_change = *enabled,
        ChannelEdit::NotifyOnReviewDecision { enabled } => {
            channel.notify_on_review_decision = *enabled;
        }
        ChannelEdit::NotifyOnNewComment { enabled } => channel.notify_on_new_comment = *enabled,
    }
}
