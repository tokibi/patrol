import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { expect, fn, userEvent, within } from "storybook/test";

import { onDialog } from "../storybook/surfaces";
import { FormBody, FormRow, FormSection } from "./form";
import { PopupButton } from "./popup-button";

const INTERVALS = [
  { value: 30, label: "30秒" },
  { value: 60, label: "1分" },
  { value: 120, label: "2分" },
  { value: 300, label: "5分" },
];

const meta = {
  title: "shared/ui/PopupButton",
  component: PopupButton<number>,
  args: {
    options: INTERVALS,
    value: 60,
    label: "ポーリング間隔",
    onChange: fn(),
  },
} satisfies Meta<typeof PopupButton<number>>;

export default meta;
type Story = StoryObj<typeof meta>;

/** When one is chosen, its value is passed through `onChange`. The caller owns the value */
const Selecting = (props: Parameters<typeof PopupButton<number>>[0]) => {
  const [value, setValue] = useState(props.value);
  return (
    <PopupButton
      {...props}
      onChange={(next) => {
        setValue(next);
        props.onChange(next);
      }}
      value={value}
    />
  );
};

const inForm: NonNullable<Story["decorators"]> = [
  onDialog(480),
  (Story) => (
    <FormBody>
      <FormSection>
        <FormRow label="ポーリング間隔">
          <span className="min-w-0 flex-1" />
          <Story />
        </FormRow>
      </FormSection>
    </FormBody>
  ),
];

/** A popup inside a Form */
export const InForm: Story = {
  decorators: inForm,
  render: (args) => <Selecting {...args} />,
};

/** When `value` is not among the options, it shows `fallbackLabel` */
export const Fallback: Story = {
  decorators: inForm,
  args: { value: 45, fallbackLabel: "45秒" },
  render: (args) => <Selecting {...args} />,
};

/** A popup outside a Form. It has a surface to the left of the value, and its width matches the widest item */
export const Bordered: Story = {
  args: { bordered: true },
  render: (args) => <Selecting {...args} />,
};

/** The open menu. The selected item overlaps the button's value */
export const Open: Story = {
  decorators: inForm,
  render: (args) => <Selecting {...args} />,
  play: async ({ canvasElement }) => {
    const button = within(canvasElement).getByRole("button");
    await userEvent.click(button);
    await expect(
      await within(document.body).findByRole("menu")
    ).toBeInTheDocument();
  },
};
