import type { ActivityDetail } from "../../shared/core/generated/ActivityDetail";
import type { ActivityKind } from "../../shared/core/generated/ActivityKind";
import type { Messages } from "../../shared/i18n";

interface KindStyle {
  symbol: string;
  /** アイコンとラベルの色。行動が必要なイベントだけ彩色する */
  tone: string;
  /** タイムラインノードの不透明な背景色 */
  nodeBg: string;
}

/** 種別ごとのアイコンと色。ラベルはカタログ(`activity.eventKinds`) */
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

/** ラベルの右に添える補足。誰が・何件 */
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
