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

/** A text-only button (retry, fix) */
export const Label: Story = {};

/** A button that copies a command. Its content has its own text style */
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
