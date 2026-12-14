import type { Meta, StoryObj } from "@storybook/react-vite";

import { PanelPage } from "./panel-page";

/**
 * The whole panel. Communication with the shell is mocked, and the state is the one the real core built for the parameter `viewState` (a name in `e2e/story-states.ts`).
 * UI actions do not reach the core; they are recorded in the Actions panel (the state does not change)
 */
const meta = {
  title: "pages/panel/PanelPage",
  component: PanelPage,
  parameters: { layout: "fullscreen" },
  decorators: [
    // The window height (same as PANEL_HEIGHT in e2e)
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

export const Standard: Story = {
  parameters: { viewState: "panel-standard" },
};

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
