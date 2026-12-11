//! ダイアログの操作(Swift版 `PanelView` の `InlineQueryEditor` / `InlineChannelEditor`)。
//! 編集は開いているダイアログの対象に対して行い、値は保存先へ即時反映する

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
    /// クエリエディタを開く。存在しないクエリは開かない。
    /// 開いた時点で検索式が正規形に書き換わる場合(`QueryEditorSession::open`)は、保存先にも反映する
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

    /// チャンネルエディタを開く。存在しないチャンネルは開かない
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

    /// ダイアログを閉じる。クエリエディタは、検索式の変更や新規クエリのアイテムを
    /// 次のtickを待たずに取得するため、取得をやり直させる。
    /// チャンネルエディタは、削除で付け替わった所属クエリをサイドバーへ反映する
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

    /// 編集中のクエリを、保存先の同じidのクエリへ書き込む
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

    /// 開いているクエリエディタのクエリを削除して閉じる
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

    /// 削除の1段階目。所属クエリがあり、移動先にできる他のチャンネルがあるときだけ進める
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

    /// 移動先を選ぶ。削除するチャンネル自身や存在しないチャンネルは選べない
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

    /// 開いているチャンネルエディタのチャンネルを削除して閉じる。
    /// 所属先のないクエリを作らないよう、所属クエリはチャンネルより先に移動先へ付け替える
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
