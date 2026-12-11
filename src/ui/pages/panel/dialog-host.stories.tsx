import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { viewState } from "../../shared/storybook/core-states";
import { DialogHost } from "./dialog-host";

/** The dialog the core has open */
const dialogArgs = (name: string) => ({ dialog: viewState(name).dialog });

const meta = {
  title: "pages/panel/DialogHost",
  component: DialogHost,
  decorators: [
    // The dialog spreads to fill the panel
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

/** Checks the height with no heading, sized to the content */
export const ImportConfirm: Story = { args: dialogArgs("import-confirm") };

export const Notice: Story = { args: dialogArgs("notice-write-failed") };

/** With no dialog, nothing is drawn */
export const Closed: Story = { args: { dialog: null } };
