import type { Meta, StoryObj } from "@storybook/react-vite";

import { onCard, onChrome } from "../storybook/surfaces";
import { CountBadge } from "./count-badge";

const meta = {
  title: "shared/ui/CountBadge",
  component: CountBadge,
  decorators: [
    (Story) => (
      <div className="p-3">
        <Story />
      </div>
    ),
  ],
  args: { count: 6 },
} satisfies Meta<typeof CountBadge>;

export default meta;
type Story = StoryObj<typeof meta>;

/** サイドバー(chrome)の上 */
export const OnChrome: Story = { decorators: [onChrome(40)] };

/** フィードのカードの上 */
export const OnCard: Story = { decorators: [onCard(40)] };

/** 桁の多い件数 */
export const Large: Story = { args: { count: 128 } };
