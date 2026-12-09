import type {
  CiGlyph,
  PullRequestRow as PullRequestRowView,
} from "../../shared/core";
import { HoverRow } from "../../shared/ui/hover-row";
import { LinkText } from "../../shared/ui/link-text";
import { TitleLink } from "../../shared/ui/title-link";
import { CheckList } from "./check-list";
import { CheckSummary } from "./check-summary";
import { ItemGlyph, RowSymbol } from "./item-glyph";
import { LabelChips } from "./label-chips";
import { ReviewerStack } from "./reviewer-stack";

/** 行頭のCI状態。彩色は失敗だけで、成功と保留はグレーに沈める（色は行動が必要なものにだけ灯る） */
const CI_GLYPH: Record<CiGlyph, { symbol: string; tone: string }> = {
  failure: { symbol: "xmark.circle.fill", tone: "text-critical" },
  success: { symbol: "checkmark.circle", tone: "text-ink-secondary" },
  pending: { symbol: "circle.dotted", tone: "text-ink-secondary" },
  // 空白ではグリフ列が欠けて、行の頭が揃わない
  notRun: { symbol: "circle", tone: "text-ink-tertiary" },
};

interface PullRequestRowProps {
  pr: PullRequestRowView;
  onToggleChecks: (prId: string) => void;
}

/**
 * PR行。checkを持つPRは、行の見出し（記号と2行の本文）のクリックがcheck一覧の展開の入口になる。
 * 行ホバー中は、CI状態の記号が開閉のシェブロンに替わる。
 * 本文の1行目はタイトルとレビュワー、2行目はリポジトリ#番号・Draft・ラベルとcheckサマリ
 */
export const PullRequestRow = ({ pr, onToggleChecks }: PullRequestRowProps) => {
  const hasChecks = pr.checks.type !== "none";
  const glyph = CI_GLYPH[pr.ciGlyph];
  return (
    <HoverRow jumpKey={`item:${pr.id}`}>
      <div className="flex flex-col gap-1">
        <div className="relative flex items-start gap-2.5">
          {/* 見出し全体を覆う展開のボタン。リンクはこの手前に重ねるので、リンクのクリックでは展開しない */}
          {hasChecks && (
            <button
              aria-expanded={pr.checks.type === "expanded"}
              aria-label="checkの一覧を開閉"
              className="absolute inset-0"
              onClick={() => onToggleChecks(pr.id)}
              type="button"
            />
          )}
          <ItemGlyph tone={glyph.tone}>
            {hasChecks ? (
              <>
                <span className="group-hover/row:hidden">
                  <RowSymbol name={glyph.symbol} />
                </span>
                <span className="text-ink-secondary hidden group-hover/row:block">
                  <RowSymbol
                    name={
                      pr.checks.type === "expanded"
                        ? "chevron.down"
                        : "chevron.right"
                    }
                  />
                </span>
              </>
            ) : (
              <RowSymbol name={glyph.symbol} />
            )}
          </ItemGlyph>
          <div className="flex min-w-0 flex-1 flex-col gap-[3px]">
            <div className="flex items-start gap-2.5">
              <TitleLink dimmed={pr.isDraft} text={pr.title} url={pr.url} />
              <span className="min-w-0 flex-1" />
              {pr.reviewers.visible.length > 0 && (
                <ReviewerStack reviewers={pr.reviewers} />
              )}
            </div>
            <div className="flex min-w-0 items-center gap-2">
              <LinkText
                className="text-meta text-ink-secondary relative whitespace-nowrap"
                url={pr.url}
              >
                <span data-snap>{`${pr.repository}#${pr.number}`}</span>
              </LinkText>
              {pr.isDraft && (
                <span className="text-meta text-ink-secondary">Draft</span>
              )}
              <LabelChips labels={pr.labels} />
              <span className="min-w-1.5 flex-1" />
              {pr.checkSummary.length > 0 && (
                <CheckSummary segments={pr.checkSummary} />
              )}
            </div>
          </div>
        </div>
        {pr.checks.type === "expanded" && <CheckList checks={pr.checks} />}
      </div>
    </HoverRow>
  );
};
