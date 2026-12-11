import type { Meta, StoryObj } from "@storybook/react-vite";

import { TitleLink } from "./title-link";

const meta = {
  title: "shared/ui/TitleLink",
  component: TitleLink,
  args: { url: "https://github.com/acme/widgets/pull/412" },
  decorators: [
    // What it measures is the parent's width
    (Story) => (
      <div className="flex w-[360px]">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof TitleLink>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Short: Story = { args: { text: "READMEの誤字を直す" } };

/** Up to two lines. The wrapping is matched to Core Text so the second line is not just one character */
export const TwoLines: Story = {
  args: {
    text: "検索結果のページネーションを無限スクロールに置き換えて、ブラウザの戻る操作でも位置を復元できるようにする",
  },
};

/** With three or more lines, the end of the second line is truncated */
export const Truncated: Story = {
  args: {
    text: "検索結果のページネーションを無限スクロールに置き換えて、ブラウザの戻る操作でも位置を復元できるようにして、さらにキーボードでの操作にも対応させ、スクリーンリーダーの読み上げも改善する",
  },
};

export const English: Story = {
  args: {
    text: "Upgrade build toolchain; migrate from webpack to vite and drop the legacy polyfills for old browsers",
  },
};

/** Such as a Draft PR, sunk one step */
export const Dimmed: Story = {
  args: { text: "Draft: リトライ間隔を指数バックオフにする", dimmed: true },
};
