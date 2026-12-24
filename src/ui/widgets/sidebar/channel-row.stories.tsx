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
    displayed: false,
    collapsed: false,
    itemCount: firstGroup?.itemCount ?? 0,
    canAddQuery: true,
    onSelect: fn(),
    onToggleDisplayed: fn(),
    onToggleCollapse: fn(),
    onAddQuery: fn(),
    onEdit: fn(),
  },
} satisfies Meta<typeof ChannelRow>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

/** The row of a displayed channel. The white surface is the one its group draws */
export const Selected: Story = {
  args: { selected: true, displayed: true },
  decorators: [
    (Story) => (
      <div className="bg-selected rounded-row shadow-pill">
        <Story />
      </div>
    ),
  ],
};

/** The keyboard focus shows the checkbox in place of the icon, as hovering the row does */
const focusCheckbox: Story["play"] = ({ canvas }) => {
  canvas.getByRole("checkbox").focus();
};

export const CheckboxUnchecked: Story = { play: focusCheckbox };

export const CheckboxChecked: Story = { ...Selected, play: focusCheckbox };

export const Collapsed: Story = { args: { collapsed: true } };

export const CollapsedQuiet: Story = {
  args: { collapsed: true, itemCount: 4 },
};

/** Queries cannot be added (the limit was reached) */
export const CannotAddQuery: Story = { args: { canAddQuery: false } };

/** When the name is long, the end is truncated */
export const LongName: Story = {
  args: {
    channel: channel && {
      ...channel,
      name: "レビュー待ちとCIの失敗をまとめて確認するチャンネル",
    },
  },
};

/** The unassigned group. It cannot be selected, cannot get queries, and has no settings */
export const Unaffiliated: Story = { args: { channel: null } };
