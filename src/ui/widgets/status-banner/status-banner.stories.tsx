import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { viewState } from "../../shared/storybook/core-states";
import { onChrome } from "../../shared/storybook/surfaces";
import { StatusBanner } from "./status-banner";

const meta = {
  title: "widgets/status-banner/StatusBanner",
  component: StatusBanner,
  decorators: [
    onChrome(120),
    (Story) => (
      <div className="w-[780px] p-2">
        <Story />
      </div>
    ),
  ],
  args: {
    status: viewState("panel-auth-error").status,
    onRefresh: fn(),
  },
} satisfies Meta<typeof StatusBanner>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Authentication expired. Red because it needs action */
export const AuthError: Story = {};

/** Rate limit. Orange because it resumes if you wait */
export const RateLimited: Story = {
  args: { status: viewState("panel-rate-limited").status },
};

export const RateLimitedUnknownEnd: Story = {
  args: { status: viewState("panel-rate-limited-unknown").status },
};

/** Network is down. Gray because it recovers automatically */
export const NetworkError: Story = {
  args: { status: viewState("panel-network-error").status },
};

/** While fetching works, nothing is shown */
export const Hidden: Story = { args: { status: viewState("panel").status } };
