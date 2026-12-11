import type { Action, AddHostView } from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import { FormRow } from "../../shared/ui/form";
import { PushButton } from "../../shared/ui/push-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { TextField } from "../../shared/ui/text-field";
import { ESCAPE_LAYER, useEscape } from "../../shared/ui/use-escape";

/**
 * The add-host row. Normally only an "ホストを追加" button, and pressing it turns it into an inline input.
 * The core decides whether the input can be added (while `hostname` is `null`, the add button is disabled)
 */
export const AddHostRow = ({
  view,
  onAction,
}: {
  view: AddHostView;
  onAction: (action: Action) => void;
}) => {
  const t = useMessages().settings;
  return view.type === "closed" ? (
    <FormRow>
      <button
        className="text-meta text-accent flex w-full items-center gap-1.5 font-medium"
        onClick={() => onAction({ type: "startAddingHost" })}
        type="button"
      >
        <SymbolIcon name="plus" size={12} weight="medium" />
        <span>{t.addHost}</span>
      </button>
    </FormRow>
  ) : (
    <OpenAddHostRow onAction={onAction} view={view} />
  );
};

const OpenAddHostRow = ({
  view,
  onAction,
}: {
  view: Extract<AddHostView, { type: "open" }>;
  onAction: (action: Action) => void;
}) => {
  const messages = useMessages();
  const t = messages.settings;
  const cancel = () => onAction({ type: "cancelAddingHost" });
  const add = () => onAction({ type: "addHost" });
  useEscape(cancel, ESCAPE_LAYER.field);
  return (
    <FormRow>
      <div className="min-w-0 flex-1">
        <TextField
          align="left"
          autoFocus
          label={t.hostname}
          onChange={(text) => onAction({ type: "editNewHostname", text })}
          onSubmit={add}
          placeholder={t.hostnamePlaceholder}
          value={view.text}
        />
      </div>
      <PushButton disabled={view.hostname === null} isDefault onClick={add}>
        {t.add}
      </PushButton>
      <PushButton onClick={cancel}>{messages.common.cancel}</PushButton>
    </FormRow>
  );
};
