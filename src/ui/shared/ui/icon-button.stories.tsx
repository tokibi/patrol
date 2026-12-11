import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { IconButton } from "./icon-button";

const meta = {
  title: "shared/ui/IconButton",
  component: IconButton,
  args: {
    symbol: "arrow.clockwise",
    symbolSize: 12,
    box: 24,
    title: "今すぐ同期",
    onClick: fn(),
  },
} satisfies Meta<typeof IconButton>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Header button (24px). Darkens on hover */
export const Quiet: Story = {};

/** Always dark (ink-secondary) */
export const Raised: Story = { args: { tone: "raised" } };

/** A small in-row action (22px). Its hover surface is half a step darker than the row hover */
export const RowAction: Story = {
  args: { box: 22, hoverFill: "strong", symbol: "plus", title: "クエリを追加" },
};

export const Medium: Story = {
  args: { weight: "medium", symbol: "xmark", title: "閉じる" },
};
