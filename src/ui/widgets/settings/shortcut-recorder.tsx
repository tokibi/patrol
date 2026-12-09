import { useEffect, useRef } from "react";

import type { Action, ShortcutView } from "../../shared/core";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface ShortcutRecorderProps {
  shortcut: ShortcutView | null;
  /** コアが、キー入力の記録中と判断している */
  recording: boolean;
  onAction: (action: Action) => void;
}

/**
 * ショートカットの欄(KeyboardShortcutsの `Recorder`)。クリックかフォーカスで記録が始まり、押されたキーを
 * `KeyboardEvent.code` と修飾キーのままコアに渡す。何が登録でき(修飾キーが要る)、Escが取り消しで、Deleteが解除かは、コアが決める。
 * 記録が終わったら(コアの `recording` が戻ったら)、フォーカスを外す
 */
export const ShortcutRecorder = ({
  shortcut,
  recording,
  onAction,
}: ShortcutRecorderProps) => {
  const field = useRef<HTMLButtonElement>(null);
  const wasRecording = useRef(recording);
  useEffect(() => {
    if (wasRecording.current && !recording) {
      field.current?.blur();
    }
    wasRecording.current = recording;
  }, [recording]);

  return (
    <div
      className="recorder text-body"
      data-has-shortcut={shortcut ? "" : undefined}
      data-recorder=""
      data-recording={recording || undefined}
    >
      <button
        aria-label="パネルの表示/非表示のショートカット"
        className="recorder-field"
        onBlur={() => {
          if (recording) {
            onAction({ type: "stopRecordingShortcut" });
          }
        }}
        // WebKitは、ボタンをクリックしてもフォーカスを移さない
        onClick={(event) => event.currentTarget.focus()}
        onFocus={() => {
          if (!recording) {
            onAction({ type: "startRecordingShortcut" });
          }
        }}
        onKeyDown={(event) => {
          const { code, metaKey, shiftKey, altKey, ctrlKey } = event;
          // 変換中のキーと、Tabによるフォーカスの移動は、記録に使わない
          if (!recording || event.nativeEvent.isComposing) {
            return;
          }
          if (code === "Tab" && !(metaKey || shiftKey || altKey || ctrlKey)) {
            return;
          }
          event.preventDefault();
          event.stopPropagation();
          onAction({
            type: "recordShortcutKey",
            code,
            modifiers: {
              meta: metaKey,
              shift: shiftKey,
              alt: altKey,
              ctrl: ctrlKey,
            },
          });
        }}
        ref={field}
        type="button"
      >
        {recording && "Press Shortcut"}
        {!recording && (shortcut ? shortcut.label : "Record Shortcut")}
      </button>
      {!recording && shortcut && (
        <button
          aria-label="ショートカットを解除"
          className="recorder-clear text-ink-tertiary hover:text-ink-secondary"
          onClick={() => onAction({ type: "setShortcut", shortcut: null })}
          title="ショートカットを解除"
          type="button"
        >
          <SymbolIcon name="xmark.circle.fill" size={12} />
        </button>
      )}
    </div>
  );
};
