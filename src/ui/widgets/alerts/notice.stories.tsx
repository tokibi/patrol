import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { dialogOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { Notice } from "./notice";

const notice = (name: string) => dialogOf(name, "notice").notice;

const meta = {
  title: "widgets/alerts/Notice",
  component: Notice,
  decorators: [onDialog(380)],
  args: { view: notice("notice-read-failed"), onAction: fn() },
} satisfies Meta<typeof Notice>;

export default meta;
type Story = StoryObj<typeof meta>;

export const FileReadFailed: Story = {};

export const FileWriteFailed: Story = {
  args: { view: notice("notice-write-failed") },
};

export const ExportFailed: Story = {
  args: { view: notice("notice-export-failed") },
};
