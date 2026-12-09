/**
 * リンタとフォーマッタの対象にしないパス。
 * Swift 版（App/・Core/）、spike、ビルドの出力、生成物（ts-rs の TS の型は scripts/check-bindings.sh が検証する）を除く。
 * ultracite の既定（node_modules・dist・build・generated など）に足す
 */
export const IGNORE_PATTERNS = [
  "App/**",
  "Core/**",
  "spike/**",
  "docs/**",
  "tasks/**",
  "scripts/**",
  "Patrol.xcodeproj/**",
  "project.yml",
  "target/**",
  "dist-web/**",
  "src-tauri/gen/**",
  "src-tauri/target/**",
  "*.md",
  ".claude/**",
  ".impeccable/**",
  ".interface-design/**",
  ".github/workflows/release.yml",
  ".github/workflows/spike-tauri.yml",
];
