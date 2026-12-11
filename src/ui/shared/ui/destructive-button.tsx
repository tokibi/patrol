import { useEffect, useState } from "react";

import { useMessages } from "../i18n";
import { SymbolIcon } from "./symbol-icon";

/** How long (ms) the confirm state stays without a press */
const CONFIRM_TIMEOUT = 4000;

interface DestructiveButtonProps {
  title: string;
  emphasized?: boolean;
  disabled?: boolean;
  help: string;
  onClick: () => void;
}

/** A delete-type button. Normally an outlined red button; right before confirming (emphasized) it is solid red */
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
 * A delete button that needs two presses. The first press changes it to "本当に削除する", and it reverts if not pressed for 4 seconds.
 * This confirmation is UI state; only the confirmed delete action goes to the core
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
