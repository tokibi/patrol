import type { Action, Locale, NoticeView } from "../../shared/core";
import {
  settingsFileErrorText,
  useLocale,
  useMessages,
} from "../../shared/i18n";
import { PushButton } from "../../shared/ui/push-button";
import { AlertLayout } from "./alert-layout";

const messageOf = (view: NoticeView, locale: Locale): string =>
  view.type === "fileWriteFailed" || view.type === "fileReadFailed"
    ? view.message
    : settingsFileErrorText(view.error, locale);

/** A notice for a failure to export or import a settings file */
export const Notice = ({
  view,
  onAction,
}: {
  view: NoticeView;
  onAction: (action: Action) => void;
}) => {
  const t = useMessages();
  const locale = useLocale();
  return (
    <AlertLayout
      message={messageOf(view, locale)}
      title={t.alerts.noticeTitles[view.type]}
    >
      <PushButton isDefault onClick={() => onAction({ type: "closeDialog" })}>
        {t.common.ok}
      </PushButton>
    </AlertLayout>
  );
};
