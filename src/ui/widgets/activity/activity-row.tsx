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
  /** この行をアーカイブする。アーカイブできない行(アーカイブ済みのタブ)では渡さない */
  onArchive?: () => void;
}

/**
 * アクティビティ行。左の20pxアイコンノードと右の3層構造で、
 * 「何が起きたか(イベント種別・実行者・時刻)」「どのPRか(タイトル・repo#番号)」「コメント本文」を明確に分ける。
 * ホバーは背景ではなく、タイムラインの縦線をこの行の分だけ太くして示す。
 * アーカイブのボタンは、ホバー中とフォーカスが行の中にある間だけ、時刻の位置に出す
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
        タイムラインの縦線(1px)は親の一覧の左から10pxが中心で、この行は一覧より6px左から始まる。
        3pxの線を同じ中心に重ね、長さは右の中身(上下の余白6pxを除いた部分)に揃える。上の端はノードに隠れる
      */}
      <span
        aria-hidden="true"
        className="group-hover/row:bg-ink-tertiary pointer-events-none absolute top-1.5 bottom-1.5 left-[14.5px] w-[3px] rounded-full transition-colors duration-150"
      />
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
