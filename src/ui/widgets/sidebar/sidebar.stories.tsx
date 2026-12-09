import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { viewState } from "../../shared/storybook/core-states";
import { onChrome } from "../../shared/storybook/surfaces";
import { Sidebar } from "./sidebar";

/** コアが作った状態の、サイドバーに渡す部分 */
const stateArgs = (name: string) => {
  const { sidebar, status, layout } = viewState(name);
  return { view: sidebar, status, width: layout.sidebarWidth };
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

/** チャンネルのツリー。選択中のチャンネルのクエリは濃く、ツリーレールも濃い。ホバーで、件数が設定のボタンに替わる */
export const Default: Story = {};

/** 別のチャンネルを選んだ状態 */
export const OtherChannelSelected: Story = {
  args: stateArgs("panel-maintenance"),
};

export const GroupCollapsed: Story = {
  args: stateArgs("panel-sidebar-group-collapsed"),
};

/** チャンネルが消えたクエリの受け皿。選択も追加もできない */
export const Unaffiliated: Story = { args: stateArgs("panel-unaffiliated") };

/** 設定を開いている。「設定」の行に面が付く */
export const SettingsOpen: Story = { args: stateArgs("settings") };

export const AuthError: Story = { args: stateArgs("panel-auth-error") };

export const RateLimited: Story = { args: stateArgs("panel-rate-limited") };

export const RateLimitedUnknownEnd: Story = {
  args: stateArgs("panel-rate-limited-unknown"),
};

export const NetworkError: Story = { args: stateArgs("panel-network-error") };

/** チャンネルもクエリもない */
export const NoChannels: Story = { args: stateArgs("panel-no-channels") };
