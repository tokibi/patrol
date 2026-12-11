import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { queryGroups } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { QueryGroup } from "./query-group";

const [review, mine] = queryGroups("panel");
const [errored] = queryGroups("panel-muted-channel");
const [issues] = queryGroups("panel-maintenance");
if (!(review && mine && errored && issues)) {
  throw new Error("the states have the query groups the stories use");
}

const meta = {
  title: "widgets/feed/QueryGroup",
  component: QueryGroup,
  decorators: [
    onCard(620),
    (Story) => (
      <div className="w-[540px] px-1.5">
        <Story />
      </div>
    ),
  ],
  args: {
    group: review,
    onEditQuery: fn(),
    onToggleCollapsed: fn(),
    onToggleChecks: fn(),
  },
} satisfies Meta<typeof QueryGroup>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The number of PRs with failing CI appears in the heading */
export const WithFailures: Story = {};

export const Collapsed: Story = { args: { group: mine } };

/** The fetch failed. The error message and the kind of cause */
export const QueryError: Story = { args: { group: errored } };

export const Issues: Story = { args: { group: issues } };
