import type { CheckState } from "../../shared/core";

/** Dot color and text color for each state in the check list. The display names are in the catalog (`feed.checkStates`) */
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
