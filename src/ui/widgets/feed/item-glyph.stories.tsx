import type { Meta, StoryObj } from "@storybook/react-vite";

import { ItemGlyph, RowSymbol } from "./item-glyph";

const meta = {
  title: "widgets/feed/ItemGlyph",
  component: ItemGlyph,
  args: { tone: "text-ink-secondary" },
} satisfies Meta<typeof ItemGlyph>;

export default meta;
type Story = StoryObj<typeof meta>;

/** 行頭の記号の列。幅は18pxで、シェブロンの中心と縦に揃う */
export const Neutral: Story = {
  args: { children: <RowSymbol name="circle.dotted" /> },
};

export const Critical: Story = {
  args: {
    tone: "text-critical",
    children: <RowSymbol name="xmark.circle.fill" />,
  },
};

export const Faint: Story = {
  args: { tone: "text-ink-tertiary", children: <RowSymbol name="circle" /> },
};
