import type { ActivityDetail } from "../../shared/core/generated/ActivityDetail";
import type { ActivityKind } from "../../shared/core/generated/ActivityKind";

interface KindStyle {
  /** 種別ラベル */
  label: string;
  symbol: string;
  /** アイコンとラベルの色。行動が必要なイベントだけ彩色する */
  tone: string;
  /** タイムラインノードの不透明な背景色 */
  nodeBg: string;
}

export const EVENT_KIND: Record<ActivityKind, KindStyle> = {
  newMatch: {
    label: "追加",
    symbol: "plus",
    tone: "text-ink-secondary",
    nodeBg: "bg-node-neutral",
  },
  ciFailed: {
    label: "チェック失敗",
    symbol: "xmark",
    tone: "text-critical",
    nodeBg: "bg-node-critical",
  },
  ciRecovered: {
    label: "チェック回復",
    symbol: "checkmark",
    tone: "text-ink-secondary",
    nodeBg: "bg-node-neutral",
  },
  reviewApproved: {
    label: "承認",
    symbol: "checkmark",
    tone: "text-positive",
    nodeBg: "bg-node-positive",
  },
  changesRequested: {
    label: "修正リクエスト",
    symbol: "exclamationmark.bubble",
    tone: "text-caution",
    nodeBg: "bg-node-caution",
  },
  newComment: {
    label: "コメント",
    symbol: "bubble.left",
    tone: "text-ink-secondary",
    nodeBg: "bg-node-neutral",
  },
};

/** ラベルの右に添える補足。誰が・何件 */
export const detailText = (detail: ActivityDetail | null): string | null => {
  if (!detail) {
    return null;
  }
  return detail.type === "user" ? `@${detail.login}` : `${detail.count}件`;
};
