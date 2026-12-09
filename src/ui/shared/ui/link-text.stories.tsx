import type { Meta, StoryObj } from "@storybook/react-vite";

import { LinkText } from "./link-text";

const meta = {
  title: "shared/ui/LinkText",
  component: LinkText,
  args: {
    url: "https://github.com/acme/widgets",
    children: "acme/widgets",
  },
} satisfies Meta<typeof LinkText>;

export default meta;
type Story = StoryObj<typeof meta>;

/** ホバーで下線が出る。クリックは、ページ遷移の代わりにブラウザで開く操作(Actionsパネルの openUrl)になる */
export const Repository: Story = {};
