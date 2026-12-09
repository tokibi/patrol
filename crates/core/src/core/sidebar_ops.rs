//! サイドバーとフィードの操作(Swift版 `PanelView` の Sidebar actions と、`SidebarView` の並び替え)

use crate::channels::ChannelConfig;
use crate::ids::{ChannelId, QueryId};
use crate::panel_state::JumpTarget;
use crate::queries::QueryConfig;
use crate::query_form::QueryForm;
use crate::sidebar_tree::{moved_channels, moved_queries, QueryDropTarget, SidebarGroup};

use super::Core;

impl Core {
    pub(super) fn select_channel(&mut self, channel_id: ChannelId) {
        self.state.set_selected_channel(Some(channel_id));
    }

    /// クエリ行のクリック: 対象クエリを開いてフィードの該当位置へスクロールさせる。
    /// 設定画面からはメイン画面に戻る。選択外チャンネルのクエリは、先にそのチャンネルへ選択を切り替える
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
        if channel_id != self.state.effective_selected_channel_id()
            && self
                .state
                .channels
                .iter()
                .any(|channel| channel.id == channel_id)
        {
            self.state.set_selected_channel(Some(channel_id));
        }
        // 折りたたまれたままでは、クリックが空振りする
        self.state.expand_query(query_id);
        self.panel.jump_target = Some(JumpTarget::Query { query_id });
    }

    /// クエリ見出しの警告のクリック: クエリを開いて、CI失敗中の先頭PRへスクロールさせる
    pub(super) fn jump_to_first_failure(&mut self, query_id: QueryId) {
        let failing = self
            .state
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.queries.iter().find(|query| query.id == query_id))
            .and_then(|query| {
                query
                    .items
                    .iter()
                    .find(|item| item.pull_request().is_some_and(|pr| pr.is_ci_failing()))
            })
            .map(|item| item.id().to_owned());
        let Some(item_id) = failing else {
            return;
        };
        self.state.expand_query(query_id);
        self.panel.jump_target = Some(JumpTarget::Item { item_id });
    }

    /// クエリをドロップ先へ移動する。保存先は設定ダイアログと同じstore
    pub(super) fn move_query(&mut self, query_id: QueryId, target: QueryDropTarget) {
        let queries = self.query_store.load();
        let Some(moved) = moved_queries(&self.state.channels, &queries, query_id, target) else {
            return;
        };
        self.query_store.save(&moved);
        self.state.configs = moved;
    }

    /// チャンネルをドロップ先グループの前後へ移動する(並び順=メニューバーのセグメント順)
    pub(super) fn move_channel(
        &mut self,
        channel_id: ChannelId,
        target: SidebarGroup,
        after: bool,
    ) {
        let channels = self.channel_store.load();
        let Some(moved) = moved_channels(&channels, channel_id, target, after) else {
            return;
        };
        self.channel_store.save(&moved);
        // store側の正規化(デフォルトチャンネルの補完など)を含めて読み込み直し、反映する
        self.reload_channels();
    }

    /// 見出しの「+」: チャンネルを作成して、すぐ設定ダイアログを開く
    pub(super) fn add_channel(&mut self) {
        let mut channels = self.channel_store.load();
        let new = ChannelConfig::new(ChannelId::from(self.ids.new_uuid()), "新しいチャンネル");
        let channel_id = new.id;
        channels.push(new);
        self.channel_store.save(&channels);
        self.reload_channels();
        self.open_channel_editor(channel_id);
    }

    /// チャンネル行の「+」: そのチャンネル所属でクエリを作成して、すぐエディタを開く。
    /// クエリは全体で `MAX_QUERIES` まで
    pub(super) fn add_query(&mut self, channel_id: ChannelId) {
        let mut queries = self.query_store.load();
        if queries.len() >= QueryConfig::MAX_QUERIES {
            return;
        }
        let new = QueryConfig::new(
            QueryId::from(self.ids.new_uuid()),
            "新しいクエリ",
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
