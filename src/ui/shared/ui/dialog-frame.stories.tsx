import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { DialogFrame } from "./dialog-frame";
import { PushButton } from "./push-button";

const meta = {
  title: "shared/ui/DialogFrame",
  component: DialogFrame,
  args: { width: 380, onClose: fn() },
  decorators: [
    // The frame fills its parent (the panel). In stories, it is laid over a surface that stands in for the panel
    (Story) => (
      <div className="bg-chrome relative h-[360px] w-[560px] overflow-hidden">
        <Story />
      </div>
    ),
  ],
  parameters: { layout: "centered" },
} satisfies Meta<typeof DialogFrame>;

export default meta;
type Story = StoryObj<typeof meta>;

const Body = () => (
  <div className="text-body flex flex-col gap-3 p-4">
    <span>ダイアログの内容がここに入る。</span>
    <div>
      <PushButton isDefault onClick={fn()}>
        OK
      </PushButton>
    </div>
  </div>
);

/** Has a heading and a close button. Esc also closes it */
export const WithTitle: Story = {
  args: { title: "クエリ設定", children: <Body /> },
};

/** A confirmation or notice. It shows no heading row and no divider */
export const Untitled: Story = { args: { children: <Body /> } };

/** During the close animation. It accepts no input */
export const Closing: Story = {
  args: { title: "クエリ設定", closing: true, children: <Body /> },
};
