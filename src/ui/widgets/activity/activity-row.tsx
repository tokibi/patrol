import type { ActivityRow as ActivityRowView } from "../../shared/core";
import { firstLine, relativeTime } from "../../shared/ui/format";
import { HoverRow } from "../../shared/ui/hover-row";
import { LinkText } from "../../shared/ui/link-text";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { TitleLink } from "../../shared/ui/title-link";
import { useNow } from "../../shared/ui/use-now";
import { detailText, EVENT_KIND, lineMetrics } from "./event-kind";

/**
 * アクティビティ行。イベント1件で、1行目に記号・種別ラベル・補足・相対時刻、その下にタイトル・コメントの抜粋・リポジトリ#番号を並べる。
 * タイトルとリポジトリ#番号のクリックで、該当のPR・issueをブラウザで開く。クエリ名は出さない
 */
export const ActivityRow = ({ row }: { row: ActivityRowView }) => {
  const now = useNow();
  const style = EVENT_KIND[row.kind];
  const { textTop, height } = lineMetrics(row.kind);
  const detail = detailText(row.detail);
  const repoLabel =
    row.number === null ? row.repository : `${row.repository}#${row.number}`;
  return (
    <HoverRow>
      <div className="flex flex-col gap-[3px]">
        <div className="flex items-start gap-2.5" style={{ height }}>
          <span
            className={`flex w-[18px] shrink-0 justify-center pt-px ${style.tone}`}
          >
            <SymbolIcon name={style.symbol} size={14} />
          </span>
          <span
            className="flex min-w-0 items-baseline gap-1.5"
            style={{ marginTop: textTop }}
          >
            <span
              className="text-meta text-ink-secondary font-medium whitespace-nowrap"
              data-snap
            >
              {style.label}
            </span>
            {detail && (
              <span className="text-meta text-ink-tertiary min-w-0 overflow-hidden text-ellipsis whitespace-nowrap">
                {detail}
              </span>
            )}
          </span>
          <span className="min-w-1.5 flex-1" />
          <span
            className="text-meta text-ink-tertiary shrink-0 whitespace-nowrap"
            data-snap
            style={{ marginTop: textTop }}
          >
            {relativeTime(Date.parse(row.occurredAt), now)}
          </span>
        </div>
        {/* 1行目のテキストと縦に揃えるため、記号の列と間隔のぶん右へ寄せる */}
        <div className="flex flex-col gap-[3px] pl-7">
          <TitleLink text={row.title} url={row.url} />
          {row.commentExcerpt && (
            <div className="text-meta text-ink-tertiary overflow-hidden text-ellipsis whitespace-nowrap">
              {`${row.commentAuthor ? `${row.commentAuthor}: ` : ""}${firstLine(row.commentExcerpt)}`}
            </div>
          )}
          <div className="flex">
            <LinkText
              className="text-meta text-ink-secondary whitespace-nowrap"
              url={row.url}
            >
              {repoLabel}
            </LinkText>
          </div>
        </div>
      </div>
    </HoverRow>
  );
};
