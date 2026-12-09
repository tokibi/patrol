import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { fn } from "storybook/test";

import { dialogOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { SymbolPalette } from "./symbol-palette";

const { symbolPalette } = dialogOf("channel", "channelEditor");

const meta = {
  title: "widgets/channel-editor/SymbolPalette",
  component: SymbolPalette,
  decorators: [onDialog(480)],
  args: { symbols: symbolPalette, selected: "tray.full", onSelect: fn() },
} satisfies Meta<typeof SymbolPalette>;

export default meta;
type Story = StoryObj<typeof meta>;

/** 8列のグリッド。選択中は面が付く */
export const Default: Story = {};

const Selecting = (props: Parameters<typeof SymbolPalette>[0]) => {
  const [selected, setSelected] = useState(props.selected);
  return (
    <SymbolPalette
      {...props}
      onSelect={(symbol) => {
        setSelected(symbol);
        props.onSelect(symbol);
      }}
      selected={selected}
    />
  );
};

/** クリックで選択が移る。実際のアプリでは、選択はコアが持ち、操作として渡す */
export const Interactive: Story = {
  render: (args) => <Selecting {...args} />,
};
