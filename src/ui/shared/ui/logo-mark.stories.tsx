import type { Meta, StoryObj } from "@storybook/react-vite";

import { LogoMark } from "./logo-mark";

const meta = {
  title: "shared/ui/LogoMark",
  component: LogoMark,
} satisfies Meta<typeof LogoMark>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Colored by `currentColor` */
export const Single: Story = { args: { className: "text-ink" } };

/** Has the same color as the text */
export const Tones: Story = {
  render: () => (
    <div className="flex items-center gap-4">
      <LogoMark className="text-ink" />
      <LogoMark className="text-ink-secondary" />
      <LogoMark className="text-ink-tertiary" />
    </div>
  ),
};
