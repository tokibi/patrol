import type { Meta, StoryObj } from "@storybook/react-vite";

import { ItemGlyph, RowSymbol } from "./item-glyph";

const meta = {
  title: "widgets/feed/ItemGlyph",
  component: ItemGlyph,
  args: { tone: "text-ink-secondary" },
} satisfies Meta<typeof ItemGlyph>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The column of symbols at the row start. It is 18px wide and lines up vertically with the center of the chevron */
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
