// The rule for which commands Git hooks and CI may call. Used by check-hooks.mjs
const HOOK_COMMAND = "exec pnpm verify";

// Commands allowed in a run: of ci.yml. The checks themselves are collected in pnpm verify
const CI_COMMANDS = new Set([
  "rustup toolchain install",
  "pnpm install --frozen-lockfile",
  "pnpm verify",
]);

const ADVICE =
  "Add a new check to the scripts in package.json. Hooks and CI call only pnpm verify";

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

/** Checks that the only command in pre-commit is the single line exec pnpm verify */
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

/** Checks that every run: in ci.yml is an allowed command */
export const ciViolations = (text) =>
  runCommandsOf(text)
    .filter((command) => !CI_COMMANDS.has(command))
    .map(
      (command) =>
        `.github/workflows/ci.yml: run: ${command} is not allowed. ${ADVICE} (allowed: ${[...CI_COMMANDS].join(" / ")})`,
    );
