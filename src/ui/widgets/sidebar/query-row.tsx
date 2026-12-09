import type { SidebarQueryView } from "../../shared/core/generated/SidebarQueryView";
import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface QueryRowProps {
  query: SidebarQueryView;
  /** 選択中チャンネルの配下か。グループ全体の明暗で「今ここ」を示す */
  inSelectedChannel: boolean;
  onJump: () => void;
  onEdit: () => void;
}

/**
 * クエリ行。クリックでフィードの該当クエリグループへジャンプする。ホバーで件数が設定（⚙）に替わる。
 * 取得元ホストに障害があれば、控えめなアイコンを出す（行動できない継続状態なので灯さず、詳細はホバーで示す）
 */
export const QueryRow = ({
  query,
  inSelectedChannel,
  onJump,
  onEdit,
}: QueryRowProps) => (
  <div className="group/row rounded-row hover:bg-hover relative flex items-center gap-1.5 px-2 py-1.5">
    {/* 行全体を覆うジャンプのボタン。入れ子のボタンは作れないので、設定のボタンはこの手前に重ねる */}
    <button
      aria-label={`${query.name}へ移動`}
      className="rounded-row absolute inset-0"
      onClick={onJump}
      type="button"
    />
    <span
      className={cx(
        "text-title min-w-0 overflow-hidden text-ellipsis whitespace-nowrap",
        inSelectedChannel ? "text-ink" : "text-ink-secondary"
      )}
      title={query.name}
    >
      {query.name}
    </span>
    {query.hostIssueMessage && (
      <span className="text-ink-tertiary flex" title={query.hostIssueMessage}>
        <SymbolIcon name="exclamationmark.triangle" size={10} />
      </span>
    )}
    <span className="min-w-1 flex-1" />
    <button
      aria-label="クエリ設定"
      className="text-ink-secondary relative hidden items-center justify-center group-hover/row:flex"
      onClick={onEdit}
      title="クエリ設定"
      type="button"
    >
      <SymbolIcon name="gearshape" size={12} />
    </button>
    {query.count > 0 && (
      <span
        className="text-meta text-ink-tertiary font-medium tabular-nums group-hover/row:hidden"
        data-snap
      >
        {query.count}
      </span>
    )}
  </div>
);
