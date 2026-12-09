import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { viewState } from "../../shared/storybook/core-states";
import { DialogHost } from "./dialog-host";

/** コアが開いているダイアログ */
const dialogArgs = (name: string) => ({ dialog: viewState(name).dialog });

const meta = {
  title: "pages/panel/DialogHost",
  component: DialogHost,
  decorators: [
    // ダイアログは、パネルいっぱいに広がる
    (Story) => (
      <div className="bg-chrome relative h-[600px] w-[800px] overflow-hidden">
        <Story />
      </div>
    ),
  ],
  parameters: { layout: "fullscreen" },
  args: { ...dialogArgs("query-form"), onAction: fn() },
} satisfies Meta<typeof DialogHost>;

export default meta;
type Story = StoryObj<typeof meta>;

export const QueryEditor: Story = {};

export const ChannelEditor: Story = { args: dialogArgs("channel") };

/** 見出しを持たない、内容の高さの確認 */
export const ImportConfirm: Story = { args: dialogArgs("import-confirm") };

export const Notice: Story = { args: dialogArgs("notice-write-failed") };

/** ダイアログがないときは、何も描かない */
export const Closed: Story = { args: { dialog: null } };
