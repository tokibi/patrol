import type { Action, ImportConfirmView } from "../../shared/core";
import { PushButton } from "../../shared/ui/push-button";
import { AlertLayout } from "./alert-layout";

/** 説明の文。ホストが追加されるときは、トークンの取得方法を続ける */
const messageOf = (view: ImportConfirmView) => {
  const replace = `現在のチャンネルとクエリを、ファイル内のチャンネル${view.channelCount}件とクエリ${view.queryCount}件で置き換えます。この操作は取り消せません。`;
  if (view.addedHostnames.length === 0) {
    return replace;
  }
  return `${replace}\n\n次のホストが追加されます: ${view.addedHostnames.join("、")}\n追加されたホストを利用するには、gh auth login --hostname <ホスト名> でトークンを取得してください。`;
};

/** 設定ファイルの読み込みの確認。「置き換える」まで、何も保存されない */
export const ImportConfirm = ({
  view,
  onAction,
}: {
  view: ImportConfirmView;
  onAction: (action: Action) => void;
}) => (
  <AlertLayout message={messageOf(view)} title="設定を置き換えますか?">
    <PushButton onClick={() => onAction({ type: "closeDialog" })}>
      キャンセル
    </PushButton>
    <PushButton
      destructive
      isDefault
      onClick={() => onAction({ type: "confirmImport" })}
    >
      置き換える
    </PushButton>
  </AlertLayout>
);
