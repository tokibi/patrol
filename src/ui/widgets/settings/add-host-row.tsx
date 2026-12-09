import type { Action, AddHostView } from "../../shared/core";
import { FormRow } from "../../shared/ui/form";
import { PushButton } from "../../shared/ui/push-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { TextField } from "../../shared/ui/text-field";
import { ESCAPE_LAYER, useEscape } from "../../shared/ui/use-escape";

/**
 * ホストの追加行。通常は「ホストを追加」のボタンだけで、押すと入力欄に変わる。
 * 入力が追加できるかは、コアが決める(`hostname` が `null` の間は、追加ボタンが無効)
 */
export const AddHostRow = ({
  view,
  onAction,
}: {
  view: AddHostView;
  onAction: (action: Action) => void;
}) =>
  view.type === "closed" ? (
    <FormRow>
      <button
        className="text-ink-secondary flex items-center gap-1.5"
        onClick={() => onAction({ type: "startAddingHost" })}
        type="button"
      >
        <SymbolIcon name="plus" size={13} />
        ホストを追加
      </button>
    </FormRow>
  ) : (
    <OpenAddHostRow onAction={onAction} view={view} />
  );

const OpenAddHostRow = ({
  view,
  onAction,
}: {
  view: Extract<AddHostView, { type: "open" }>;
  onAction: (action: Action) => void;
}) => {
  const cancel = () => onAction({ type: "cancelAddingHost" });
  const add = () => onAction({ type: "addHost" });
  useEscape(cancel, ESCAPE_LAYER.field);
  return (
    <FormRow minHeight={44}>
      <TextField
        align="left"
        autoFocus
        label="ホスト名"
        onChange={(text) => onAction({ type: "editNewHostname", text })}
        onSubmit={add}
        placeholder="ホスト名(例: ghes.example.com)"
        value={view.text}
      />
      <PushButton disabled={view.hostname === null} onClick={add}>
        追加
      </PushButton>
      <PushButton onClick={cancel}>キャンセル</PushButton>
    </FormRow>
  );
};
