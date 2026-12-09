import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { dialogOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { ChannelEditor } from "./channel-editor";

const channelEditor = (name: string) => dialogOf(name, "channelEditor");

const meta = {
  title: "widgets/channel-editor/ChannelEditor",
  component: ChannelEditor,
  // パネルの中のダイアログと同じ大きさ(pages/panel/dialog-host.tsx)
  decorators: [onDialog(480, 440)],
  args: { view: channelEditor("channel"), onAction: fn() },
} satisfies Meta<typeof ChannelEditor>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Existing: Story = {};

/** メニューバーに出さないチャンネル */
export const MenuBarOff: Story = {
  args: { view: channelEditor("channel-menu-bar-off") },
};

/** 追加したばかりのチャンネル */
export const New: Story = { args: { view: channelEditor("channel-new") } };

/** 削除の1段目。所属するクエリの移動先を選ぶ */
export const DeleteChooseDestination: Story = {
  args: { view: channelEditor("channel-delete-choose") },
};

export const DeleteDestinationChosen: Story = {
  args: { view: channelEditor("channel-delete-chosen") },
};

/** ほかにチャンネルがなく、クエリの移動先がない。削除できない */
export const DeleteBlocked: Story = {
  args: { view: channelEditor("channel-delete-blocked") },
};
