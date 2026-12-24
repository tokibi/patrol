import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import {
  mainScreen,
  floatingFeedWidth,
} from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { Feed } from "./feed";

/** The part of the core-built state that goes to the feed */
const stateArgs = (name: string) => ({
  feed: mainScreen(name).feed,
  width: floatingFeedWidth(name),
});

const meta = {
  title: "widgets/feed/Feed",
  component: Feed,
  decorators: [onCard()],
  parameters: { layout: "fullscreen" },
  args: {
    ...stateArgs("panel"),
    onEditQuery: fn(),
    onEditChannel: fn(),
    onToggleQueryCollapsed: fn(),
    onToggleChecks: fn(),
    onJumpHandled: fn(),
  },
} satisfies Meta<typeof Feed>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Lays out the results of all queries of the channel in one scroll */
export const Default: Story = {};

/** A state where a PR row was pressed to open the check list (the items cut off by the limit are a link to GitHub) */
export const ChecksExpanded: Story = {
  args: stateArgs("panel-checks-expanded"),
};

export const QueriesCollapsed: Story = {
  args: stateArgs("panel-query-collapsed"),
};

/** An issue and a Dependabot update PR */
export const IssuesAndDependencyPullRequests: Story = {
  args: stateArgs("panel-maintenance"),
};

/** A query that failed to fetch shows an error, and a query whose result area is empty */
export const QueryError: Story = { args: stateArgs("panel-muted-channel") };

/** When the activity is hidden, a button to show it again appears in the heading */
export const ActivityHidden: Story = {
  args: stateArgs("panel-activity-hidden"),
};

/** The core points at a scroll to the query chosen in the sidebar. After scrolling, it reports through `onJumpHandled` */
export const JumpTarget: Story = { args: stateArgs("panel-jump-target") };

/** Several channels are displayed: a heading per channel above its query cards */
export const SeveralChannels: Story = {
  args: stateArgs("panel-two-channels"),
};

/** One of the displayed channels has no queries */
export const SeveralChannelsWithoutQueries: Story = {
  args: stateArgs("panel-two-channels-without-queries"),
};

export const NoQueries: Story = { args: stateArgs("panel-no-queries") };

export const NoChannels: Story = { args: stateArgs("panel-no-channels") };
