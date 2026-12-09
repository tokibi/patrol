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

/** 確定の直前。柔らかい赤の面で示す */
export const Emphasized: Story = {
  args: { title: "本当に削除する", emphasized: true },
};

export const Disabled: Story = { args: { disabled: true } };

/** 1回目のクリックで「本当に削除する」に変わり、4秒押されなければ戻る。2回目で、確定の操作が呼ばれる */
export const TwoStepConfirm: Story = {
  render: (args) => (
    <DeleteConfirmButton help={args.help} onConfirm={() => args.onClick()} />
  ),
};
