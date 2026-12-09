import type { Action, NoticeKind, NoticeView } from "../../shared/core";
import { PushButton } from "../../shared/ui/push-button";
import { AlertLayout } from "./alert-layout";

/** 失敗の種類ごとの見出し。説明は、コアが渡すエラーの文 */
const TITLES: Record<NoticeKind, string> = {
  exportFailed: "設定を書き出せません",
  fileWriteFailed: "ファイルを保存できませんでした",
  fileReadFailed: "設定ファイルを読み込めません",
  importInvalid: "設定ファイルを読み込めません",
};

/** 設定ファイルの書き出し・読み込みの失敗の通知 */
export const Notice = ({
  view,
  onAction,
}: {
  view: NoticeView;
  onAction: (action: Action) => void;
}) => (
  <AlertLayout message={view.message} title={TITLES[view.kind]}>
    <PushButton isDefault onClick={() => onAction({ type: "closeDialog" })}>
      OK
    </PushButton>
  </AlertLayout>
);
