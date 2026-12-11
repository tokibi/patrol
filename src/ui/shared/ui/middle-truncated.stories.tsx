import type { Meta, StoryObj } from "@storybook/react-vite";

import { MiddleTruncated } from "./middle-truncated";

const meta = {
  title: "shared/ui/MiddleTruncated",
  component: MiddleTruncated,
  decorators: [
    // What it measures is the parent's width
    (Story) => (
      <div className="text-body flex w-[260px]">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof MiddleTruncated>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Fits: Story = { args: { text: "CI / lint" } };

/** When it does not fit on one line, the middle becomes "…" */
export const Truncated: Story = {
  args: {
    text: "CI / build / very-long-workflow-name-that-needs-the-middle-to-be-truncated-by-the-layout",
  },
};

export const Japanese: Story = {
  args: {
    text: "ビルドとテストとリリースの準備をまとめて行うとても長いワークフローの名前",
  },
};
