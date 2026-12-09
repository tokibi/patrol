import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { fn } from "storybook/test";

import { Switch } from "./switch";

const meta = {
  title: "shared/ui/Switch",
  component: Switch,
  args: { label: "ログイン時に自動起動", checked: false, onChange: fn() },
} satisfies Meta<typeof Switch>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Off: Story = {};

export const On: Story = { args: { checked: true } };

const Toggling = (props: Parameters<typeof Switch>[0]) => {
  const [checked, setChecked] = useState(props.checked);
  return (
    <Switch
      {...props}
      checked={checked}
      onChange={(next) => {
        setChecked(next);
        props.onChange(next);
      }}
    />
  );
};

/** クリックで切り替わる。実際のアプリでは、値はコアが持ち、切り替えは操作として渡す */
export const Interactive: Story = {
  render: (args) => <Toggling {...args} />,
};
