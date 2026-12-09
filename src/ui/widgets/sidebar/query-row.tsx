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
 * クエリ行。クリックでフィードの該当クエリへジャンプする。
 * 右端は折り畳み時のチャンネル行と揃え、失敗ありの赤丸＋控えめな件数を表示し、ホバーで設定（⚙）に替わる
 */
export const QueryRow = ({
  query,
  inSelectedChannel,
  onJump,
  onEdit,
}: QueryRowProps) => (
  <div className="group/row rounded-control hover:bg-hover relative flex items-center gap-2 py-[5.5px] pr-2.5 pl-2 transition-colors duration-150">
    {/* 行全体を覆うジャンプのボタン。入れ子のボタンは作れないので、設定のボタンはこの手前に重ねる */}
    <button
      aria-label={`${query.name}へ移動`}
      className="rounded-control absolute inset-0"
      onClick={onJump}
      type="button"
    />
    <span
      className={cx(
        "text-meta min-w-0 flex-1 truncate",
        inSelectedChannel ? "text-ink" : "text-ink-secondary"
      )}
      title={query.name}
    >
      {query.name}
    </span>
    {query.hostIssueMessage && (
      <span
        className="text-ink-tertiary relative flex shrink-0 group-hover/row:hidden"
        title={query.hostIssueMessage}
      >
        <SymbolIcon name="exclamationmark.triangle" size={10} />
      </span>
    )}
    {(query.count > 0 || query.hasFailure) && (
      <span className="inline-flex shrink-0 items-center gap-1.5 group-hover/row:hidden">
        {query.hasFailure && (
          <span
            className="bg-critical size-[5.5px] shrink-0 rounded-full"
            title="チェック失敗あり"
          />
        )}
        {query.count > 0 && (
          <span className="text-micro text-ink-tertiary tabular-nums" data-snap>
            {query.count}
          </span>
        )}
      </span>
    )}
    <button
      aria-label="クエリ設定"
      className="text-ink-tertiary hover:text-ink relative hidden items-center justify-center group-hover/row:flex"
      onClick={onEdit}
      title="クエリ設定"
      type="button"
    >
      <SymbolIcon name="gearshape" size={12} />
    </button>
  </div>
);
