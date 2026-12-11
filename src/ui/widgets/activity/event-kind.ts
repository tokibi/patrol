import type { ActivityDetail } from "../../shared/core/generated/ActivityDetail";
import type { ActivityKind } from "../../shared/core/generated/ActivityKind";
import type { Messages } from "../../shared/i18n";

interface KindStyle {
  symbol: string;
  /** The color of the icon and label. Only events that need action are colored */
  tone: string;
  /** The opaque background color of the timeline node */
  nodeBg: string;
}

/** The icon and color for each kind. The labels are in the catalog (`activity.eventKinds`) */
export const EVENT_KIND: Record<ActivityKind, KindStyle> = {
  newMatch: {
    symbol: "plus",
    tone: "text-ink-secondary",
    nodeBg: "bg-node-neutral",
  },
  ciFailed: {
    symbol: "xmark",
    tone: "text-critical",
    nodeBg: "bg-node-critical",
  },
  ciRecovered: {
    symbol: "checkmark",
    tone: "text-ink-secondary",
    nodeBg: "bg-node-neutral",
  },
  reviewApproved: {
    symbol: "checkmark",
    tone: "text-positive",
    nodeBg: "bg-node-positive",
  },
  changesRequested: {
    symbol: "exclamationmark.bubble",
    tone: "text-caution",
    nodeBg: "bg-node-caution",
  },
  newComment: {
    symbol: "bubble.left",
    tone: "text-ink-secondary",
    nodeBg: "bg-node-neutral",
  },
};

/** A supplement placed after the label. Who and how many */
export const detailText = (
  detail: ActivityDetail | null,
  t: Messages["activity"]
): string | null => {
  if (!detail) {
    return null;
  }
  return detail.type === "user"
    ? `@${detail.login}`
    : t.failedChecks(Number(detail.count));
};
