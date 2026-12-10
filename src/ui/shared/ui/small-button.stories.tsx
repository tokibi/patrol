import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { SmallButton } from "./small-button";
import { SymbolIcon } from "./symbol-icon";

const meta = {
  title: "shared/ui/SmallButton",
  component: SmallButton,
  args: { onClick: fn(), children: "再試行" },
} satisfies Meta<typeof SmallButton>;

export default meta;
type Story = StoryObj<typeof meta>;

/** 文字だけのボタン(再試行、修正) */
export const Label: Story = {};

/** コマンドをコピーするボタン。中身が自分の文字スタイルを持つ */
export const Content: Story = {
  args: {
    variant: "content",
    title: "クリックしてコマンドをコピー",
    children: (
      <>
        <span className="text-micro font-mono">
          <span className="text-ink-tertiary">$ </span>gh auth login
        </span>
        <span className="text-ink-tertiary flex items-center">
          <SymbolIcon name="doc.on.doc" size={10} />
        </span>
      </>
    ),
  },
};
