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

/** On the sidebar (chrome) */
export const OnChrome: Story = { decorators: [onChrome(40)] };

/** On a feed card */
export const OnCard: Story = { decorators: [onCard(40)] };

/** A count with many digits */
export const Large: Story = { args: { count: 128 } };
