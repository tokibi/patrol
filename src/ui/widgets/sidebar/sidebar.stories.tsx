import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { viewState } from "../../shared/storybook/core-states";
import { onChrome } from "../../shared/storybook/surfaces";
import { Sidebar } from "./sidebar";

/** The part of the core-built state that goes to the sidebar */
const stateArgs = (name: string) => {
  const { sidebar, lastUpdated, layout } = viewState(name);
  return { view: sidebar, lastUpdated, width: layout.sidebarWidth };
};

const meta = {
  title: "widgets/sidebar/Sidebar",
  component: Sidebar,
  decorators: [onChrome()],
  parameters: { layout: "fullscreen" },
  args: {
    ...stateArgs("panel"),
    onRefresh: fn(),
    onAddChannel: fn(),
    onToggleSettings: fn(),
    onSelectChannel: fn(),
    onToggleChannel: fn(),
    onToggleGroup: fn(),
    onAddQuery: fn(),
    onEditChannel: fn(),
    onEditQuery: fn(),
    onJumpToQuery: fn(),
    onMoveQuery: fn(),
    onMoveChannel: fn(),
  },
} satisfies Meta<typeof Sidebar>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The channel tree. The displayed channel's row is a white pill, and the rail of its queries is darker */
export const Default: Story = {};

/** A state where another channel is selected */
export const OtherChannelSelected: Story = {
  args: stateArgs("panel-maintenance"),
};

/** Each displayed channel has the white pill and the darker rail */
export const SeveralChannelsDisplayed: Story = {
  args: stateArgs("panel-two-channels"),
};

export const GroupCollapsed: Story = {
  args: stateArgs("panel-sidebar-group-collapsed"),
};

/** The catch-all for queries whose channel is gone. It cannot be selected or added to */
export const Unaffiliated: Story = { args: stateArgs("panel-unaffiliated") };

/** Settings is open. The gear icon at the top right becomes selected */
export const SettingsOpen: Story = { args: stateArgs("settings") };

/** No channels and no queries */
export const NoChannels: Story = { args: stateArgs("panel-no-channels") };
