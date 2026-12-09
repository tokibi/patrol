import type { DialogView } from "../../shared/core/generated/DialogView";

/** ダイアログの仮の表示。本体はフェーズ7で作る。閉じる操作だけを置いて、パネルを使えるようにしておく */
export const DialogPlaceholder = ({
  dialog,
  onClose,
}: {
  dialog: DialogView;
  onClose: () => void;
}) => (
  <div className="bg-ink-faint absolute inset-0 z-20 flex items-center justify-center">
    <div className="bg-panel p-4">
      <p>ダイアログ: {dialog.type}（フェーズ7で実装）</p>
      <button onClick={onClose} type="button">
        閉じる
      </button>
    </div>
  </div>
);
