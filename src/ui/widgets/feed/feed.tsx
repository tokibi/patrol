import { useEffect, useEffectEvent, useRef } from "react";

import type { FeedView, JumpTarget } from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { QueryGroup } from "./query-group";

interface FeedProps {
  feed: FeedView;
  /** Width (px). The core decides the pane width */
  width: number;
  onToggleQueryCollapsed: (queryId: string) => void;
  onToggleChecks: (prId: string) => void;
  onEditQuery: (queryId: string) => void;
  /** Finished scrolling to the jump target */
  onJumpHandled: () => void;
}

/** The time (ms) to wait for the scroll to land. After landing, it corrects the offset caused by the surrounding layout settling */
const SETTLE_MS = 350;

/** The marker of the jump target element. Corresponds to `data-jump` of QueryGroup */
const jumpKey = (target: JumpTarget) => `query:${target.queryId}`;

/** The position where the jump target comes to the top edge of the scroll area */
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
 * Scrolls to the jump target. First it moves close with an animation, and after landing it moves to the exact position again,
 * then reports that it finished (the core then clears the jump target). It reports even when there is no jump target
 */
const useJump = (
  scroller: React.RefObject<HTMLDivElement | null>,
  target: JumpTarget | null,
  onHandled: () => void
) => {
  const key = target ? jumpKey(target) : null;
  // onHandled is only called, and it does not rerun when it changes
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
 * The feed column. Lays out all queries under the selected channel as independent query cards in a single scroll.
 * The parent panel draws the channel header across the feed and the activity
 */
export const Feed = ({
  feed,
  width,
  onToggleQueryCollapsed,
  onToggleChecks,
  onEditQuery,
  onJumpHandled,
}: FeedProps) => {
  const t = useMessages().feed;
  const scroller = useRef<HTMLDivElement>(null);
  useJump(scroller, feed.jumpTarget, onJumpHandled);
  const { body } = feed;
  return (
    <section className="flex min-h-0 min-w-0 flex-1 flex-col" style={{ width }}>
      <ScrollArea ref={scroller}>
        <div className="flex flex-col gap-3 p-3">
          {body.type === "empty" ? (
            <div className="text-meta text-ink-tertiary py-10 text-center">
              {t[body.reason]}
            </div>
          ) : (
            body.groups.map((group) => (
              <QueryGroup
                group={group}
                key={group.id}
                onEditQuery={onEditQuery}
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
