use crate::{Action, ChannelView, ViewState};

/// コア本体。状態を管理し、`Action` を受けて更新し、`ViewState` を返す。
#[derive(Debug)]
pub struct Core {
    channels: Vec<ChannelView>,
    selected_channel_id: String,
}

impl Core {
    /// 往復の確認用に、固定のデモチャンネルで始める。
    pub fn new() -> Self {
        let channel = |id: &str, name: &str, symbol: &str, count: u32| ChannelView {
            id: id.into(),
            name: name.into(),
            symbol: symbol.into(),
            count,
        };
        Self {
            channels: vec![
                channel("default", "デフォルト", "◆", 3),
                channel("review", "レビュー", "●", 12),
                channel("release", "リリース", "▲", 0),
            ],
            selected_channel_id: "default".into(),
        }
    }

    pub fn dispatch(&mut self, action: Action) {
        match action {
            Action::SelectChannel { channel_id } => {
                // 存在しないチャンネルのIDは無視する
                if self.channels.iter().any(|c| c.id == channel_id) {
                    self.selected_channel_id = channel_id;
                }
            }
        }
    }

    pub fn view(&self) -> ViewState {
        ViewState {
            channels: self.channels.clone(),
            selected_channel_id: self.selected_channel_id.clone(),
        }
    }
}

impl Default for Core {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_channel_updates_view() {
        let mut core = Core::new();
        assert_eq!(core.view().selected_channel_id, "default");
        core.dispatch(Action::SelectChannel {
            channel_id: "review".into(),
        });
        assert_eq!(core.view().selected_channel_id, "review");
    }

    #[test]
    fn select_unknown_channel_is_ignored() {
        let mut core = Core::new();
        core.dispatch(Action::SelectChannel {
            channel_id: "missing".into(),
        });
        assert_eq!(core.view().selected_channel_id, "default");
    }

    #[test]
    fn action_deserializes_from_the_wire_format() {
        let action: Action =
            serde_json::from_str(r#"{"type":"selectChannel","channelId":"review"}"#).unwrap();
        assert_eq!(
            action,
            Action::SelectChannel {
                channel_id: "review".into()
            }
        );
    }

    #[test]
    fn view_serializes_with_camel_case_fields() {
        let json = serde_json::to_value(Core::new().view()).unwrap();
        assert_eq!(json["selectedChannelId"], "default");
        assert_eq!(json["channels"][1]["name"], "レビュー");
    }
}
