import type { ActivityRow as ActivityRowView } from "../../shared/core";
import { useLocale, useMessages } from "../../shared/i18n";
import { cx } from "../../shared/ui/cx";
import { firstLine, relativeTime } from "../../shared/ui/format";
import { LinkText } from "../../shared/ui/link-text";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { TitleLink } from "../../shared/ui/title-link";
import { useNow } from "../../shared/ui/use-now";
import { detailText, EVENT_KIND } from "./event-kind";

interface ActivityRowProps {
  row: ActivityRowView;
  /** Archives this row. Not passed for rows that cannot be archived (rows in the archived tab) */
  onArchive?: () => void;
}

/**
 * An activity row. A 20px icon node on the left and a three-layer structure on the right
 * clearly separate "what happened (event kind, actor, time)", "which PR (title, repo#number)" and "the comment body".
 * Hover is shown not with a background but by thickening the timeline's vertical line for this row.
 * The archive button appears in the time position only while hovering or while focus is inside the row
 */
export const ActivityRow = ({ row, onArchive }: ActivityRowProps) => {
  const now = useNow();
  const locale = useLocale();
  const t = useMessages().activity;
  const style = EVENT_KIND[row.kind];
  const detail = detailText(row.detail, t);
  const repoLabel =
    row.number === null ? row.repository : `${row.repository}#${row.number}`;

  return (
    <div className="group/row relative -mx-1.5 flex items-start gap-2.5 px-1.5 py-1.5">
      {/*
        The timeline's vertical line (1px) is centered 10px from the left of the parent list, and this row starts 6px left of the list.
        A 3px line is overlaid on the same center, and its length matches the content on the right (excluding the 6px vertical padding). The top end is hidden by the node
      */}
      <span
        aria-hidden="true"
        className="group-hover/row:bg-ink-tertiary pointer-events-none absolute top-1.5 bottom-1.5 left-[14.5px] w-[3px] rounded-full transition-colors duration-150"
      />
      {/* The icon node on the timeline. Aligns the center of the 20px node with the center of the first line (line height 16px) */}
      <span
        className={cx(
          "relative z-[1] -mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full",
          style.nodeBg,
          style.tone
        )}
      >
        <SymbolIcon name={style.symbol} size={10} weight="semibold" />
      </span>

      {/* 1) event kind + supplement + time / 2) PR title + repo#number / 3) comment quote box */}
      <div className="min-w-0 flex-1">
        <div className="flex items-baseline justify-between gap-2">
          <div className="flex min-w-0 items-baseline gap-1.5">
            <span
              className={cx(
                "text-meta shrink-0 font-semibold whitespace-nowrap",
                style.tone
              )}
              data-snap
            >
              {t.eventKinds[row.kind]}
            </span>
            {detail && (
              <span className="text-meta text-ink-secondary min-w-0 truncate font-medium tabular-nums">
                {detail}
              </span>
            )}
          </div>
          <span
            className={cx(
              "text-meta text-ink-tertiary shrink-0 whitespace-nowrap tabular-nums",
              onArchive &&
                "group-focus-within/row:hidden group-hover/row:hidden"
            )}
            data-snap
          >
            {relativeTime(Date.parse(row.occurredAt), now, locale)}
          </span>
          {onArchive && (
            <button
              aria-label={t.archive}
              className="text-ink-tertiary hover:text-ink hidden h-4 shrink-0 items-center self-center px-0.5 transition-colors duration-150 group-focus-within/row:flex group-hover/row:flex"
              onClick={onArchive}
              title={t.archive}
              type="button"
            >
              <SymbolIcon name="archivebox" size={12} />
            </button>
          )}
        </div>

        <div className="mt-0.5">
          <TitleLink text={row.title} url={row.url} />
        </div>
        <div className="mt-0.5 flex">
          <LinkText
            className="text-meta text-ink-secondary hover:text-ink truncate tabular-nums"
            url={row.url}
          >
            {repoLabel}
          </LinkText>
        </div>

        {row.commentExcerpt && (
          <div className="bg-tint border-separator border-l-border text-meta text-ink-secondary rounded-control mt-1 line-clamp-2 border border-l-2 px-2.5 py-1">
            {firstLine(row.commentExcerpt)}
          </div>
        )}
      </div>
    </div>
  );
};
