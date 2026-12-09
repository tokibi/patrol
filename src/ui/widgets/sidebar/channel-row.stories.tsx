import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { viewState } from "../../shared/storybook/core-states";
import { onChrome } from "../../shared/storybook/surfaces";
import { ChannelRow } from "./channel-row";

const [firstGroup] = viewState("panel").sidebar.groups;
const channel = firstGroup?.channel ?? null;

const meta = {
  title: "widgets/sidebar/ChannelRow",
  component: ChannelRow,
  decorators: [
    onChrome(120),
    (Story) => (
      <div className="w-[224px] p-1.5">
        <Story />
      </div>
    ),
  ],
  args: {
    channel,
    selected: false,
    collapsed: false,
    itemCount: firstGroup?.itemCount ?? 0,
    hasFailure: firstGroup?.hasFailure ?? false,
    canAddQuery: true,
    onSelect: fn(),
    onToggleCollapse: fn(),
    onAddQuery: fn(),
    onEdit: fn(),
  },
} satisfies Meta<typeof ChannelRow>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

export const Selected: Story = { args: { selected: true } };

export const Collapsed: Story = { args: { collapsed: true } };

export const CollapsedQuiet: Story = {
  args: { collapsed: true, itemCount: 4, hasFailure: false },
};

/** クエリを追加できない(上限に達した) */
export const CannotAddQuery: Story = { args: { canAddQuery: false } };

/** 名前が長いと、末尾を省略する */
export const LongName: Story = {
  args: {
    channel: channel && {
      ...channel,
      name: "レビュー待ちとCIの失敗をまとめて確認するチャンネル",
    },
  },
};

/** 未所属のグループ。選択も、クエリの追加も、設定もできない */
export const Unaffiliated: Story = { args: { channel: null } };
