import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { viewState } from "../../shared/storybook/core-states";
import { onChrome } from "../../shared/storybook/surfaces";
import { QueryRow } from "./query-row";

const [first, second] = viewState("panel").sidebar.groups[0]?.queries ?? [];
if (!(first && second)) {
  throw new Error("the default state has two queries in the first channel");
}
/** A query whose host has an outage (an internal GHES of a no-notification channel) */
const withHostIssue = viewState("panel-muted-channel")
  .sidebar.groups.flatMap((group) => group.queries)
  .find((query) => query.hostIssue);
if (!withHostIssue) {
  throw new Error("the muted channel has a query with a host issue");
}

const meta = {
  title: "widgets/sidebar/QueryRow",
  component: QueryRow,
  decorators: [
    onChrome(80),
    (Story) => (
      <div className="w-[224px] p-1.5">
        <Story />
      </div>
    ),
  ],
  args: {
    query: first,
    inDisplayedChannel: true,
    onJump: fn(),
    onEdit: fn(),
  },
} satisfies Meta<typeof QueryRow>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Under a displayed channel. On hover the count is replaced by the settings button */
export const InDisplayedChannel: Story = {};

export const InOtherChannel: Story = { args: { inDisplayedChannel: false } };

/** When the count is 0, nothing is shown */
export const NoItems: Story = {
  args: { query: { ...second, count: 0 } },
};

/** When the host has an outage, a subdued icon is shown (details on hover) */
export const HostIssue: Story = { args: { query: withHostIssue } };

export const LongName: Story = {
  args: {
    query: {
      ...first,
      name: "自分がレビュー待ちで、まだ一度もコメントしていないPR",
    },
  },
};
