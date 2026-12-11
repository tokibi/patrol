import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { DeleteConfirmButton, DestructiveButton } from "./destructive-button";

const meta = {
  title: "shared/ui/DestructiveButton",
  component: DestructiveButton,
  args: { title: "削除...", help: "このクエリを削除します", onClick: fn() },
} satisfies Meta<typeof DestructiveButton>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Normal: Story = {};

/** Right before confirming. Shown with a soft red surface */
export const Emphasized: Story = {
  args: { title: "本当に削除する", emphasized: true },
};

export const Disabled: Story = { args: { disabled: true } };

/** The first click changes it to "本当に削除する", and it reverts if not pressed for 4 seconds. The second click calls the confirm action */
export const TwoStepConfirm: Story = {
  render: (args) => (
    <DeleteConfirmButton help={args.help} onConfirm={() => args.onClick()} />
  ),
};
