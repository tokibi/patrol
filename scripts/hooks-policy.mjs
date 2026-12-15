// The rule for which commands Git hooks and CI may call, and for which changes count as docs only. Used by check-hooks.mjs and verify-staged.mjs
import { posix } from "node:path";

const HOOK_COMMAND = "exec pnpm verify:staged";

// The patterns follow the syntax of paths-ignore in GitHub Actions: * does not cross /, so *.md matches the root only
const DOCS_PATHS = ["*.md", "docs/**", "LICENSE"];

export const isDocsOnly = (paths) =>
  paths.every((path) => DOCS_PATHS.some((pattern) => posix.matchesGlob(path, pattern)));

// Commands allowed in a run: of ci.yml. The checks themselves are collected in pnpm verify
const CI_COMMANDS = new Set([
  "rustup toolchain install",
  "pnpm install --frozen-lockfile",
  "pnpm verify",
]);

const ADVICE =
  "Add a new check to the scripts in package.json. Hooks and CI call only pnpm verify (the hook through pnpm verify:staged)";

/** Takes the list of file names in .githooks/ and returns a violation for each file other than pre-commit */
export const hookFileViolations = (names) =>
  names
    .filter((name) => name !== "pre-commit")
    .map((name) => `.githooks/${name}: do not add a hook other than pre-commit. ${ADVICE}`);

/** Extracts the commands from the body of pre-commit, without comments and blank lines (the shebang is removed as a comment too) */
const commandsOf = (text) =>
  text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "" && !line.startsWith("#"));

/** Checks that the only command in pre-commit is the single line exec pnpm verify:staged */
export const preCommitViolations = (text) => {
  const commands = commandsOf(text);
  if (commands.length === 1 && commands[0] === HOOK_COMMAND) {
    return [];
  }
  return [
    `.githooks/pre-commit: the only command must be the single line "${HOOK_COMMAND}" (now ${commands.length} lines). ${ADVICE}`,
  ];
};

/** Extracts the run: lines of ci.yml. A block (run: | or run: >) cannot be read, so it is returned as is and counts as a violation */
const runCommandsOf = (text) =>
  text
    .split("\n")
    .map((line) => /^\s*(?:-\s+)?run:\s*(.*?)\s*$/u.exec(line))
    .filter((match) => match !== null)
    .map((match) => match[1]);

const pathsIgnoreOf = (text) =>
  text
    .split("\n")
    .map((line) => /^\s*paths-ignore:\s*(.*?)\s*$/u.exec(line))
    .filter((match) => match !== null)
    .map((match) => match[1]);

const isDocsList = (value) => {
  try {
    return JSON.stringify(JSON.parse(value)) === JSON.stringify(DOCS_PATHS);
  } catch {
    return false;
  }
};

/** Checks that every run: in ci.yml is an allowed command, and that every paths-ignore: is the one-line list of DOCS_PATHS */
export const ciViolations = (text) => [
  ...runCommandsOf(text)
    .filter((command) => !CI_COMMANDS.has(command))
    .map(
      (command) =>
        `.github/workflows/ci.yml: run: ${command} is not allowed. ${ADVICE} (allowed: ${[...CI_COMMANDS].join(" / ")})`,
    ),
  ...pathsIgnoreOf(text)
    .filter((value) => !isDocsList(value))
    .map(
      () =>
        `.github/workflows/ci.yml: paths-ignore must be the one-line list ${JSON.stringify(DOCS_PATHS)}, the paths the pre-commit hook skips (DOCS_PATHS in scripts/hooks-policy.mjs)`,
    ),
];
