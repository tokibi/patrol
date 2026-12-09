import type { Meta, StoryObj } from "@storybook/react-vite";

import { pullRequest } from "../../shared/storybook/core-states";
import { CheckSummary } from "./check-summary";

const meta = {
  title: "widgets/feed/CheckSummary",
  component: CheckSummary,
  args: { segments: pullRequest("panel", "PR_demo_1").checkSummary },
} satisfies Meta<typeof CheckSummary>;

export default meta;
type Story = StoryObj<typeof meta>;

/** 失敗、実行中、取り消し、成功、スキップが混ざる */
export const Mixed: Story = {};

export const AllPassing: Story = {
  args: { segments: pullRequest("panel", "PR_demo_2").checkSummary },
};

export const Single: Story = {
  args: { segments: pullRequest("panel", "PR_demo_5").checkSummary },
};
