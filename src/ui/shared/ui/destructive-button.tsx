import { useEffect, useState } from "react";

import { cx } from "./cx";

/** 確認の状態を、押されないまま保つ時間(ms) */
const CONFIRM_TIMEOUT = 4000;

/** 削除系ボタンのラベル。通常は赤い文字だけで、確定の直前(emphasized)は柔らかい赤の面で示す */
const DestructiveLabel = ({
  title,
  emphasized = false,
}: {
  title: string;
  emphasized?: boolean;
}) => (
  <span
    className={cx(
      "text-body inline-block rounded-full px-2 py-[3px]",
      emphasized ? "text-critical-strong bg-critical/10" : "text-critical"
    )}
  >
    {title}
  </span>
);

interface DestructiveButtonProps {
  title: string;
  emphasized?: boolean;
  disabled?: boolean;
  help: string;
  onClick: () => void;
}

/** 削除系の、枠のないボタン。無効のときは薄くなる */
export const DestructiveButton = ({
  title,
  emphasized,
  disabled,
  help,
  onClick,
}: DestructiveButtonProps) => (
  <button
    className="flex shrink-0 items-center disabled:opacity-40"
    disabled={disabled}
    onClick={onClick}
    title={help}
    type="button"
  >
    <DestructiveLabel emphasized={emphasized} title={title} />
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
      help={confirming ? "もう一度クリックで確定" : help}
      onClick={() => {
        if (confirming) {
          onConfirm();
        } else {
          setConfirming(true);
        }
      }}
      title={confirming ? "本当に削除する" : "削除..."}
    />
  );
};
