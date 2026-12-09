import type { ActivityDetail } from "../../shared/core/generated/ActivityDetail";
import type { ActivityKind } from "../../shared/core/generated/ActivityKind";

interface KindStyle {
  /** 種別ラベル。macOS通知の文言と揃える */
  label: string;
  symbol: string;
  /** 記号の色。彩色は、CI失敗の赤、要修正の橙、承認の緑だけ（色は行動が必要なものにだけ灯る） */
  tone: string;
  /**
   * 14ptの記号の枠の高さ(px)。SwiftUIは記号と種別ラベルを1行目の同じベースラインに揃えるため、
   * 枠が高い記号ほど、ラベルが下がる。実機で測った値
   */
  boxHeight: number;
  /** 記号の枠の上端から、ベースラインまでの距離(px)。測っていないものは13 */
  baseline: number;
}

export const EVENT_KIND: Record<ActivityKind, KindStyle> = {
  newMatch: {
    label: "追加",
    symbol: "plus.circle",
    tone: "text-ink-secondary",
    boxHeight: 16,
    baseline: 13,
  },
  ciFailed: {
    label: "チェック失敗",
    symbol: "xmark.circle.fill",
    tone: "text-critical",
    boxHeight: 16,
    baseline: 13,
  },
  ciRecovered: {
    label: "チェック回復",
    symbol: "checkmark.circle",
    tone: "text-ink-secondary",
    boxHeight: 16,
    baseline: 13,
  },
  reviewApproved: {
    label: "承認",
    symbol: "checkmark.seal",
    tone: "text-positive",
    boxHeight: 18,
    baseline: 14,
  },
  changesRequested: {
    label: "修正リクエスト",
    symbol: "exclamationmark.bubble",
    tone: "text-caution",
    boxHeight: 17,
    baseline: 13,
  },
  newComment: {
    label: "新しいコメント",
    symbol: "bubble.left",
    tone: "text-ink-secondary",
    boxHeight: 17,
    baseline: 13,
  },
};

/** 1行目の高さと、ラベルを下げる量。ラベルの12ptの行(15px)が、記号の枠の下に収まるようにする */
export const lineMetrics = (kind: ActivityKind) => {
  const { boxHeight, baseline } = EVENT_KIND[kind];
  const textTop = baseline - 11;
  return { textTop, height: Math.max(textTop + 15, 1 + boxHeight) };
};

/** ラベルの右に添える補足。誰が・何件 */
export const detailText = (detail: ActivityDetail | null): string | null => {
  if (!detail) {
    return null;
  }
  return detail.type === "user" ? `@${detail.login}` : `${detail.count}件`;
};
