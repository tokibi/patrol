import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { viewState } from "../../shared/storybook/core-states";
import { onChrome } from "../../shared/storybook/surfaces";
import { QueryRow } from "./query-row";

const [first, second] = viewState("panel").sidebar.groups[0]?.queries ?? [];
if (!(first && second)) {
  throw new Error("the default state has two queries in the first channel");
}
/** 取得元のホストに障害があるクエリ(通知なしチャンネルの、社内GHES) */
const withHostIssue = viewState("panel-muted-channel")
  .sidebar.groups.flatMap((group) => group.queries)
  .find((query) => query.hostIssueMessage);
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
    inSelectedChannel: true,
    onJump: fn(),
    onEdit: fn(),
  },
} satisfies Meta<typeof QueryRow>;

export default meta;
type Story = StoryObj<typeof meta>;

/** 選択中チャンネルの配下。件数は、ホバーで設定のボタンに替わる */
export const InSelectedChannel: Story = {};

export const InOtherChannel: Story = { args: { inSelectedChannel: false } };

/** 件数が0のときは、何も出さない */
export const NoItems: Story = {
  args: { query: { ...second, count: 0 } },
};

/** 取得元のホストに障害があると、控えめなアイコンを出す(詳細はホバー) */
export const HostIssue: Story = { args: { query: withHostIssue } };

export const LongName: Story = {
  args: {
    query: {
      ...first,
      name: "自分がレビュー待ちで、まだ一度もコメントしていないPR",
    },
  },
};
