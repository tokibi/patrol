import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { dialogOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { ChannelEditor } from "./channel-editor";

const channelEditor = (name: string) => dialogOf(name, "channelEditor");

const meta = {
  title: "widgets/channel-editor/ChannelEditor",
  component: ChannelEditor,
  // The same size as a dialog inside the panel (pages/panel/dialog-host.tsx)
  decorators: [onDialog(480, 440)],
  args: { view: channelEditor("channel"), onAction: fn() },
} satisfies Meta<typeof ChannelEditor>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Existing: Story = {};

/** A channel that is not shown in the menu bar */
export const MenuBarOff: Story = {
  args: { view: channelEditor("channel-menu-bar-off") },
};

/** A channel that was just added */
export const New: Story = { args: { view: channelEditor("channel-new") } };

/** First step of deletion. Choose where to move the queries that belong to it */
export const DeleteChooseDestination: Story = {
  args: { view: channelEditor("channel-delete-choose") },
};

export const DeleteDestinationChosen: Story = {
  args: { view: channelEditor("channel-delete-chosen") },
};

/** There is no other channel, so there is nowhere to move the queries. It cannot be deleted */
export const DeleteBlocked: Story = {
  args: { view: channelEditor("channel-delete-blocked") },
};
