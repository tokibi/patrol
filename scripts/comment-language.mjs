// Extracts comments from source files and decides whether a comment is Japanese. Used by check-comment-language.mjs
// Japanese inside `backticks` or double quotes is allowed: a comment may quote Japanese UI copy.
const JAPANESE = /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}]/u;
const QUOTED = [/`[^`]*`/gu, /\u0022[^\u0022]*\u0022/gu, /\u201c[^\u201d]*\u201d/gu];

const newlineCount = (text) => (text.match(/\n/gu) ?? []).length;

const endOrLength = (source, index, length = 0) =>
  index === -1 ? source.length : index + length;

// A // comment starting at i. Returns { end, comments }
const readLineComment = (source, i, line) => {
  const end = endOrLength(source, source.indexOf("\n", i));
  return { end, comments: [{ line, text: source.slice(i, end).replace(/^\/\/[/!]?/u, "") }] };
};

// A /* */ comment starting at i, split into one entry per line
const readBlockComment = (source, i, line) => {
  const end = endOrLength(source, source.indexOf("*/", i + 2), 2);
  const body = source.slice(i + 2, Math.max(i + 2, end - 2));
  const comments = body.split("\n").map((text, index) => ({
    line: line + index,
    text: text.replace(/^\s*\*+/u, ""),
  }));
  return { end, comments };
};

// A Rust raw string r#"..."#. Finds the end with the same number of #. Returns null when it is not a raw string
const readRawString = (source, i) => {
  const opening = /^r(#*)\u0022/u.exec(source.slice(i, i + 12));
  if (!opening) {
    return null;
  }
  const close = `"${opening[1]}`;
  return endOrLength(source, source.indexOf(close, i + opening[0].length), close.length);
};

// The end of a quoted string (just after the closing quote)
const readQuoted = (source, i) => {
  let j = i + 1;
  while (j < source.length && source[j] !== source[i]) {
    j += source[j] === "\\" ? 2 : 1;
  }
  return j + 1;
};

// Outside a Rust string literal, ' starts a char literal such as 'x' or '\n', or a lifetime such as 'a
const readRustQuote = (source, i) => {
  const char = /^\u0027(?:\\[^\u0027]+|[^\\\u0027])\u0027/u.exec(source.slice(i, i + 12));
  return i + (char ? char[0].length : 1);
};

// In Rust, where to skip to from a non-comment position: past a raw string, a char literal (or lifetime) or a string
const skipRust = (source, i) => {
  const ch = source[i];
  const rawEnd = ch === "r" ? readRawString(source, i) : null;
  if (rawEnd !== null) {
    return rawEnd;
  }
  if (ch === "'") {
    return readRustQuote(source, i);
  }
  return ch === '"' ? readQuoted(source, i) : i + 1;
};

// Outside Rust, where to skip to from a non-comment position: past a string only (CSS has no template strings)
const skipQuoted = (source, i, ext) => {
  const ch = source[i];
  const quoted = ch === '"' || ch === "'" || (ch === "`" && ext !== ".css");
  return quoted ? readQuoted(source, i) : i + 1;
};

// From position i, returns where to skip to and the comments found
const readToken = (source, i, line, ext) => {
  const pair = source.slice(i, i + 2);
  if (ext !== ".css" && pair === "//") {
    return readLineComment(source, i, line);
  }
  if (pair === "/*") {
    return readBlockComment(source, i, line);
  }
  const end = ext === ".rs" ? skipRust(source, i) : skipQuoted(source, i, ext);
  return { end, comments: [] };
};

/**
 * Extracts the comments from source. A // or /* inside a string literal is not a comment.
 * Returns { line, text } entries. A block comment becomes one entry per line
 */
export const extractComments = (source, ext) => {
  const comments = [];
  let line = 1;
  let i = 0;
  while (i < source.length) {
    const { end, comments: found } = readToken(source, i, line, ext);
    comments.push(...found);
    line += newlineCount(source.slice(i, end));
    i = end;
  }
  return comments;
};

/** Whether a comment contains Japanese outside `backticks` and double quotes */
export const hasJapanese = (text) =>
  JAPANESE.test(QUOTED.reduce((rest, quoted) => rest.replaceAll(quoted, ""), text));

const QUOTED_STRING = /'[^']*'|"[^"]*"/gu;
const HASH_START = /(?:^|\s)#/u;

// Where the # comment of a line starts, or -1. Quoted strings are masked first, so a # inside them does not count
const hashIndex = (text) => {
  const masked = text.replaceAll(QUOTED_STRING, (quoted) => "_".repeat(quoted.length));
  const start = masked.search(HASH_START);
  return start < 0 ? -1 : masked.indexOf("#", start);
};

/**
 * Extracts the # comments from a TOML, YAML, shell or Makefile source, with their line numbers.
 * A # inside a word or inside quotes is not a comment, and the shebang line is skipped
 */
export const extractHashComments = (source) =>
  source
    .split("\n")
    .map((text, index) => ({ line: index + 1, text, at: hashIndex(text) }))
    .filter(({ line, text, at }) => at >= 0 && !(line === 1 && text.startsWith("#!")))
    .map(({ line, text, at }) => ({ line, text: text.slice(at + 1) }));
