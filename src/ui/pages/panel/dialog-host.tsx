import { useEffect, useState } from "react";

import type { Action, DialogView } from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import type { Messages } from "../../shared/i18n";
import { DialogFrame } from "../../shared/ui/dialog-frame";
import { ImportConfirm } from "../../widgets/alerts/import-confirm";
import { Notice } from "../../widgets/alerts/notice";
import { ChannelEditor } from "../../widgets/channel-editor/channel-editor";
import { QueryEditor } from "../../widgets/query-editor/query-editor";

/** The length of the close animation (150ms). Same as `dialog-out` in `native-form.css` */
const CLOSE_DURATION = 150;

/** Heading, icon and width for each kind of dialog */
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
 * Overlays the dialog the core has open on the panel. After it closes, the last content stays during the close animation
 * (The core sets the dialog to `null` as soon as it closes, so this component remembers the content for the animation)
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
