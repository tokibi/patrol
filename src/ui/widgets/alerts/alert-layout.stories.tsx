import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { onDialog } from "../../shared/storybook/surfaces";
import { PushButton } from "../../shared/ui/push-button";
import { AlertLayout } from "./alert-layout";

const meta = {
  title: "widgets/alerts/AlertLayout",
  component: AlertLayout,
  decorators: [onDialog(380)],
  args: {
    title: "設定を書き出せません",
    message: "書き出す内容を作れませんでした。",
    children: (
      <PushButton isDefault onClick={fn()}>
        OK
      </PushButton>
    ),
  },
} satisfies Meta<typeof AlertLayout>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Single: Story = {};

/** 右から、既定のボタンを先頭にして並べる */
export const TwoButtons: Story = {
  args: {
    title: "設定を置き換えますか?",
    message:
      "現在のチャンネルとクエリを置き換えます。この操作は取り消せません。",
    children: (
      <>
        <PushButton onClick={fn()}>キャンセル</PushButton>
        <PushButton isDefault onClick={fn()}>
          置き換える
        </PushButton>
      </>
    ),
  },
};

/** 説明は、改行を保ち、長い語は折り返す */
export const LongMessage: Story = {
  args: {
    message:
      "1行目\n2行目\n\nhttps://example.test/a/very/long/path/that/does/not/break/by/itself/and/needs/to/wrap/somewhere",
  },
};
