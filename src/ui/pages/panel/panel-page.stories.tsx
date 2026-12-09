import type { Meta, StoryObj } from "@storybook/react-vite";

import { PanelPage } from "./panel-page";

/**
 * パネル全体。シェルとの通信はモックで、状態は、パラメータ `viewState`(`e2e/story-states.ts` の名前)の、
 * 実際のコアが作った状態。UIの操作は、コアには届かず、Actionsパネルに記録される(状態は変わらない)
 */
const meta = {
  title: "pages/panel/PanelPage",
  component: PanelPage,
  parameters: { layout: "fullscreen" },
  decorators: [
    // ウィンドウの高さ(e2eのPANEL_HEIGHTと同じ)
    (Story) => (
      <div className="h-[600px]">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof PanelPage>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = { parameters: { viewState: "panel" } };

export const ChecksExpanded: Story = {
  parameters: { viewState: "panel-checks-expanded" },
};

export const OtherChannel: Story = {
  parameters: { viewState: "panel-maintenance" },
};

export const ActivityArchived: Story = {
  parameters: { viewState: "panel-activity-archived" },
};

export const ActivityHidden: Story = {
  parameters: { viewState: "panel-activity-hidden" },
};

export const AuthError: Story = {
  parameters: { viewState: "panel-auth-error" },
};

export const Settings: Story = { parameters: { viewState: "settings" } };

export const QueryEditorOpen: Story = {
  parameters: { viewState: "query-form" },
};

export const ChannelEditorOpen: Story = {
  parameters: { viewState: "channel" },
};

export const ImportConfirmOpen: Story = {
  parameters: { viewState: "import-confirm" },
};

export const NoChannels: Story = {
  parameters: { viewState: "panel-no-channels" },
};
