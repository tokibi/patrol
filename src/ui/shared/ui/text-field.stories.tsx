import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { onDialog } from "../storybook/surfaces";
import { FormBody, FormRow, FormSection } from "./form";
import { TextField } from "./text-field";

const meta = {
  title: "shared/ui/TextField",
  component: TextField,
  args: { label: "名前", value: "", onChange: fn(), onSubmit: fn() },
  decorators: [
    onDialog(480),
    (Story) => (
      <FormBody>
        <FormSection>
          <FormRow label="名前">
            <Story />
          </FormRow>
        </FormSection>
      </FormBody>
    ),
  ],
} satisfies Meta<typeof TextField>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Empty: Story = { args: { placeholder: "チャンネルの名前" } };

export const Filled: Story = { args: { value: "要確認" } };

export const LeftAligned: Story = {
  args: { value: "要確認", align: "left" },
};

/** A field for a search query */
export const Monospace: Story = {
  args: {
    value: "is:open is:pr review-requested:@me",
    monospace: true,
    align: "left",
  },
};
