import type { SidebarQueryView } from "../../shared/core/generated/SidebarQueryView";
import { useMessages } from "../../shared/i18n";
import { CountBadge } from "../../shared/ui/count-badge";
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
 * 右端は折り畳み時のチャンネル行と揃え、件数のバッジを表示し、ホバーで設定（⚙）に替わる。
 * ホバーは背景ではなく、行の左にあるチャンネルの縦線を、その行の高さだけ太くして示す
 */
export const QueryRow = ({
  query,
  inSelectedChannel,
  onJump,
  onEdit,
}: QueryRowProps) => {
  const messages = useMessages();
  const t = messages.sidebar;
  return (
    <div className="group/row rounded-control relative flex items-center gap-2 py-[5.5px] pr-2.5 pl-2">
      {/*
      縦線(1px)は親のクエリ一覧の左の罫線で、この行の左端から7px左にある。
      3pxの線を罫線の中心に重ねる
    */}
      <span
        aria-hidden="true"
        className="group-hover/row:bg-ink-tertiary pointer-events-none absolute inset-y-0 -left-2 w-[3px] rounded-full transition-colors duration-150"
      />
      {/* 行全体を覆うジャンプのボタン。入れ子のボタンは作れないので、設定のボタンはこの手前に重ねる */}
      <button
        aria-label={t.goToQuery(query.name)}
        className="rounded-control absolute inset-0"
        onClick={onJump}
        type="button"
      />
      <span
        className={cx(
          "text-body min-w-0 flex-1 truncate",
          inSelectedChannel ? "text-ink" : "text-ink-secondary"
        )}
        title={query.name}
      >
        {query.name}
      </span>
      {query.hostIssue && (
        <span
          className="text-ink-tertiary relative flex shrink-0 group-hover/row:hidden"
          title={messages.hostError[query.hostIssue]}
        >
          <SymbolIcon name="exclamationmark.triangle" size={10} />
        </span>
      )}
      {query.count > 0 && (
        <CountBadge
          className="shrink-0 group-hover/row:hidden"
          count={query.count}
        />
      )}
      <button
        aria-label={t.querySettings}
        className="text-ink-tertiary hover:text-ink relative hidden items-center justify-center group-hover/row:flex"
        onClick={onEdit}
        title={t.querySettings}
        type="button"
      >
        <SymbolIcon name="gearshape" size={12} />
      </button>
    </div>
  );
};
