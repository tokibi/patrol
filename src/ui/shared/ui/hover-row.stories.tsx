import type { Meta, StoryObj } from "@storybook/react-vite";

import { onCard } from "../storybook/surfaces";
import { HoverRow } from "./hover-row";

const meta = {
  title: "shared/ui/HoverRow",
  component: HoverRow,
  decorators: [onCard(120)],
  args: { jumpKey: "query-1", children: null },
} satisfies Meta<typeof HoverRow>;

export default meta;
type Story = StoryObj<typeof meta>;

/** A surface appears when the pointer is over it. Clicking the row does not open a URL */
export const Row: Story = {
  render: (args) => (
    <div className="w-[360px] p-1.5">
      <HoverRow {...args}>
        <div className="text-title">検索結果のページネーションを置き換える</div>
        <div className="text-meta text-ink-secondary">acme/widgets #412</div>
      </HoverRow>
    </div>
  ),
};
