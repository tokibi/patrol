import type { CheckState } from "../../shared/core";

/** check一覧の状態ごとの表示名・ドット色・文字色 */
export const CHECK_STATE = {
  failure: {
    label: "Failed",
    dot: "bg-critical",
    text: "text-critical font-medium",
    pulse: false,
  },
  pending: {
    label: "Running",
    dot: "bg-caution",
    text: "text-caution font-medium",
    pulse: true,
  },
  success: {
    label: "Passed",
    dot: "bg-positive",
    text: "text-ink-tertiary",
    pulse: false,
  },
  skipped: {
    label: "Skipped",
    dot: "bg-muted",
    text: "text-ink-tertiary",
    pulse: false,
  },
  cancelled: {
    label: "Cancelled",
    dot: "bg-muted",
    text: "text-ink-tertiary",
    pulse: false,
  },
} as const satisfies Record<
  CheckState,
  { label: string; dot: string; text: string; pulse: boolean }
>;
