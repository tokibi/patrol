import type { Meta, StoryObj } from "@storybook/react-vite";

import { ScrollArea } from "./scroll-area";

const meta = {
  title: "shared/ui/ScrollArea",
  component: ScrollArea,
  decorators: [
    (Story) => (
      <div className="border-separator flex h-[240px] w-[320px] flex-col border">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof ScrollArea>;

export default meta;
type Story = StoryObj<typeof meta>;

const Lines = ({ count }: { count: number }) => (
  <div className="text-body p-3">
    {Array.from({ length: count }, (_, index) => (
      <div className="py-1" key={index}>
        {index + 1}行目
      </div>
    ))}
  </div>
);

/** The native scrollbar is hidden, and the thumb appears while scrolling and when the pointer comes near the right edge. It can be dragged while shown */
export const Scrolling: Story = { args: { children: <Lines count={40} /> } };

/** It opens at the end. The thumb does not appear then */
export const StartAtEnd: Story = {
  args: { startAtEnd: true, children: <Lines count={40} /> },
};

/** When the content fits, the thumb does not appear */
export const Fits: Story = { args: { children: <Lines count={3} /> } };
