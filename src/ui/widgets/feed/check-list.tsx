import type { CheckState, ChecksView } from "../../shared/core";
import type { CheckRowView } from "../../shared/core/generated/CheckRowView";
import { cx } from "../../shared/ui/cx";
import { openInBrowser } from "../../shared/ui/link-text";
import { MiddleTruncated } from "../../shared/ui/middle-truncated";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { CHECK_STATE } from "./check-state";

/** 行末の「開く」の合図。行にホバーしたときだけ見える */
const OpenMark = () => (
  <span className="text-ink-tertiary flex opacity-0 group-hover/check:opacity-100">
    <SymbolIcon name="arrow.up.right" size={10} weight="semibold" />
  </span>
);

const rowClass =
  "group/check rounded-nested text-ink-secondary flex items-center gap-1.5 px-1.5 py-[3px]";

/** check行。クリックでジョブの結果ページを開く。結果ページを持たないcheckは操作に見せない */
const CheckRow = ({
  check,
  state,
}: {
  check: CheckRowView;
  state: CheckState;
}) => {
  const content = (
    <>
      <span
        className={cx(
          "flex w-3.5 shrink-0 justify-center",
          CHECK_STATE[state].color
        )}
      >
        <SymbolIcon name={CHECK_STATE[state].symbol} size={12} />
      </span>
      <MiddleTruncated className="text-body" text={check.name} />
      <span className="min-w-0 flex-1" />
      {check.url && <OpenMark />}
    </>
  );
  const { url } = check;
  if (!url) {
    return <div className={rowClass}>{content}</div>;
  }
  return (
    <a
      className={cx(rowClass, "hover:bg-hover")}
      href={url}
      onClick={(event) => openInBrowser(event, url)}
      title="ジョブの結果をブラウザで開く"
    >
      {content}
    </a>
  );
};

/**
 * check一覧。展開したPRのcheckの内訳を、要行動順の塊ごとに、状態の見出しを付けて並べる。
 * 左の縦レールが包含を示す（サイドバーのツリーレールと同じ言語）
 */
export const CheckList = ({
  checks,
}: {
  checks: Extract<ChecksView, { type: "expanded" }>;
}) => (
  <div className="pl-[22px]">
    <div className="relative flex flex-col gap-1.5 pl-3.5">
      <span className="bg-separator pointer-events-none absolute inset-y-[3px] left-1.5 w-0.5 rounded-full" />
      {/* 同じ状態の塊は、間に別の状態を挟んで2度出ることがある */}
      {checks.groups.map((group, groupIndex) => (
        <div
          className="flex flex-col gap-0.5"
          key={`${group.state}:${groupIndex}`}
        >
          <div className="text-meta text-ink-secondary px-1.5 font-semibold">
            {CHECK_STATE[group.state].label}
          </div>
          <div>
            {group.checks.map((check, index) => (
              <CheckRow
                check={check}
                key={`${check.name}:${index}`}
                state={group.state}
              />
            ))}
          </div>
        </div>
      ))}
      {checks.more && (
        <a
          className={cx(rowClass, "hover:bg-hover")}
          href={checks.more.url}
          onClick={(event) => {
            if (checks.more) {
              openInBrowser(event, checks.more.url);
            }
          }}
        >
          <span className="w-3.5 shrink-0" />
          <span className="text-body">
            残り{checks.more.count}件をGitHubで表示
          </span>
          <span className="min-w-0 flex-1" />
          <OpenMark />
        </a>
      )}
    </div>
  </div>
);
