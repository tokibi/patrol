import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { dialogOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { QueryEditor } from "./query-editor";

const queryEditor = (name: string) => dialogOf(name, "queryEditor");

const meta = {
  title: "widgets/query-editor/QueryEditor",
  component: QueryEditor,
  // The same size as a dialog inside the panel (pages/panel/dialog-host.tsx)
  decorators: [onDialog(480, 480)],
  args: { view: queryEditor("query-form"), onAction: fn() },
} satisfies Meta<typeof QueryEditor>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Edit with the form */
export const Form: Story = {};

/** A state where the kind, involvement, labels and repository are filled in */
export const FormFilled: Story = {
  args: { view: queryEditor("query-form-filled") },
};

/** When there are several hosts, the host to fetch from can be chosen (a query that points to another host) */
export const OtherHost: Story = { args: { view: queryEditor("query-ghes") } };

/** When there is only one host, the host selection is not shown */
export const SingleHost: Story = {
  args: { view: queryEditor("query-one-host") },
};

/** A search query that the form cannot express is edited directly as a search query */
export const Raw: Story = { args: { view: queryEditor("query-raw") } };

/** Tried to return to the form from search query editing. A message says the form cannot express it */
export const RawWithHint: Story = {
  args: { view: queryEditor("query-raw-hint") },
};
