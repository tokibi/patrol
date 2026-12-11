import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { PushButton } from "./push-button";

const meta = {
  title: "shared/ui/PushButton",
  component: PushButton,
  args: { onClick: fn(), children: "ボタン" },
} satisfies Meta<typeof PushButton>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Normal: Story = {};

/** An accent-colored button that Return presses */
export const Default: Story = { args: { isDefault: true } };

export const Disabled: Story = { args: { disabled: true } };
