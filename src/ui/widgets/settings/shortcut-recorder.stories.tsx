import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { settingsOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { FormBody, FormRow, FormSection } from "../../shared/ui/form";
import { ShortcutRecorder } from "./shortcut-recorder";

const meta = {
  title: "widgets/settings/ShortcutRecorder",
  component: ShortcutRecorder,
  decorators: [
    onDialog(560),
    (Story) => (
      <FormBody className="form-settings">
        <FormSection>
          <FormRow label="パネルの表示/非表示">
            <span className="min-w-0 flex-1" />
            <Story />
          </FormRow>
        </FormSection>
      </FormBody>
    ),
  ],
  args: {
    displayMode: "panel",
    shortcut: null,
    recording: false,
    onAction: fn(),
  },
} satisfies Meta<typeof ShortcutRecorder>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Unset: Story = {};

export const Set: Story = {
  args: { shortcut: settingsOf("settings-shortcut").shortcut },
};

/** Recording starts on click or focus, and the pressed key is passed to the core */
export const Recording: Story = { args: { recording: true } };
