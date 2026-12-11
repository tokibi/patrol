// コアが UI に渡す型(ts-rs の生成物)の規則。check-view-bools.mjs から使う。
// 1つのオブジェクト型に can で始まる真偽値を2つ以上並べない。canArchive と canUnarchive のように、
// 同時に true にならない組み合わせが書けてしまうため。UI に出す操作は enum 1つで表す
const CAN_FIELD = /\b(can[A-Z]\w*): boolean\b/g;

/** 生成された TS の本文から、コメントを除いた、入れ子のないオブジェクト型の本文を取り出す */
const objectLiterals = (text) =>
  text
    .replaceAll(/\/\*[\s\S]*?\*\//g, "")
    .replaceAll(/\/\/.*$/gm, "")
    .match(/\{[^{}]*\}/g) ?? [];

/** 1つの生成ファイルの名前と本文を受け取り、can の真偽値が2つ以上あるオブジェクト型ごとに違反を返す */
export const viewBoolViolations = (name, text) =>
  objectLiterals(text)
    .map((literal) => [...literal.matchAll(CAN_FIELD)].map((match) => match[1]))
    .filter((fields) => fields.length > 1)
    .map(
      (fields) =>
        `${name}: ${fields.join("、")} が1つの型に並んでいる。同時に成り立たない組み合わせを書けないよう、どの操作を出すかを enum 1つにする(例: rowAction: "archive" | "unarchive")`
    );
