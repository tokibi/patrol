import type { IssueRow as IssueRowView } from "../../shared/core";
import { HoverRow } from "../../shared/ui/hover-row";
import { LinkText } from "../../shared/ui/link-text";
import { TitleLink } from "../../shared/ui/title-link";
import { ItemGlyph, RowSymbol } from "./item-glyph";
import { LabelChips } from "./label-chips";

/** issue行。PR行と同じ2行構成（タイトル / リポジトリ#番号とラベル） */
export const IssueRow = ({ issue }: { issue: IssueRowView }) => (
  <HoverRow jumpKey={`item:${issue.id}`}>
    <div className="flex items-start gap-2.5">
      <ItemGlyph tone="text-ink-secondary">
        <RowSymbol name="smallcircle.filled.circle" />
      </ItemGlyph>
      <div className="flex min-w-0 flex-1 flex-col gap-[3px]">
        <TitleLink text={issue.title} url={issue.url} />
        <div className="flex min-w-0 items-center gap-2">
          <LinkText
            className="text-meta text-ink-secondary whitespace-nowrap"
            url={issue.url}
          >
            <span data-snap>{`${issue.repository}#${issue.number}`}</span>
          </LinkText>
          <LabelChips labels={issue.labels} />
        </div>
      </div>
    </div>
  </HoverRow>
);
