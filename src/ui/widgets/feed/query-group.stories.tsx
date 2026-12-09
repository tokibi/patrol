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
    onJumpToFirstFailure: fn(),
    onToggleChecks: fn(),
  },
} satisfies Meta<typeof QueryGroup>;

export default meta;
type Story = StoryObj<typeof meta>;

/** CIが失敗しているPRの数が、見出しに出る */
export const WithFailures: Story = {};

export const Collapsed: Story = { args: { group: mine } };

/** 取得に失敗した。エラーの文言と、原因の種類 */
export const QueryError: Story = { args: { group: errored } };

export const Issues: Story = { args: { group: issues } };
