import type { SidebarQueryView } from "../../shared/core/generated/SidebarQueryView";
import { useMessages } from "../../shared/i18n";
import { CountBadge } from "../../shared/ui/count-badge";
import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface QueryRowProps {
  query: SidebarQueryView;
  /** Whether it is under a displayed channel. The brightness of the whole group shows "you are here" */
  inDisplayedChannel: boolean;
  onJump: () => void;
  onEdit: () => void;
}

/**
 * A query row. A click jumps to that query in the feed.
 * The right end lines up with the collapsed channel row, shows a count badge, and on hover is replaced by settings (⚙).
 * Hover is shown not with a background but by thickening the channel's vertical line, to the left of the row, by the height of that row
 */
export const QueryRow = ({
  query,
  inDisplayedChannel,
  onJump,
  onEdit,
}: QueryRowProps) => {
  const messages = useMessages();
  const t = messages.sidebar;
  return (
    <div className="group/row rounded-control relative flex items-center gap-2 py-[5.5px] pr-2.5 pl-2">
      {/*
      The vertical line (1px) is the left rule of the parent query list, and sits 7px left of this row's left edge.
      A 3px line is overlaid on the center of the rule
    */}
      <span
        aria-hidden="true"
        className="group-hover/row:bg-ink-tertiary pointer-events-none absolute inset-y-0 -left-2 w-[3px] rounded-full transition-colors duration-150"
      />
      {/* The jump button that covers the whole row. Nested buttons cannot be made, so the settings button is layered in front of it */}
      <button
        aria-label={t.goToQuery(query.name)}
        className="rounded-control absolute inset-0"
        onClick={onJump}
        type="button"
      />
      <span
        className={cx(
          "text-body min-w-0 flex-1 truncate",
          inDisplayedChannel ? "text-ink" : "text-ink-secondary"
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
