import { useState } from "react";

import type { Action, SettingsYamlView } from "../../shared/core";
import {
  settingsFileErrorText,
  useLocale,
  useMessages,
} from "../../shared/i18n";
import { FormLabel, FormRow } from "../../shared/ui/form";
import { IconButton } from "../../shared/ui/icon-button";
import { PushButton } from "../../shared/ui/push-button";
import { TextField } from "../../shared/ui/text-field";
import { ESCAPE_LAYER, useEscape } from "../../shared/ui/use-escape";

const leaveField = () => {
  if (document.activeElement instanceof HTMLElement) {
    document.activeElement.blur();
  }
};

export const YamlEditor = ({
  view,
  onAction,
}: {
  view: SettingsYamlView;
  onAction: (action: Action) => void;
}) => {
  const t = useMessages().settings;
  const locale = useLocale();
  const [focused, setFocused] = useState(false);
  useEscape(leaveField, ESCAPE_LAYER.field, focused);

  let error: string | null = null;
  if (view.type === "edited" && view.error) {
    error = settingsFileErrorText(view.error, locale);
  } else if (view.type === "unavailable") {
    error = t.yamlUnavailable(settingsFileErrorText(view.error, locale));
  }
  const edited = view.type === "edited";

  return (
    <FormRow stack>
      <div className="flex items-center gap-3">
        <FormLabel
          description={t.settingsFileDescription}
          label={t.settingsFile}
          singleLine
        />
        <div className="flex shrink-0 items-center gap-0.5">
          <IconButton
            box={28}
            onClick={() => onAction({ type: "exportSettings" })}
            symbol="square.and.arrow.up"
            symbolSize={13}
            title={t.export}
            tone="raised"
          />
          <IconButton
            box={28}
            onClick={() => onAction({ type: "importSettings" })}
            symbol="square.and.arrow.down"
            symbolSize={13}
            title={t.import}
            tone="raised"
          />
        </div>
      </div>
      <div
        onBlur={() => setFocused(false)}
        onFocus={() => setFocused(true)}
        role="presentation"
      >
        <TextField
          label={t.settingsFile}
          monospace
          multiline
          onChange={(text) => onAction({ type: "editSettingsYaml", text })}
          rows={14}
          value={view.type === "unavailable" ? "" : view.text}
        />
      </div>
      <div className="flex items-start gap-3">
        {error !== null && (
          <p
            className="text-micro text-critical m-0 min-w-0 flex-1 break-words whitespace-pre-line"
            role="alert"
          >
            {error}
          </p>
        )}
        <div className="ml-auto flex shrink-0 items-center gap-2">
          <PushButton
            disabled={!edited}
            onClick={() => onAction({ type: "revertSettingsYaml" })}
          >
            {t.revert}
          </PushButton>
          <PushButton
            disabled={!edited}
            isDefault
            onClick={() => onAction({ type: "applySettingsYaml" })}
          >
            {t.apply}
          </PushButton>
        </div>
      </div>
    </FormRow>
  );
};
