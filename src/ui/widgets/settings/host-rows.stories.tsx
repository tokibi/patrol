import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { settingsOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { FormBody, FormSection } from "../../shared/ui/form";
import { HostRows } from "./host-rows";

const { hosts, pollIntervalChoices } = settingsOf("settings");
const [defaultHost, otherHost] = hosts;
if (!(defaultHost && otherHost)) {
  throw new Error("the settings have the default host and another host");
}
const [oddInterval] = settingsOf("settings-odd-interval").hosts;
if (!oddInterval) {
  throw new Error("the odd interval state has a host");
}

const meta = {
  title: "widgets/settings/HostRows",
  component: HostRows,
  decorators: [
    onDialog(560),
    // 行は、カードの中に並ぶ
    (Story) => (
      <FormBody className="form-settings">
        <FormSection>
          <Story />
        </FormSection>
      </FormBody>
    ),
  ],
  args: {
    host: defaultHost,
    index: 0,
    pollIntervalChoices,
    onAction: fn(),
  },
} satisfies Meta<typeof HostRows>;

export default meta;
type Story = StoryObj<typeof meta>;

/** 既定のホストは、削除できない */
export const DefaultHost: Story = {};

export const OtherHost: Story = { args: { host: otherHost, index: 1 } };

export const OddInterval: Story = { args: { host: oddInterval } };
