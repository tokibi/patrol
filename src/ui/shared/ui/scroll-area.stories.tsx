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

/** ネイティブのスクロールバーは隠し、スクロール中と、右端にポインタを近づけたときに、つまみが出る。出ている間はドラッグできる */
export const Scrolling: Story = { args: { children: <Lines count={40} /> } };

/** 開いた位置は末尾。このときは、つまみを出さない */
export const StartAtEnd: Story = {
  args: { startAtEnd: true, children: <Lines count={40} /> },
};

/** 収まるときは、つまみが出ない */
export const Fits: Story = { args: { children: <Lines count={3} /> } };
