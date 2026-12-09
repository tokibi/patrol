import type { IssueRow as IssueRowView } from "../../shared/core";
import { relativeTime } from "../../shared/ui/format";
import { LinkText } from "../../shared/ui/link-text";
import { TitleLink } from "../../shared/ui/title-link";
import { useNow } from "../../shared/ui/use-now";
import { ItemGlyph, RowSymbol } from "./item-glyph";
import { LabelChips } from "./label-chips";

/** Issue行。PR行と同じ視線構造（タイトル / repo#番号＋右端更新時刻 / ラベル） */
export const IssueRow = ({ issue }: { issue: IssueRowView }) => {
  const now = useNow();
  return (
    <div
      className="group/row hover:bg-hover flex items-start gap-2.5 px-3.5 py-2.5 transition-colors duration-150"
      data-jump={`item:${issue.id}`}
    >
      <ItemGlyph tone="text-ink-tertiary">
        <RowSymbol name="smallcircle.filled.circle" />
      </ItemGlyph>
      <div className="flex min-w-0 flex-1 flex-col">
        <TitleLink text={issue.title} url={issue.url} />
        <div className="mt-1 flex min-w-0 items-center justify-between gap-3">
          <LinkText
            className="text-meta text-ink-tertiary hover:text-ink min-w-0 truncate"
            url={issue.url}
          >
            <span data-snap>{`${issue.repository}#${issue.number}`}</span>
          </LinkText>
          <span
            className="text-micro text-ink-tertiary shrink-0 whitespace-nowrap tabular-nums"
            data-snap
          >
            {relativeTime(Date.parse(issue.updatedAt), now)}
          </span>
        </div>
        {issue.labels.visible.length > 0 && (
          <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
            <LabelChips labels={issue.labels} />
          </div>
        )}
      </div>
    </div>
  );
};
