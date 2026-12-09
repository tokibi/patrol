import type { Action, HostView } from "../../shared/core";
import { FormRow } from "../../shared/ui/form";
import { PopupButton } from "../../shared/ui/popup-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

/** ポーリング間隔の文言。選択肢にない値(設定ファイルから来たもの)も、そのまま出す */
const intervalLabel = (seconds: number) =>
  seconds >= 60 && seconds % 60 === 0 ? `${seconds / 60}分` : `${seconds}秒`;

interface HostRowsProps {
  host: HostView;
  /** カードの中での順番。ポップアップを含む行の高さが、格子の上で交互になる */
  index: number;
  pollIntervalChoices: number[];
  onAction: (action: Action) => void;
}

/**
 * ホスト1つ分の行。ホスト名のサブ見出し(semibold)と、字下げした設定行で、カードの中にまとまりを作る
 */
export const HostRows = ({
  host,
  index,
  pollIntervalChoices,
  onAction,
}: HostRowsProps) => (
  <>
    <FormRow>
      <span className="font-semibold">{host.hostname}</span>
      {host.isDefault && (
        <span className="text-caption text-ink-tertiary">デフォルト</span>
      )}
      <span className="min-w-0 flex-1" />
      {!host.isDefault && (
        <button
          aria-label={`${host.hostname}を削除`}
          className="text-ink-secondary flex"
          onClick={() => onAction({ type: "removeHost", hostId: host.id })}
          title="このホストを削除(参照中のクエリはエラー表示になります)"
          type="button"
        >
          <SymbolIcon name="trash" size={12} />
        </button>
      )}
    </FormRow>
    {/* 37.5ptの行は、画素の格子の上で38、37、38と並ぶ */}
    <FormRow indent label="ポーリング間隔" minHeight={index % 2 ? 37 : 38}>
      <PopupButton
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
    </FormRow>
  </>
);
