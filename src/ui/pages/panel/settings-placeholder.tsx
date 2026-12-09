/** 設定画面の仮の表示。本体はフェーズ7で作る。画面を閉じる操作だけを置いて、パネルを使えるようにしておく */
export const SettingsPlaceholder = ({ onClose }: { onClose: () => void }) => (
  <div className="p-4">
    <p>設定（フェーズ7で実装）</p>
    <button onClick={onClose} type="button">
      監視画面に戻る
    </button>
  </div>
);
