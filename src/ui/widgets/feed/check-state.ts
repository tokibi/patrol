import type { CheckState } from "../../shared/core";

/** check一覧の状態ごとのドット色・文字色。表示名はカタログ(`feed.checkStates`) */
export const CHECK_STATE = {
  failure: {
    dot: "bg-critical",
    text: "text-critical font-medium",
    pulse: false,
  },
  pending: {
    dot: "bg-caution",
    text: "text-caution font-medium",
    pulse: true,
  },
  success: {
    dot: "bg-positive",
    text: "text-ink-tertiary",
    pulse: false,
  },
  skipped: {
    dot: "bg-muted",
    text: "text-ink-tertiary",
    pulse: false,
  },
  cancelled: {
    dot: "bg-muted",
    text: "text-ink-tertiary",
    pulse: false,
  },
} as const satisfies Record<
  CheckState,
  { dot: string; text: string; pulse: boolean }
>;
