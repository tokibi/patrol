import type { Action, ImportConfirmView } from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import type { Messages } from "../../shared/i18n";
import { PushButton } from "../../shared/ui/push-button";
import { AlertLayout } from "./alert-layout";

/** 説明の文。ホストが追加されるときは、トークンの取得方法を続ける */
const messageOf = (
  view: ImportConfirmView,
  t: Messages["alerts"]["importConfirm"]
) => {
  const replace = t.message(view.channelCount, view.queryCount);
  if (view.addedHostnames.length === 0) {
    return replace;
  }
  return `${replace}\n\n${t.addedHosts(view.addedHostnames)}`;
};

/** 設定ファイルの読み込みの確認。「置き換える」まで、何も保存されない */
export const ImportConfirm = ({
  view,
  onAction,
}: {
  view: ImportConfirmView;
  onAction: (action: Action) => void;
}) => {
  const t = useMessages();
  return (
    <AlertLayout
      message={messageOf(view, t.alerts.importConfirm)}
      title={t.alerts.importConfirm.title}
    >
      <PushButton onClick={() => onAction({ type: "closeDialog" })}>
        {t.common.cancel}
      </PushButton>
      <PushButton
        destructive
        isDefault
        onClick={() => onAction({ type: "confirmImport" })}
      >
        {t.alerts.importConfirm.replace}
      </PushButton>
    </AlertLayout>
  );
};
