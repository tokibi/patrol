import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { onChrome } from "../../shared/storybook/surfaces";
import { NavRow } from "./nav-row";

const meta = {
  title: "widgets/sidebar/NavRow",
  component: NavRow,
  decorators: [
    onChrome(80),
    (Story) => (
      <div className="flex w-[224px] flex-col">
        <Story />
      </div>
    ),
  ],
  args: { title: "設定", symbol: "gearshape", selected: false, onClick: fn() },
} satisfies Meta<typeof NavRow>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

/** 選択中は面が付く */
export const Selected: Story = { args: { selected: true } };
