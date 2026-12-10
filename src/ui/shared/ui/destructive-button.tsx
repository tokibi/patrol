import { useEffect, useState } from "react";

import { useMessages } from "../i18n";
import { SymbolIcon } from "./symbol-icon";

/** 確認の状態を、押されないまま保つ時間(ms) */
const CONFIRM_TIMEOUT = 4000;

interface DestructiveButtonProps {
  title: string;
  emphasized?: boolean;
  disabled?: boolean;
  help: string;
  onClick: () => void;
}

/** 削除系のボタン。通常は赤い枠線付きのボタン、確定の直前(emphasized)は赤ベタで示す */
export const DestructiveButton = ({
  title,
  emphasized = false,
  disabled,
  help,
  onClick,
}: DestructiveButtonProps) => (
  <button
    className="destructive-button text-meta"
    data-emphasized={emphasized || undefined}
    disabled={disabled}
    onClick={onClick}
    title={help}
    type="button"
  >
    <SymbolIcon name="trash" size={12} />
    <span>{title}</span>
  </button>
);

/**
 * 2回押して確定する削除ボタン。1回目で「本当に削除する」に変わり、4秒押されなければ戻る。
 * この確認はUIの状態で、コアには、確定した削除の操作だけを渡す
 */
export const DeleteConfirmButton = ({
  help,
  onConfirm,
}: {
  help: string;
  onConfirm: () => void;
}) => {
  const t = useMessages().deleteButton;
  const [confirming, setConfirming] = useState(false);
  useEffect(() => {
    if (!confirming) {
      return;
    }
    const timer = setTimeout(() => setConfirming(false), CONFIRM_TIMEOUT);
    return () => clearTimeout(timer);
  }, [confirming]);

  return (
    <DestructiveButton
      emphasized={confirming}
      help={confirming ? t.confirmHint : help}
      onClick={() => {
        if (confirming) {
          onConfirm();
        } else {
          setConfirming(true);
        }
      }}
      title={confirming ? t.confirm : t.delete}
    />
  );
};
