import type { ActivityRow as ActivityRowView } from "../../shared/core";
import { cx } from "../../shared/ui/cx";
import { firstLine, relativeTime } from "../../shared/ui/format";
import { LinkText } from "../../shared/ui/link-text";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { TitleLink } from "../../shared/ui/title-link";
import { useNow } from "../../shared/ui/use-now";
import { detailText, EVENT_KIND } from "./event-kind";

/**
 * アクティビティ行。左の20pxアイコンノードと右の3層構造で、
 * 「何が起きたか(イベント種別・実行者・時刻)」「どのPRか(タイトル・repo#番号)」「コメント本文」を明確に分ける
 */
export const ActivityRow = ({ row }: { row: ActivityRowView }) => {
  const now = useNow();
  const style = EVENT_KIND[row.kind];
  const detail = detailText(row.detail);
  const repoLabel =
    row.number === null ? row.repository : `${row.repository}#${row.number}`;

  return (
    <div className="group/row rounded-row hover:bg-hover relative -mx-1.5 flex items-start gap-2.5 px-1.5 py-1.5 transition-colors duration-150">
      {/* タイムライン上のアイコンノード。20pxのノードの中心を、1行目(行の高さ16px)の中心に合わせる */}
      <span
        className={cx(
          "relative z-[1] -mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full",
          style.nodeBg,
          style.tone
        )}
      >
        <SymbolIcon name={style.symbol} size={10} weight="semibold" />
      </span>

      {/* 1) イベント種別＋補足＋時刻 / 2) PRタイトル＋repo#番号 / 3) コメント引用枠 */}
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
              {style.label}
            </span>
            {detail && (
              <span className="text-meta text-ink-secondary min-w-0 truncate font-medium tabular-nums">
                {detail}
              </span>
            )}
          </div>
          <span
            className="text-meta text-ink-tertiary shrink-0 whitespace-nowrap tabular-nums"
            data-snap
          >
            {relativeTime(Date.parse(row.occurredAt), now)}
          </span>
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
