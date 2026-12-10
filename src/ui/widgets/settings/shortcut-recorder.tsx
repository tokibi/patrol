import { useEffect, useRef } from "react";

import type { Action, ShortcutView } from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface ShortcutRecorderProps {
  shortcut: ShortcutView | null;
  /** コアが、キー入力の記録中と判断している */
  recording: boolean;
  onAction: (action: Action) => void;
}

const RecorderLabel = ({
  recording,
  shortcut,
}: {
  recording: boolean;
  shortcut: ShortcutView | null;
}) => {
  const t = useMessages().settings;
  if (recording) {
    return (
      <>
        <span className="bg-accent pulse-soft size-1.5 rounded-full" />
        <span>{t.shortcutPrompt}</span>
      </>
    );
  }
  if (shortcut) {
    return (
      <>
        {shortcut.keys.map((key, index) => (
          <kbd
            className="bg-chip text-ink text-micro rounded-nested inline-flex h-[18px] min-w-[18px] items-center justify-center px-1 font-medium"
            key={`${key}:${index}`}
          >
            {key}
          </kbd>
        ))}
      </>
    );
  }
  return <span>{t.shortcutRecord}</span>;
};

/**
 * ショートカットの記録欄。クリックかフォーカスで記録が始まり、押されたキーをコアに渡す。
 * 設定済みショートカットはキートップ風のバッジで示し、記録中は青いリングと日本語ラベルで示す
 */
export const ShortcutRecorder = ({
  shortcut,
  recording,
  onAction,
}: ShortcutRecorderProps) => {
  const t = useMessages().settings;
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
      className="recorder text-meta"
      data-has-shortcut={shortcut ? "" : undefined}
      data-recorder=""
      data-recording={recording || undefined}
    >
      <button
        aria-label={t.shortcutField}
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
        <RecorderLabel recording={recording} shortcut={shortcut} />
      </button>
      {!recording && shortcut && (
        <button
          aria-label={t.shortcutClear}
          className="recorder-clear"
          onClick={() => onAction({ type: "setShortcut", shortcut: null })}
          title={t.shortcutClear}
          type="button"
        >
          <SymbolIcon name="xmark" size={11} weight="medium" />
        </button>
      )}
    </div>
  );
};
