import type { Action, HostView } from "../../shared/core";
import { FormRow } from "../../shared/ui/form";
import { PopupButton } from "../../shared/ui/popup-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

/** ポーリング間隔の文言。選択肢にない値(設定ファイルから来たもの)も、そのまま出す */
const intervalLabel = (seconds: number) =>
  seconds >= 60 && seconds % 60 === 0 ? `${seconds / 60}分` : `${seconds}秒`;

interface HostRowsProps {
  host: HostView;
  pollIntervalChoices: number[];
  onAction: (action: Action) => void;
}

/**
 * ホスト1つ分の行。左にアイコンとホスト名、右に控えめな「ポーリング間隔」ラベル・プルダウン・削除ボタンを並べる。
 * 既定ホストには削除ボタン分の空き幅を確保し、全ホストのプルダウンを縦に揃える
 */
export const HostRows = ({
  host,
  pollIntervalChoices,
  onAction,
}: HostRowsProps) => (
  <FormRow>
    <div className="flex min-w-0 flex-1 items-center gap-2.5">
      <span className="bg-panel border-separator text-ink-secondary rounded-control flex size-7 shrink-0 items-center justify-center border">
        <SymbolIcon name="globe" size={13} />
      </span>
      <div className="flex min-w-0 items-center gap-2">
        <span className="text-body text-ink truncate font-semibold">
          {host.hostname}
        </span>
        {host.isDefault && (
          <span className="bg-chip text-ink-tertiary text-caption rounded-nested shrink-0 px-1.5 py-px font-medium">
            デフォルト
          </span>
        )}
      </div>
    </div>
    <div className="flex shrink-0 items-center gap-2">
      <span className="text-micro text-ink-tertiary whitespace-nowrap">
        ポーリング間隔
      </span>
      <PopupButton
        bordered
        fallbackLabel={intervalLabel(host.pollInterval)}
        label={`${host.hostname}のポーリング間隔`}
        onChange={(seconds) =>
          onAction({ type: "setHostPollInterval", hostId: host.id, seconds })
        }
        options={pollIntervalChoices.map((seconds) => ({
          value: seconds,
          label: intervalLabel(seconds),
        }))}
        value={host.pollInterval}
      />
      {host.isDefault ? (
        <span aria-hidden="true" className="size-7 shrink-0" />
      ) : (
        <button
          aria-label={`${host.hostname}を削除`}
          className="text-ink-tertiary hover:bg-notice-critical-badge hover:text-critical rounded-control flex size-7 shrink-0 items-center justify-center transition-colors duration-150"
          onClick={() => onAction({ type: "removeHost", hostId: host.id })}
          title="このホストを削除（参照中のクエリはエラー表示になります）"
          type="button"
        >
          <SymbolIcon name="trash" size={13} />
        </button>
      )}
    </div>
  </FormRow>
);
