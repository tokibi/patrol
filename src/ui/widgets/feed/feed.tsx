import { useEffect, useEffectEvent, useRef } from "react";

import type { FeedView, JumpTarget } from "../../shared/core";
import { IconButton } from "../../shared/ui/icon-button";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { QueryGroup } from "./query-group";

interface FeedProps {
  feed: FeedView;
  /** 幅(px)。ペイン幅はコアが決める */
  width: number;
  onToggleActivity: () => void;
  onToggleQueryCollapsed: (queryId: string) => void;
  onJumpToFirstFailure: (queryId: string) => void;
  onToggleChecks: (prId: string) => void;
  /** ジャンプ先へスクロールし終えた */
  onJumpHandled: () => void;
}

const EMPTY_TEXT = {
  noChannels: "チャンネルがありません(サイドバー上部の+で追加できます)",
  noQueries: "クエリがありません(チャンネル行の+で追加できます)",
} as const;

/** スクロールの着地を待つ時間(ms)。着地後に、周辺のレイアウトが確定してずれた分を直す */
const SETTLE_MS = 350;

/** ジャンプ先の要素の目印。QueryGroup と各行の `data-jump` に対応する */
const jumpKey = (target: JumpTarget) =>
  target.type === "query" ? `query:${target.queryId}` : `item:${target.itemId}`;

/** ジャンプ先が、スクロール領域の上端に来る位置 */
const scrollTopFor = (scroller: HTMLElement, key: string): number | null => {
  const element = scroller.querySelector(`[data-jump="${CSS.escape(key)}"]`);
  if (!element) {
    return null;
  }
  return (
    element.getBoundingClientRect().top -
    scroller.getBoundingClientRect().top +
    scroller.scrollTop
  );
};

/**
 * ジャンプ先へスクロールする。まずアニメーションで寄せ、着地後にもう一度正確な位置へ寄せてから、
 * 終わったことを知らせる（コアはそれでジャンプ先を消す）。ジャンプ先がなくても知らせる
 */
const useJump = (
  scroller: React.RefObject<HTMLDivElement | null>,
  target: JumpTarget | null,
  onHandled: () => void
) => {
  const key = target ? jumpKey(target) : null;
  // onHandled は呼ぶだけで、変わっても走り直さない
  const handled = useEffectEvent(onHandled);
  useEffect(() => {
    const element = scroller.current;
    if (!(key && element)) {
      return;
    }
    const top = scrollTopFor(element, key);
    if (top !== null) {
      element.scrollTo({ top, behavior: "smooth" });
    }
    const timer = setTimeout(() => {
      const settled = scrollTopFor(element, key);
      if (settled !== null) {
        element.scrollTo({ top: settled });
      }
      handled();
    }, SETTLE_MS);
    return () => clearTimeout(timer);
  }, [key, scroller]);
};

/**
 * フィード列。固定のチャンネル見出し（アイコン・名前・件数。アクティビティを隠しているときだけ開閉ボタン）と、
 * 選択中チャンネル配下の全クエリの結果を単一スクロールで並べる本体
 */
export const Feed = ({
  feed,
  width,
  onToggleActivity,
  onToggleQueryCollapsed,
  onJumpToFirstFailure,
  onToggleChecks,
  onJumpHandled,
}: FeedProps) => {
  const scroller = useRef<HTMLDivElement>(null);
  useJump(scroller, feed.jumpTarget, onJumpHandled);
  const { header, body } = feed;
  return (
    <section className="flex min-h-0 shrink-0 flex-col" style={{ width }}>
      <div className="flex h-[38px] shrink-0 items-center gap-1.5 px-3.5">
        <span className="text-ink-secondary flex">
          <SymbolIcon name={header.channel?.symbol ?? "tray.full"} size={13} />
        </span>
        <span
          className="text-title text-ink min-w-0 overflow-hidden font-semibold text-ellipsis whitespace-nowrap"
          data-snap
        >
          {header.channel?.name ?? "—"}
        </span>
        <span
          className="text-meta text-ink-tertiary whitespace-nowrap tabular-nums"
          data-snap
        >
          {header.queryCount}クエリ · {header.itemCount}件
        </span>
        <span className="min-w-1 flex-1" />
        {header.showsActivityToggle && (
          <IconButton
            box={22}
            onClick={onToggleActivity}
            symbol="list.bullet.rectangle"
            symbolSize={13}
            title="アクティビティを表示"
            tone="raised"
          />
        )}
      </div>
      <ScrollArea ref={scroller}>
        <div className="px-1.5 pb-3">
          {body.type === "empty" ? (
            <div className="text-meta text-ink-tertiary p-3">
              {EMPTY_TEXT[body.reason]}
            </div>
          ) : (
            body.groups.map((group) => (
              <QueryGroup
                group={group}
                key={group.id}
                onJumpToFirstFailure={onJumpToFirstFailure}
                onToggleChecks={onToggleChecks}
                onToggleCollapsed={onToggleQueryCollapsed}
              />
            ))
          )}
        </div>
      </ScrollArea>
    </section>
  );
};
