import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { dialogOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { ImportConfirm } from "./import-confirm";

const meta = {
  title: "widgets/alerts/ImportConfirm",
  component: ImportConfirm,
  decorators: [onDialog(380)],
  args: {
    view: dialogOf("import-confirm", "importConfirm"),
    onAction: fn(),
  },
} satisfies Meta<typeof ImportConfirm>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The settings file has a host that is not yet registered. The hosts to be added and how to get a token follow */
export const WithNewHosts: Story = {};

export const WithoutNewHosts: Story = {
  args: { view: dialogOf("import-confirm-no-hosts", "importConfirm") },
};
