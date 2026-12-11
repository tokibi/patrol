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

/** An underline appears on hover. A click becomes the action to open in the browser (openUrl in the Actions panel) instead of page navigation */
export const Repository: Story = {};
