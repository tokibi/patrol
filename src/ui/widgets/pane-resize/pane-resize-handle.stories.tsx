import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { PaneResizeHandle } from "./pane-resize-handle";

const meta = {
  title: "widgets/pane-resize/PaneResizeHandle",
  component: PaneResizeHandle,
  args: { name: "sidebarFeed", onDrag: fn(), onEnd: fn() },
  decorators: [
    // 見えないハンドルの場所を、ペインの境界の帯として見せる
    (Story) => (
      <div className="bg-chrome flex h-[160px] w-[420px]">
        <div className="bg-panel rounded-surface m-2 flex-1" />
        <div className="relative w-2 shrink-0">
          <Story />
        </div>
        <div className="bg-panel rounded-surface m-2 flex-1" />
      </div>
    ),
  ],
} satisfies Meta<typeof PaneResizeHandle>;

export default meta;
type Story = StoryObj<typeof meta>;

/** 帯の上でドラッグすると、累積の移動量が、描画のフレームごとに1回だけ `onDrag` に渡る。離すと `onEnd` */
export const Between: Story = {
  args: { className: "absolute inset-0" },
};
