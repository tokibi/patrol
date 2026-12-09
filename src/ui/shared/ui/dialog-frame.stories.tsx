import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { DialogFrame } from "./dialog-frame";
import { PushButton } from "./push-button";

const meta = {
  title: "shared/ui/DialogFrame",
  component: DialogFrame,
  args: { width: 380, onClose: fn() },
  decorators: [
    // 枠は、親(パネル)いっぱいに広がる。ストーリーでは、パネルの代わりの面に重ねる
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

/** 見出しと閉じるボタンがある。Escでも閉じる */
export const WithTitle: Story = {
  args: { title: "クエリ設定", height: 220, children: <Body /> },
};

/** 確認や通知。見出しの行と区切り線を出さない */
export const Untitled: Story = { args: { children: <Body /> } };

/** 閉じる動きの間。操作を受けない */
export const Closing: Story = {
  args: { title: "クエリ設定", height: 220, closing: true, children: <Body /> },
};
