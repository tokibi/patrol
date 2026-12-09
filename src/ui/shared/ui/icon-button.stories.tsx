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

/** 見出しのボタン(24px)。ホバーで濃くなる */
export const Quiet: Story = {};

/** 常に濃い(ink-secondary) */
export const Raised: Story = { args: { tone: "raised" } };

/** 行内の小さな操作(22px)。ホバーの面は、行のホバーより半歩濃い */
export const RowAction: Story = {
  args: { box: 22, hoverFill: "strong", symbol: "plus", title: "クエリを追加" },
};

export const Medium: Story = {
  args: { weight: "medium", symbol: "xmark", title: "閉じる" },
};
