import { useEffect, useState } from "react";

import type { Action, DialogView } from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import type { Messages } from "../../shared/i18n";
import { DialogFrame } from "../../shared/ui/dialog-frame";
import { ImportConfirm } from "../../widgets/alerts/import-confirm";
import { Notice } from "../../widgets/alerts/notice";
import { ChannelEditor } from "../../widgets/channel-editor/channel-editor";
import { QueryEditor } from "../../widgets/query-editor/query-editor";

/** 閉じる動き(150ms)の長さ。`native-form.css` の `dialog-out` と同じ */
const CLOSE_DURATION = 150;

/** ダイアログの種類ごとの見出し・アイコン・幅 */
const frameProps = (
  dialog: DialogView,
  t: Messages
): { title?: string; symbol?: string; width: number } => {
  switch (dialog.type) {
    case "queryEditor": {
      return { title: t.queryEditor.title, symbol: "gearshape", width: 500 };
    }
    case "channelEditor": {
      return {
        title: t.channelEditor.title,
        symbol: dialog.symbol,
        width: 500,
      };
    }
    case "importConfirm":
    case "notice": {
      return { width: 400 };
    }
    default: {
      return dialog satisfies never;
    }
  }
};

const Content = ({
  dialog,
  onAction,
}: {
  dialog: DialogView;
  onAction: (action: Action) => void;
}) => {
  switch (dialog.type) {
    case "queryEditor": {
      return <QueryEditor onAction={onAction} view={dialog} />;
    }
    case "channelEditor": {
      return <ChannelEditor onAction={onAction} view={dialog} />;
    }
    case "importConfirm": {
      return <ImportConfirm onAction={onAction} view={dialog} />;
    }
    case "notice": {
      return <Notice onAction={onAction} view={dialog.notice} />;
    }
    default: {
      return null;
    }
  }
};

/**
 * コアが開いているダイアログを、パネルの上に重ねる。閉じたあとも、閉じる動きの間は最後の内容を残す
 * (コアはダイアログを閉じた時点で `null` にするため、動きの間の内容はここで覚えておく)
 */
export const DialogHost = ({
  dialog,
  onAction,
}: {
  dialog: DialogView | null;
  onAction: (action: Action) => void;
}) => {
  const t = useMessages();
  const [retained, setRetained] = useState(dialog);
  if (dialog && dialog !== retained) {
    setRetained(dialog);
  }
  useEffect(() => {
    if (dialog) {
      return;
    }
    const timer = setTimeout(() => setRetained(null), CLOSE_DURATION);
    return () => clearTimeout(timer);
  }, [dialog]);

  const shown = dialog ?? retained;
  if (!shown) {
    return null;
  }
  return (
    <DialogFrame
      closing={dialog === null}
      key={shown.type}
      onClose={() => onAction({ type: "closeDialog" })}
      {...frameProps(shown, t)}
    >
      <Content dialog={shown} onAction={onAction} />
    </DialogFrame>
  );
};
