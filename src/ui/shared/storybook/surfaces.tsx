/**
 * ストーリーが、部品を載せる面。パネルの中と同じ背景に置くと、色の組み合わせが実際の見た目になる。
 * `decorators` に渡して使う
 */
import type { Decorator } from "@storybook/react-vite";

/** サイドバーの面(chrome色)。高さは、パネルの内側の高さに近い値 */
export const onChrome = (height = 560): Decorator => {
  const Chrome: Decorator = (Story) => (
    <div className="bg-chrome flex pt-2" style={{ height }}>
      <Story />
    </div>
  );
  return Chrome;
};

/** フィードやアクティビティの面。chrome色の枠の中に、panel色のカード */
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

/** ダイアログの内容の面。幅は、パネルの中のダイアログの幅 */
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
