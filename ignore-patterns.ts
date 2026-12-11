/**
 * Paths that the linter and formatter skip.
 * Excludes build output and generated files (scripts/check-bindings.sh verifies the TS types from ts-rs).
 * Adds to the ultracite defaults (node_modules, dist, build, generated and so on)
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
