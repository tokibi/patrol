import type { Meta, StoryObj } from "@storybook/react-vite";

import { SymbolIcon } from "./symbol-icon";

const meta = {
  title: "shared/ui/SymbolIcon",
  component: SymbolIcon,
  args: { name: "tray.full", size: 13, weight: "regular" },
} satisfies Meta<typeof SymbolIcon>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Colored by `currentColor`. The dev server makes the image from the system's SF symbol (not committed) */
export const Single: Story = {};

export const Sizes: Story = {
  render: (args) => (
    <div className="flex items-center gap-4">
      {[10, 12, 13, 18, 24].map((size) => (
        <SymbolIcon {...args} key={size} size={size} />
      ))}
    </div>
  ),
};

export const Weights: Story = {
  render: (args) => (
    <div className="flex items-center gap-4">
      {(
        ["ultralight", "light", "regular", "medium", "bold", "black"] as const
      ).map((weight) => (
        <SymbolIcon {...args} key={weight} size={18} weight={weight} />
      ))}
    </div>
  ),
};

/** Has the same color as the text */
export const Tones: Story = {
  render: (args) => (
    <div className="flex items-center gap-4">
      <SymbolIcon {...args} className="text-ink" />
      <SymbolIcon {...args} className="text-ink-secondary" />
      <SymbolIcon {...args} className="text-ink-tertiary" />
      <SymbolIcon {...args} className="text-critical" />
      <SymbolIcon {...args} className="text-caution" />
      <SymbolIcon {...args} className="text-positive" />
    </div>
  ),
};

/** The list of symbols the app uses */
export const Gallery: Story = {
  render: (args) => (
    <div className="text-ink-secondary grid grid-cols-6 gap-4">
      {[
        "tray.full",
        "bell.slash",
        "wrench.adjustable",
        "gearshape",
        "plus",
        "xmark",
        "arrow.clockwise",
        "chevron.left",
        "list.bullet.rectangle",
        "exclamationmark.triangle.fill",
        "clock",
        "wifi.slash",
        "xmark.circle.fill",
        "checkmark.circle",
        "circle.dotted",
        "circle",
      ].map((name) => (
        <div className="flex flex-col items-center gap-1" key={name}>
          <SymbolIcon {...args} name={name} size={18} />
          <span className="text-micro text-ink-tertiary">{name}</span>
        </div>
      ))}
    </div>
  ),
};
