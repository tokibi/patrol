//! Sidebar and feed operations (the Sidebar actions of the Swift `PanelView`, and the reordering of `SidebarView`)

use crate::channels::ChannelConfig;
use crate::ids::{ChannelId, QueryId};
use crate::panel_state::JumpTarget;
use crate::queries::QueryConfig;
use crate::query_form::QueryForm;
use crate::sidebar_tree::{moved_channels, moved_queries, QueryDropTarget, SidebarGroup};

use super::Core;

impl Core {
    pub(super) fn select_channel(&mut self, channel_id: ChannelId) {
        self.state.show_only_channel(channel_id);
    }

    pub(super) fn toggle_channel(&mut self, channel_id: ChannelId) {
        self.state.toggle_displayed_channel(channel_id);
    }

    /// Click on a query row: opens the target query and scrolls the feed to the matching position.
    /// From the settings it returns to the main view. For a query in a channel that is not displayed, it first shows only that channel
    pub(super) fn jump_to_query(&mut self, query_id: QueryId) {
        let Some(config) = self
            .state
            .configs
            .iter()
            .find(|config| config.id == query_id)
        else {
            return;
        };
        let channel_id = config.channel_id;
        self.panel.close_settings();
        // A query of a deleted channel leaves the displayed channels as they are
        if !self.state.displayed_channel_ids().contains(&channel_id)
            && self
                .state
                .channels
                .iter()
                .any(|channel| channel.id == channel_id)
        {
            self.state.show_only_channel(channel_id);
        }
        // If the group stays folded, the click does nothing
        self.state.expand_query(query_id);
        self.panel.jump_target = Some(JumpTarget::Query { query_id });
    }

    /// Moves a query to the drop target. The store is the same as the settings dialog's
    pub(super) fn move_query(&mut self, query_id: QueryId, target: QueryDropTarget) {
        let queries = self.query_store.load(&self.initial_names());
        let Some(moved) = moved_queries(&self.state.channels, &queries, query_id, target) else {
            return;
        };
        self.query_store.save(&moved);
        self.state.configs = moved;
    }

    /// Moves a channel before or after the drop target group (order = menu bar segment order)
    pub(super) fn move_channel(
        &mut self,
        channel_id: ChannelId,
        target: SidebarGroup,
        after: bool,
    ) {
        let channels = self.channel_store.load(&self.initial_names());
        let Some(moved) = moved_channels(&channels, channel_id, target, after) else {
            return;
        };
        self.channel_store.save(&moved);
        // Reads again, including the store's normalization (such as adding the default channel), and applies it
        self.reload_channels();
    }

    /// The "+" in the header: creates a channel and opens the settings dialog at once
    pub(super) fn add_channel(&mut self, name: String) {
        let mut channels = self.channel_store.load(&self.initial_names());
        let new = ChannelConfig::new(ChannelId::from(self.ids.new_uuid()), name);
        let channel_id = new.id;
        channels.push(new);
        self.channel_store.save(&channels);
        self.reload_channels();
        self.open_channel_editor(channel_id);
    }

    /// The "+" on a channel row: creates a query in that channel and opens the editor at once.
    /// There can be at most `MAX_QUERIES` queries in total
    pub(super) fn add_query(&mut self, channel_id: ChannelId, name: String) {
        let mut queries = self.query_store.load(&self.initial_names());
        if queries.len() >= QueryConfig::MAX_QUERIES {
            return;
        }
        let new = QueryConfig::new(
            QueryId::from(self.ids.new_uuid()),
            name,
            QueryForm::default().build_query(),
            channel_id,
        );
        let query_id = new.id;
        queries.push(new);
        self.query_store.save(&queries);
        self.state.configs = queries;
        self.open_query_editor(query_id);
    }
}
