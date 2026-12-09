import type { CheckState } from "../../shared/core";

/** check一覧の状態ごとの見出しと記号。GitHubの用語なので翻訳せず、公式のステータス名を英語のまま使う */
export const CHECK_STATE = {
  success: {
    label: "Success",
    symbol: "checkmark.circle",
    summarySymbol: "checkmark",
    color: "text-positive",
  },
  failure: {
    label: "Failure",
    symbol: "xmark.circle.fill",
    summarySymbol: "xmark",
    color: "text-critical",
  },
  pending: {
    label: "Pending",
    symbol: "circle.dotted",
    summarySymbol: "circle.dotted",
    color: "text-ink-tertiary",
  },
  skipped: {
    label: "Skipped",
    symbol: "minus.circle",
    summarySymbol: "minus.circle",
    color: "text-ink-tertiary",
  },
  cancelled: {
    label: "Cancelled",
    symbol: "stop.circle",
    summarySymbol: "stop.circle",
    color: "text-ink-tertiary",
  },
} as const satisfies Record<
  CheckState,
  { label: string; symbol: string; summarySymbol: string; color: string }
>;
