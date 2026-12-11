import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { settingsOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { FormBody, FormSection } from "../../shared/ui/form";
import { AddHostRow } from "./add-host-row";

const addHost = (name: string) => settingsOf(name).addHost;

const meta = {
  title: "widgets/settings/AddHostRow",
  component: AddHostRow,
  decorators: [
    onDialog(560),
    (Story) => (
      <FormBody className="form-settings">
        <FormSection>
          <Story />
        </FormSection>
      </FormBody>
    ),
  ],
  args: { view: addHost("settings"), onAction: fn() },
} satisfies Meta<typeof AddHostRow>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Closed: Story = {};

export const OpenEmpty: Story = {
  args: { view: addHost("settings-add-host") },
};

/** When a URL is pasted, the host name is extracted and shown */
export const OpenWithHostname: Story = {
  args: { view: addHost("settings-add-host-typed") },
};

export const OpenInvalid: Story = {
  args: { view: addHost("settings-add-host-invalid") },
};
