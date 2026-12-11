import type { IssueRow as IssueRowView } from "../../shared/core";
import { TitleLink } from "../../shared/ui/title-link";
import { ItemGlyph, RowSymbol } from "./item-glyph";
import { ItemMetaLine } from "./item-meta-line";
import { LabelChips } from "./label-chips";

/** An issue row. It has the same visual structure as the PR row (title / repo#number + update time at the right end / labels) */
export const IssueRow = ({ issue }: { issue: IssueRowView }) => (
  <div className="group/row hover:bg-hover flex items-start gap-2.5 px-3.5 py-2 transition-colors duration-150">
    <ItemGlyph tone="text-ink-tertiary">
      <RowSymbol name="smallcircle.filled.circle" />
    </ItemGlyph>
    <div className="flex min-w-0 flex-1 flex-col">
      <TitleLink text={issue.title} url={issue.url} />
      <ItemMetaLine
        number={issue.number}
        repository={issue.repository}
        updatedAt={issue.updatedAt}
        url={issue.url}
      />
      {issue.labels.visible.length > 0 && (
        <div className="mt-1 flex flex-wrap items-center gap-1.5">
          <LabelChips labels={issue.labels} />
        </div>
      )}
    </div>
  </div>
);
