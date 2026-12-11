import { useEffect, useRef } from "react";

import type { Action, DisplayMode, ShortcutView } from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface ShortcutRecorderProps {
  displayMode: DisplayMode;
  shortcut: ShortcutView | null;
  /** The core has decided that key input is being recorded */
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
 * The shortcut recording field. Recording starts on click or focus, and the pressed key is passed to the core.
 * A configured shortcut is shown as a key-top-like badge, and while recording, a blue ring and a Japanese label are shown
 */
export const ShortcutRecorder = ({
  displayMode,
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
        aria-label={t.shortcut[displayMode].field}
        className="recorder-field"
        onBlur={() => {
          if (recording) {
            onAction({ type: "stopRecordingShortcut" });
          }
        }}
        // WebKit does not move focus when a button is clicked
        onClick={(event) => event.currentTarget.focus()}
        onFocus={() => {
          if (!recording) {
            onAction({ type: "startRecordingShortcut" });
          }
        }}
        onKeyDown={(event) => {
          const { code, metaKey, shiftKey, altKey, ctrlKey } = event;
          // Keys during IME composition and focus movement by Tab are not used for recording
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
