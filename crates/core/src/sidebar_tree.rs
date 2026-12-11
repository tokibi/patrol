//! The sidebar tree (the Swift app's `SidebarView` channel grouping and drag reordering).
//!
//! Channels are the top level, with their queries listed under them. Queries that refer to a deleted channel are
//! collected in an "unaffiliated" group at the end. Reordering decides the channel order (= the menu bar segment order) and
//! the query order (= the feed order) at the same time, so it is kept here as pure functions

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::channels::ChannelConfig;
use crate::ids::{ChannelId, QueryId};
use crate::queries::QueryConfig;

/// A sidebar group. Corresponds to the Swift app's group key (the channel's uuidString, or `unaffiliated`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
pub enum SidebarGroup {
    Channel {
        #[ts(type = "string")]
        channel_id: ChannelId,
    },
    /// A place for queries that refer to a deleted channel. It cannot be selected, added to, configured or moved
    Unaffiliated,
}

impl SidebarGroup {
    /// The persisted key (used to store the collapsed state. The Swift app's `groupKey`)
    pub fn key(self) -> String {
        match self {
            Self::Channel { channel_id } => channel_id.to_string(),
            Self::Unaffiliated => "unaffiliated".to_owned(),
        }
    }
}

/// The display group for one channel
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelGroup<'a> {
    /// `None` is the unaffiliated group
    pub channel: Option<&'a ChannelConfig>,
    pub configs: Vec<QueryConfig>,
}

impl ChannelGroup<'_> {
    pub fn group(&self) -> SidebarGroup {
        self.channel.map_or(SidebarGroup::Unaffiliated, |channel| {
            SidebarGroup::Channel {
                channel_id: channel.id,
            }
        })
    }
}

/// The display groups per channel. The relative order of queries keeps the stored order.
/// An empty channel is also shown, because it is a place where a drop can assign a query to it.
/// Queries that refer to a deleted channel are collected in the last group
pub fn channel_groups<'a>(
    channels: &'a [ChannelConfig],
    configs: &[QueryConfig],
) -> Vec<ChannelGroup<'a>> {
    let mut groups: Vec<ChannelGroup<'a>> = channels
        .iter()
        .map(|channel| ChannelGroup {
            channel: Some(channel),
            configs: configs
                .iter()
                .filter(|config| config.channel_id == channel.id)
                .cloned()
                .collect(),
        })
        .collect();
    let dangling: Vec<QueryConfig> = configs
        .iter()
        .filter(|config| {
            !channels
                .iter()
                .any(|channel| channel.id == config.channel_id)
        })
        .cloned()
        .collect();
    if !dangling.is_empty() {
        groups.push(ChannelGroup {
            channel: None,
            configs: dangling,
        });
    }
    groups
}

/// The drop target of a query
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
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
pub enum QueryDropTarget {
    /// A drop on a query row. Inserts before the target row for the upper half (`after` is false) and after it for the lower half
    Query {
        #[ts(type = "string")]
        query_id: QueryId,
        after: bool,
    },
    /// A drop on a channel header. Inserts at the start of that group
    GroupHeader { group: SidebarGroup },
}

/// The stored order after moving a query to the drop target. A drop on a row inserts before or after it, and across groups
/// it also reassigns the channel. A drop on a header inserts at the start of that group.
/// The stored order is aligned to the flattened display order (the channel groups), so the feed has the same order.
/// `None` when nothing changes (a drop on itself, a row that does not exist, and so on)
pub fn moved_queries(
    channels: &[ChannelConfig],
    queries: &[QueryConfig],
    dragged: QueryId,
    target: QueryDropTarget,
) -> Option<Vec<QueryConfig>> {
    if matches!(target, QueryDropTarget::Query { query_id, .. } if query_id == dragged) {
        return None;
    }
    let from_index = queries.iter().position(|query| query.id == dragged)?;
    let mut remaining = queries.to_vec();
    let mut moved = remaining.remove(from_index);

    // The display order without the dragged item. The stored order is aligned to the display order by inserting into this sequence
    let groups = channel_groups(channels, &remaining);
    let mut rest: Vec<QueryConfig> = groups
        .iter()
        .flat_map(|group| group.configs.iter().cloned())
        .collect();
    let insertion_index = match target {
        QueryDropTarget::GroupHeader { group } => {
            // If the channel is not found for the header (a deleted group), the assignment is not changed
            if let SidebarGroup::Channel { channel_id } = group {
                if let Some(channel) = channels.iter().find(|channel| channel.id == channel_id) {
                    moved.channel_id = channel.id;
                }
            }
            start_index(&groups, group)
        }
        QueryDropTarget::Query { query_id, after } => {
            let target_index = rest.iter().position(|query| query.id == query_id)?;
            // A reference to a deleted channel cannot be resolved, so the assignment is not changed
            if channels
                .iter()
                .any(|channel| channel.id == rest[target_index].channel_id)
            {
                moved.channel_id = rest[target_index].channel_id;
            }
            if after {
                target_index + 1
            } else {
                target_index
            }
        }
    };
    rest.insert(insertion_index, moved);
    Some(rest)
}

/// The insertion position at the start of a group (= the running total of the counts of the groups before it).
/// A group that is not found (such as an unaffiliated group that became empty) falls to the end of the whole list
fn start_index(groups: &[ChannelGroup<'_>], target: SidebarGroup) -> usize {
    let mut position = 0;
    for group in groups {
        if group.group() == target {
            return position;
        }
        position += group.configs.len();
    }
    position
}

/// The order after moving a channel before or after the drop target group. A drop on the unaffiliated group (always shown last)
/// inserts at the end of the real channels. A drop on itself or a channel that does not exist gives `None`
pub fn moved_channels(
    channels: &[ChannelConfig],
    dragged: ChannelId,
    target: SidebarGroup,
    after: bool,
) -> Option<Vec<ChannelConfig>> {
    if target
        == (SidebarGroup::Channel {
            channel_id: dragged,
        })
    {
        return None;
    }
    let from_index = channels.iter().position(|channel| channel.id == dragged)?;
    let mut rest = channels.to_vec();
    let moved = rest.remove(from_index);
    let insertion_index = match target {
        SidebarGroup::Channel { channel_id } => rest
            .iter()
            .position(|channel| channel.id == channel_id)
            .map_or(rest.len(), |index| if after { index + 1 } else { index }),
        SidebarGroup::Unaffiliated => rest.len(),
    };
    rest.insert(insertion_index, moved);
    Some(rest)
}

#[cfg(test)]
mod tests;
