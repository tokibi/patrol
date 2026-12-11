import type { Action, ImportConfirmView } from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import type { Messages } from "../../shared/i18n";
import { PushButton } from "../../shared/ui/push-button";
import { AlertLayout } from "./alert-layout";

/** The description text. When hosts are added, how to get a token follows */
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

/** Confirmation for loading a settings file. Nothing is saved until "置き換える" */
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
