/**
 * The surfaces that stories place components on. Putting them on the same background as inside the panel makes the color combinations look as they really do.
 * Pass them to `decorators`
 */
import type { Decorator } from "@storybook/react-vite";

/** The sidebar surface (chrome color). The height is close to the inner height of the panel */
export const onChrome = (height = 560): Decorator => {
  const Chrome: Decorator = (Story) => (
    <div className="bg-chrome flex pt-2" style={{ height }}>
      <Story />
    </div>
  );
  return Chrome;
};

/** The surface for the feed and activity. A panel-colored card inside a chrome-colored frame */
export const onCard = (height = 560): Decorator => {
  const Card: Decorator = (Story) => (
    <div className="bg-chrome flex p-2 pt-0" style={{ height: height + 8 }}>
      <div className="bg-panel rounded-surface flex min-w-0 flex-1 pt-2">
        <Story />
      </div>
    </div>
  );
  return Card;
};

/** The surface for dialog content. The width is the dialog width inside the panel */
export const onDialog = (width: number, height?: number): Decorator => {
  const Dialog: Decorator = (Story) => (
    <div
      className="bg-panel rounded-dialog shadow-dialog relative overflow-hidden"
      style={{ width, height }}
    >
      <Story />
    </div>
  );
  return Dialog;
};
