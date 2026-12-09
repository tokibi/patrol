import type { Meta, StoryObj } from "@storybook/react-vite";

import { viewState } from "../../shared/storybook/core-states";
import { onChrome } from "../../shared/storybook/surfaces";
import { StatusCard } from "./status-card";

const meta = {
  title: "widgets/sidebar/StatusCard",
  component: StatusCard,
  decorators: [
    onChrome(120),
    (Story) => (
      <div className="w-[224px]">
        <Story />
      </div>
    ),
  ],
  args: { status: viewState("panel-auth-error").status },
} satisfies Meta<typeof StatusCard>;

export default meta;
type Story = StoryObj<typeof meta>;

/** 認証が切れた。要行動なので赤 */
export const AuthError: Story = {};

/** レート制限。待てば再開するので橙 */
export const RateLimited: Story = {
  args: { status: viewState("panel-rate-limited").status },
};

export const RateLimitedUnknownEnd: Story = {
  args: { status: viewState("panel-rate-limited-unknown").status },
};

/** ネットワーク断。自動で復帰するのでグレー */
export const NetworkError: Story = {
  args: { status: viewState("panel-network-error").status },
};

/** 取得できている間は、何も出さない */
export const Hidden: Story = { args: { status: viewState("panel").status } };
