import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { activityOf, viewState } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { Activity } from "./activity";

/** コアが作った状態の、アクティビティに渡す部分 */
const stateArgs = (name: string) => ({
  activity: activityOf(name),
  width: viewState(name).layout.activityWidth,
});

const meta = {
  title: "widgets/activity/Activity",
  component: Activity,
  decorators: [onCard()],
  parameters: { layout: "fullscreen" },
  args: {
    ...stateArgs("panel"),
    onSetTab: fn(),
    onArchive: fn(),
    onToggleActivity: fn(),
  },
} satisfies Meta<typeof Activity>;

export default meta;
type Story = StoryObj<typeof meta>;

/** 未読を、日ごとの見出しの下に並べる。一括アーカイブのボタンは、ホバーで出る */
export const Unread: Story = {};

export const Archived: Story = { args: stateArgs("panel-activity-archived") };

/** 未読を全部アーカイブした後。未読は空で、アーカイブに溜まっている */
export const AllArchived: Story = {
  args: stateArgs("panel-activity-all-archived"),
};

export const Empty: Story = { args: stateArgs("panel-no-activity") };

/** 幅が290px未満のときは、タイトルを出さない */
export const Narrow: Story = { args: { width: 260 } };

export const Wide: Story = { args: { width: 700 } };
