import type { Meta, StoryObj } from "@storybook/react-vite";

import { pullRequest } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { CheckList } from "./check-list";

/** The check list of an expanded PR */
const expanded = (id: string) => {
  const { checks } = pullRequest("panel-checks-expanded", id);
  if (checks.type !== "expanded") {
    throw new Error(`${id} has its checks expanded`);
  }
  return checks;
};

const meta = {
  title: "widgets/feed/CheckList",
  component: CheckList,
  decorators: [
    onCard(380),
    (Story) => (
      <div className="w-[520px] px-1.5">
        <Story />
      </div>
    ),
  ],
  parameters: { layout: "fullscreen" },
  args: { checks: expanded("PR_demo_1") },
} satisfies Meta<typeof CheckList>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Groups are lined up in order, starting with the states that need action. Long names are truncated in the middle. The items cut off by the fetch limit are a link at the end */
export const WithOverflow: Story = {};

export const Complete: Story = { args: { checks: expanded("PR_demo_3") } };
