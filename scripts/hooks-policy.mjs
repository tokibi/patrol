// Git フックと CI が呼び出してよいコマンドの規則。check-hooks.mjs から使う
const HOOK_COMMAND = "exec pnpm verify";

// ci.yml の run: に書いてよいコマンド。検証そのものは pnpm verify に集める
const CI_COMMANDS = new Set([
  "rustup toolchain install",
  "pnpm install --frozen-lockfile",
  "pnpm verify",
]);

const ADVICE =
  "新しい検査は package.json の scripts に足し、フックと CI は pnpm verify だけを呼び出す";

/** .githooks/ のファイル名の一覧を受け取り、pre-commit 以外があれば違反を返す */
export const hookFileViolations = (names) =>
  names
    .filter((name) => name !== "pre-commit")
    .map((name) => `.githooks/${name}: pre-commit 以外のフックは置かない。${ADVICE}`);

/** pre-commit の本文から、コメントと空行を除いた命令を取り出す（シバンもコメントとして除かれる） */
const commandsOf = (text) =>
  text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "" && !line.startsWith("#"));

/** pre-commit の命令が exec pnpm verify の1行だけか確認する */
export const preCommitViolations = (text) => {
  const commands = commandsOf(text);
  if (commands.length === 1 && commands[0] === HOOK_COMMAND) {
    return [];
  }
  return [
    `.githooks/pre-commit: 命令は「${HOOK_COMMAND}」の1行だけにする（今は ${commands.length} 行）。${ADVICE}`,
  ];
};

/** ci.yml の run: の行を取り出す。ブロック（run: | や run: >）は中身を読めないので、そのまま返して違反にする */
const runCommandsOf = (text) =>
  text
    .split("\n")
    .map((line) => /^\s*(?:-\s+)?run:\s*(.*?)\s*$/u.exec(line))
    .filter((match) => match !== null)
    .map((match) => match[1]);

/** ci.yml の run: がすべて許可したコマンドか確認する */
export const ciViolations = (text) =>
  runCommandsOf(text)
    .filter((command) => !CI_COMMANDS.has(command))
    .map(
      (command) =>
        `.github/workflows/ci.yml: run: ${command} は許可されていない。${ADVICE}（許可: ${[...CI_COMMANDS].join(" / ")}）`,
    );
