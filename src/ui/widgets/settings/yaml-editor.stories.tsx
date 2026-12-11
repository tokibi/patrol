import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { settingsOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { FormBody, FormSection } from "../../shared/ui/form";
import { YamlEditor } from "./yaml-editor";

const yaml = (name: string) => settingsOf(name).yaml;

const meta = {
  title: "widgets/settings/YamlEditor",
  component: YamlEditor,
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
  args: { view: yaml("settings"), onAction: fn() },
} satisfies Meta<typeof YamlEditor>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Current: Story = {};

export const Edited: Story = {
  args: { view: yaml("settings-yaml-edited") },
};

export const Invalid: Story = {
  args: { view: yaml("settings-yaml-invalid") },
};

export const Unavailable: Story = {
  args: { view: yaml("settings-yaml-unavailable") },
};
