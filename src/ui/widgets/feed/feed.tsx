import { useEffect, useEffectEvent, useRef } from "react";

import type { FeedView, JumpTarget } from "../../shared/core";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { QueryGroup } from "./query-group";

interface FeedProps {
  feed: FeedView;
  /** 幅(px)。ペイン幅はコアが決める */
  width: number;
  onToggleQueryCollapsed: (queryId: string) => void;
  onJumpToFirstFailure: (queryId: string) => void;
  onToggleChecks: (prId: string) => void;
  onEditQuery: (queryId: string) => void;
  /** ジャンプ先へスクロールし終えた */
  onJumpHandled: () => void;
}

const EMPTY_TEXT = {
  noChannels: "チャンネルがありません（サイドバー上部の + で追加できます）",
  noQueries: "クエリがありません（チャンネル行の + で追加できます）",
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
    scroller.scrollTop -
    12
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
 * フィード列。選択中チャンネル配下の全クエリを、それぞれ独立したクエリカードとして単一スクロールで並べる。
 * チャンネル見出しは親のパネルがフィードとアクティビティを横断して描画する
 */
export const Feed = ({
  feed,
  width,
  onToggleQueryCollapsed,
  onJumpToFirstFailure,
  onToggleChecks,
  onEditQuery,
  onJumpHandled,
}: FeedProps) => {
  const scroller = useRef<HTMLDivElement>(null);
  useJump(scroller, feed.jumpTarget, onJumpHandled);
  const { body } = feed;
  return (
    <section className="flex min-h-0 min-w-0 flex-1 flex-col" style={{ width }}>
      <ScrollArea ref={scroller}>
        <div className="flex flex-col gap-3 p-3">
          {body.type === "empty" ? (
            <div className="text-meta text-ink-tertiary py-10 text-center">
              {EMPTY_TEXT[body.reason]}
            </div>
          ) : (
            body.groups.map((group) => (
              <QueryGroup
                group={group}
                key={group.id}
                onEditQuery={onEditQuery}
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
