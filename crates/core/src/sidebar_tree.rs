//! サイドバーのツリー(Swift版 `SidebarView` のチャンネルグルーピングとドラッグ並び替え)。
//!
//! チャンネルを最上位とし、配下に所属クエリを並べる。削除済みチャンネルを参照するクエリは、
//! 末尾の「未所属」グループにまとめる。並び替えはチャンネルの順(=メニューバーのセグメント順)と、
//! クエリの順(=フィードの順)を同時に決めるため、ここで純粋関数として持つ。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::channels::ChannelConfig;
use crate::ids::{ChannelId, QueryId};
use crate::queries::QueryConfig;

/// サイドバーのグループ。Swift版のグループキー(チャンネルのuuidString、または `unaffiliated`)に当たる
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
    /// 削除済みチャンネルを参照するクエリの受け皿。選択・追加・設定・移動はできない
    Unaffiliated,
}

impl SidebarGroup {
    /// 永続化するキー(折りたたみ状態の保存に使う。Swift版の `groupKey`)
    pub fn key(self) -> String {
        match self {
            Self::Channel { channel_id } => channel_id.to_string(),
            Self::Unaffiliated => "unaffiliated".to_owned(),
        }
    }
}

/// チャンネル1つ分の表示グループ
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelGroup<'a> {
    /// `None` は未所属グループ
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

/// チャンネルごとの表示グループ。クエリの相対順は保存順を維持する。
/// 空のチャンネルも、ドロップでクエリを所属させる先になるため表示する。
/// 削除済みチャンネルを参照するクエリは末尾のグループにまとめる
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

/// クエリのドロップ先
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
    /// クエリ行へのドロップ。対象行の上半分は前(`after` が偽)、下半分は後ろに挿入する
    Query {
        #[ts(type = "string")]
        query_id: QueryId,
        after: bool,
    },
    /// チャンネル見出しへのドロップ。そのグループの先頭に挿入する
    GroupHeader { group: SidebarGroup },
}

/// クエリをドロップ先へ移動した保存順。行へのドロップは前後に挿入し、グループをまたぐ場合は
/// 所属チャンネルも付け替える。見出しへのドロップはそのグループの先頭に挿入する。
/// 保存順は表示(チャンネルグループ)の平坦化順に揃えるため、フィードも同じ順になる。
/// 何も変わらない場合(自分自身へのドロップ、存在しない行など)は `None`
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

    // ドラッグ対象を除いた表示順。この並びに挿入して保存順を表示順に揃える
    let groups = channel_groups(channels, &remaining);
    let mut rest: Vec<QueryConfig> = groups
        .iter()
        .flat_map(|group| group.configs.iter().cloned())
        .collect();
    let insertion_index = match target {
        QueryDropTarget::GroupHeader { group } => {
            // 見出しにチャンネルが見つからない(削除済みグループ)場合は所属を変更しない
            if let SidebarGroup::Channel { channel_id } = group {
                if let Some(channel) = channels.iter().find(|channel| channel.id == channel_id) {
                    moved.channel_id = channel.id;
                }
            }
            start_index(&groups, group)
        }
        QueryDropTarget::Query { query_id, after } => {
            let target_index = rest.iter().position(|query| query.id == query_id)?;
            // 削除済みチャンネルへの参照は解決できないため、所属は変更しない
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

/// グループ先頭の挿入位置(=前方グループの件数の累計)。
/// 見つからないグループ(空になった未所属など)は全体の末尾に落とす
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

/// チャンネルをドロップ先グループの前後へ移動した並び。未所属グループ(常に末尾表示)への
/// ドロップは実チャンネルの末尾に挿入する。自分自身へのドロップや存在しないチャンネルは `None`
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
