/**
 * リンタとフォーマッタの対象にしないパス。
 * ビルドの出力、生成物（ts-rs の TS の型は scripts/check-bindings.sh が検証する）を除く。
 * ultracite の既定（node_modules・dist・build・generated など）に足す
 */
export const IGNORE_PATTERNS = [
  "docs/**",
  "tasks/**",
  "scripts/**",
  "target/**",
  "dist-web/**",
  "storybook-static/**",
  "src-tauri/gen/**",
  "src-tauri/target/**",
  "*.md",
  ".claude/**",
  ".impeccable/**",
  ".interface-design/**",
  ".github/workflows/release.yml",
];
