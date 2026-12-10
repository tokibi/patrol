import type { Meta, StoryObj } from "@storybook/react-vite";

import { viewState } from "../../shared/storybook/core-states";
import { onChrome } from "../../shared/storybook/surfaces";
import { CountBadge } from "./count-badge";

/** コアが数えた、先頭のチャンネルの件数と失敗の有無 */
const [group] = viewState("panel").sidebar.groups;
if (!group) {
  throw new Error("the default state has a channel group");
}

const meta = {
  title: "widgets/sidebar/CountBadge",
  component: CountBadge,
  decorators: [
    onChrome(40),
    (Story) => (
      <div className="group/row flex w-[224px] justify-end p-3">
        <Story />
      </div>
    ),
  ],
  args: { count: group.itemCount, hasFailure: group.hasFailure },
} satisfies Meta<typeof CountBadge>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

export const WithFailure: Story = { args: { hasFailure: true } };

export const CountOnly: Story = { args: { hasFailure: false, count: 4 } };

/** 件数がなく失敗だけ */
export const FailureOnly: Story = { args: { hasFailure: true, count: 0 } };

/** 何も出すものがない */
export const Empty: Story = { args: { hasFailure: false, count: 0 } };
