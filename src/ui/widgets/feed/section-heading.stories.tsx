import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { mainScreen } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { SectionHeading } from "./section-heading";

const { body } = mainScreen("panel-two-channels").feed;
const [first] = body.type === "channels" ? body.sections : [];
if (!first) {
  throw new Error("the state with two channels has sections");
}
const { channel } = first;

const meta = {
  title: "widgets/feed/SectionHeading",
  component: SectionHeading,
  decorators: [
    onCard(60),
    (Story) => (
      <div className="w-[390px] px-3">
        <Story />
      </div>
    ),
  ],
  args: { channel, onEdit: fn() },
} satisfies Meta<typeof SectionHeading>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

/** When the name is long, the end is truncated */
export const LongName: Story = {
  args: {
    channel: {
      ...channel,
      name: "レビュー待ちとCIの失敗をまとめて確認するチャンネル、そしてそれ以外",
    },
  },
};
