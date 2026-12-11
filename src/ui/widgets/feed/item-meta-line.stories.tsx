import type { Meta, StoryObj } from "@storybook/react-vite";

import { issue, pullRequest } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { CheckSummary } from "./check-summary";
import { ItemMetaLine } from "./item-meta-line";

const pr = pullRequest("panel", "PR_demo_1");
const maintenance = issue("panel-maintenance", "I_demo_1");

const meta = {
  title: "widgets/feed/ItemMetaLine",
  component: ItemMetaLine,
  decorators: [
    onCard(40),
    (Story) => (
      <div className="w-[540px] px-3.5 py-2">
        <Story />
      </div>
    ),
  ],
  parameters: { layout: "fullscreen" },
  args: {
    url: maintenance.url,
    repository: maintenance.repository,
    number: maintenance.number,
    updatedAt: maintenance.updatedAt,
  },
} satisfies Meta<typeof ItemMetaLine>;

export default meta;
type Story = StoryObj<typeof meta>;

/** An issue. Only the link and the update time */
export const Issue: Story = {};

/** A PR. The CI segment bar follows to the right of the update time */
export const WithCheckSummary: Story = {
  args: {
    url: pr.url,
    repository: pr.repository,
    number: pr.number,
    updatedAt: pr.updatedAt,
    children: (
      <CheckSummary
        expanded={false}
        hasChecks={pr.checks.type !== "none"}
        segments={pr.checkSummary}
      />
    ),
  },
};
