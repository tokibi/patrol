import type { Meta, StoryObj } from "@storybook/react-vite";

import { pullRequest } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { CheckList } from "./check-list";

/** 展開したPRのcheck一覧 */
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

/** 要行動の状態から順に、塊ごとに並ぶ。長い名前は中央を省略する。取得上限で切れた分は、末尾のリンク */
export const WithOverflow: Story = {};

export const Complete: Story = { args: { checks: expanded("PR_demo_3") } };
