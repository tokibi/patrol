//! 設定ファイル用のYAMLの読み書き。
//!
//! Swift版はYams(libyaml)でYAMLを解析・生成している。ユーザーが版をまたいでファイルを持ち回るため、
//! 同じ入力から同じ解釈・同じバイト列になるよう、同じlibyaml由来のパーサとエミッタ(libyaml-safer)を使い、
//! その上にYamsの型解決(Resolver・Constructor)とComposerを移植している。

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use libyaml_safer::{
    Emitter, Encoding, Event, EventData, MappingStyle, Parser, ScalarStyle, SequenceStyle,
};
use regex::Regex;

const STR_TAG: &str = "tag:yaml.org,2002:str";
/// タグなし(`!`)。Yamsでは `.nonSpecific`。型解決ではstrに解決される
const NON_SPECIFIC_TAG: &str = "!";

// MARK: - ノード(Yams.Node)

pub type NodeRef = Rc<Node>;

/// YAMLのノード。エイリアスは参照先のノードを共有する(Yamsと同じく、エイリアスの数だけ複製しない)
#[derive(Debug)]
pub enum Node {
    Scalar(Scalar),
    Sequence(Sequence),
    Mapping(Mapping),
}

#[derive(Debug)]
pub struct Scalar {
    pub value: String,
    /// 明示されたタグ。引用符付き・ブロックスカラーでタグがないものは、libyamlがstrとして扱う
    tag: Option<String>,
    /// プレーンスカラーか(`"x"` `'x'` `|` `>` ではない)
    plain: bool,
    pub line: usize,
}

#[derive(Debug)]
pub struct Sequence {
    pub items: Vec<NodeRef>,
    pub line: usize,
}

#[derive(Debug)]
pub struct Mapping {
    pub pairs: Vec<(NodeRef, NodeRef)>,
    pub line: usize,
}

impl Node {
    /// ノードの位置(1始まりの行番号)。エイリアスは参照先の位置
    pub fn line(&self) -> usize {
        match self {
            Self::Scalar(scalar) => scalar.line,
            Self::Sequence(sequence) => sequence.line,
            Self::Mapping(mapping) => mapping.line,
        }
    }

    pub fn as_scalar(&self) -> Option<&Scalar> {
        match self {
            Self::Scalar(scalar) => Some(scalar),
            _ => None,
        }
    }

    pub fn as_sequence(&self) -> Option<&Sequence> {
        match self {
            Self::Sequence(sequence) => Some(sequence),
            _ => None,
        }
    }

    pub fn as_mapping(&self) -> Option<&Mapping> {
        match self {
            Self::Mapping(mapping) => Some(mapping),
            _ => None,
        }
    }

    /// 空の値(`key:` / `null` / `~`)。プレーンスカラーだけが対象で、`'null'` や `''` は文字列
    pub fn is_null(&self) -> bool {
        self.as_scalar().is_some_and(|scalar| {
            scalar.plain && matches!(scalar.value.as_str(), "" | "~" | "null" | "Null" | "NULL")
        })
    }

    /// YAML 1.1の真偽値(`true` / `yes` / `on` と `false` / `no` / `off`。大文字小文字は問わない)。
    /// strのタグが付いた値(引用符付きなど)は真偽値として読まない
    pub fn as_bool(&self) -> Option<bool> {
        let scalar = self.as_scalar()?;
        if scalar.tag.as_deref() == Some(STR_TAG) {
            return None;
        }
        match scalar.value.to_lowercase().as_str() {
            "true" | "yes" | "on" => Some(true),
            "false" | "no" | "off" => Some(false),
            _ => None,
        }
    }

    /// 整数。プレーンスカラーだけが対象で、`0x` `0b` `0o` `0` 始まり・`_` 区切り・60進数も読む
    pub fn as_int(&self) -> Option<i64> {
        let scalar = self.as_scalar()?;
        if !scalar.plain {
            return None;
        }
        construct_int(&scalar.value)
    }
}

/// Yamsの `Int.construct(from:)`
fn construct_int(text: &str) -> Option<i64> {
    let text = text.replace('_', "");
    if text == "0" {
        return Some(0);
    }
    let negative = text.starts_with('-');
    let sign_prefix = if negative { "-" } else { "" };
    let has_sign = negative || text.starts_with('+');
    let unsigned = if has_sign { &text[1..] } else { text.as_str() };
    for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8), ("0", 8)] {
        if let Some(digits) = unsigned.strip_prefix(prefix) {
            return i64::from_str_radix(&format!("{sign_prefix}{digits}"), radix).ok();
        }
    }
    if unsigned.contains(':') {
        return sexagesimal(&text);
    }
    text.parse().ok()
}

/// 60進数(`1:30` = 90)
fn sexagesimal(text: &str) -> Option<i64> {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let mut value: i64 = 0;
    for component in digits.split(':') {
        let digit: i64 = component.parse().ok()?;
        value = value.checked_mul(60)?.checked_add(digit)?;
    }
    Some(sign * value)
}

// MARK: - 型解決(Yams.Resolver)

/// 暗黙のタグを決める規則。Yamsの `Resolver.default` と同じパターンを、同じ順に評価する
fn resolver_rules() -> &'static [(&'static str, Regex)] {
    static RULES: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    RULES.get_or_init(|| {
        let rules: [(&str, &str); 7] = [
            (
                "bool",
                "yes|Yes|YES|no|No|NO|true|True|TRUE|false|False|FALSE|on|On|ON|off|Off|OFF",
            ),
            (
                "int",
                r"[-+]?0b[0-1_]+|[-+]?0o?[0-7_]+|[-+]?(?:0|[1-9][0-9_]*)|[-+]?0x[0-9a-fA-F_]+|[-+]?[1-9][0-9_]*(?::[0-5]?[0-9])+",
            ),
            (
                "float",
                r"[-+]?(?:[0-9][0-9_]*)(?:\.[0-9_]*)?(?:[eE][-+]?[0-9]+)?|\.[0-9_]+(?:[eE][-+][0-9]+)?|[-+]?[0-9][0-9_]*(?::[0-5]?[0-9])+\.[0-9_]*|[-+]?\.(?:inf|Inf|INF)|\.(?:nan|NaN|NAN)",
            ),
            ("merge", "<<"),
            ("null", "~|null|Null|NULL|"),
            (
                "timestamp",
                r"[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]|[0-9][0-9][0-9][0-9]-[0-9][0-9]?-[0-9][0-9]?(?:[Tt]|[ \t]+)[0-9][0-9]?:[0-9][0-9]:[0-9][0-9](?:\.[0-9]*)?(?:[ \t]*(?:Z|[-+][0-9][0-9]?(?::[0-9][0-9])?))?",
            ),
            ("value", "="),
        ];
        rules
            .into_iter()
            .map(|(tag, pattern)| {
                // YamsはNSRegularExpression(ICU)の `^...$` を使う。ICUの `$` は入力末尾に加えて、
                // 末尾の改行(\n \v \f \r \u0085     \r\n)の直前にもマッチするため、同じ振る舞いにする
                let anchored = format!(
                    r"^(?:{pattern})(?:\r\n|[\n\x0B\x0C\r\x{{85}}\x{{2028}}\x{{2029}}])?\z"
                );
                let regex = Regex::new(&anchored)
                    .unwrap_or_else(|_| unreachable!("固定パターンは常にコンパイルできる"));
                (tag, regex)
            })
            .collect()
    })
}

/// 暗黙のタグ名(`bool` `int` ...)。どの規則にも合わなければ `str`
fn implicit_tag(value: &str) -> &'static str {
    resolver_rules()
        .iter()
        .find(|(_, regex)| regex.is_match(value))
        .map_or("str", |(tag, _)| tag)
}

/// 文字列が、別の型として読み戻されるか(書き出すときに引用符で囲む必要があるか)
pub fn needs_quoting(value: &str) -> bool {
    implicit_tag(value) != "str"
}

impl Scalar {
    /// 解決済みのタグ名。明示タグがあればそれ、なければ値から決める
    fn resolved_tag(&self) -> String {
        match self.tag.as_deref() {
            None => format!("tag:yaml.org,2002:{}", implicit_tag(&self.value)),
            Some(NON_SPECIFIC_TAG) => STR_TAG.to_owned(),
            Some(tag) => tag.to_owned(),
        }
    }
}

/// Yamsの `Node` の等価性(重複キーの検出に使う)。スカラーは文字列と解決済みのタグで比べる
fn nodes_equal(lhs: &Node, rhs: &Node) -> bool {
    match (lhs, rhs) {
        (Node::Scalar(lhs), Node::Scalar(rhs)) => {
            lhs.value == rhs.value && lhs.resolved_tag() == rhs.resolved_tag()
        }
        (Node::Sequence(lhs), Node::Sequence(rhs)) => {
            lhs.items.len() == rhs.items.len()
                && lhs
                    .items
                    .iter()
                    .zip(&rhs.items)
                    .all(|(lhs, rhs)| nodes_equal(lhs, rhs))
        }
        (Node::Mapping(lhs), Node::Mapping(rhs)) => {
            lhs.pairs.len() == rhs.pairs.len()
                && lhs
                    .pairs
                    .iter()
                    .zip(&rhs.pairs)
                    .all(|(lhs, rhs)| nodes_equal(&lhs.0, &rhs.0) && nodes_equal(&lhs.1, &rhs.1))
        }
        _ => false,
    }
}

// MARK: - 読み込み(Yams.Parser)

/// YAMLの読み込みエラー
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// 構文エラーなど。`line` は1始まり(位置を持たないエラーはNone)
    Syntax {
        line: Option<usize>,
        problem: String,
    },
    /// 同じマッピングに重複したキーがある。`line` は重複したキーのうち最初のものの行
    DuplicateKeys { line: usize, keys: Vec<String> },
}

/// 最初のドキュメントの根ノードを返す。空(コメントのみを含む)ならNone。
/// ドキュメントが複数あればエラー
///
/// libyaml-saferのスキャナは、二重引用符の中で入力が `\` で終わっていると(本物のlibyamlはNUL終端で
/// 「未知のエスケープ」のエラーにする)パニックする。ユーザーのファイルでコアが落ちないよう、
/// パニックはエラーに変換する。末尾が `\` の場合は、空白を足して読み直す(未終了の文字列のエラーになり、
/// エラーの行は本物と同じ最終行になる)
pub fn compose(text: &str) -> Result<Option<NodeRef>, ReadError> {
    let internal_error = || ReadError::Syntax {
        line: None,
        problem: "internal parser error".to_owned(),
    };
    if let Ok(result) = std::panic::catch_unwind(|| compose_unguarded(text)) {
        return result;
    }
    if !text.ends_with('\\') {
        return Err(internal_error());
    }
    let padded = format!("{text} ");
    std::panic::catch_unwind(|| compose_unguarded(&padded))
        .unwrap_or_else(|_| Err(internal_error()))
}

fn compose_unguarded(text: &str) -> Result<Option<NodeRef>, ReadError> {
    let mut input = text.as_bytes();
    let mut parser = Parser::new();
    // Yamsと同じく、エンコーディングはUTF-8で固定する(BOMによる自動判定はしない)。
    // 行頭のBOMはスキャナが読み飛ばす(このとき桁が1進むため、BOMの直後にプレーンスカラーが続くと
    // 構文エラーになる。本物のlibyamlと同じ振る舞い)
    parser.set_encoding(Encoding::Utf8);
    parser.set_input_string(&mut input);
    let mut composer = Composer {
        parser,
        anchors: HashMap::new(),
    };
    composer.parse()?; // STREAM-STARTを捨てる
    if matches!(composer.parse()?.data, EventData::StreamEnd) {
        return Ok(None);
    }
    let first = composer.parse()?;
    let root = composer.load_node(first)?;
    composer.parse()?; // DOCUMENT-ENDを捨てる
    let next = composer.parse()?;
    if !matches!(next.data, EventData::StreamEnd) {
        return Err(ReadError::Syntax {
            line: Some(line_of(&next)),
            problem: "but found another document".to_owned(),
        });
    }
    Ok(Some(root))
}

fn line_of(event: &Event) -> usize {
    event.start_mark.line as usize + 1
}

struct Composer<'a, 'b> {
    parser: Parser<&'a mut &'b [u8]>,
    /// アンカー名からノードへ。同じ名前は後のものが前のものを隠す
    anchors: HashMap<String, NodeRef>,
}

impl Composer<'_, '_> {
    fn parse(&mut self) -> Result<Event, ReadError> {
        self.parser.parse().map_err(|error| ReadError::Syntax {
            // 位置を持つエラー(scanner / parser / composer)は問題の位置の行、readerエラーは行なし
            line: error.problem_mark().map(|mark| mark.line as usize + 1),
            problem: error.problem().to_owned(),
        })
    }

    fn register(&mut self, anchor: Option<String>, node: &NodeRef) {
        if let Some(anchor) = anchor {
            self.anchors.insert(anchor, Rc::clone(node));
        }
    }

    fn load_node(&mut self, event: Event) -> Result<NodeRef, ReadError> {
        let line = line_of(&event);
        match event.data {
            EventData::Alias { anchor } => {
                self.anchors
                    .get(&anchor)
                    .cloned()
                    .ok_or_else(|| ReadError::Syntax {
                        line: Some(line),
                        problem: "found undefined alias".to_owned(),
                    })
            }
            EventData::Scalar {
                anchor,
                tag,
                value,
                quoted_implicit,
                style,
                ..
            } => {
                let tag = if quoted_implicit {
                    Some(STR_TAG.to_owned())
                } else {
                    tag
                };
                // Yamsはスカラーの値を `String(bytes:encoding: .utf8)` で作り、Foundationが先頭のBOMを落とす
                let value = value
                    .strip_prefix('\u{FEFF}')
                    .map_or(value.clone(), str::to_owned);
                let node = Rc::new(Node::Scalar(Scalar {
                    value,
                    tag,
                    plain: style == ScalarStyle::Plain,
                    line,
                }));
                self.register(anchor, &node);
                Ok(node)
            }
            EventData::SequenceStart { anchor, .. } => {
                let mut items = Vec::new();
                let mut next = self.parse()?;
                while !matches!(next.data, EventData::SequenceEnd) {
                    items.push(self.load_node(next)?);
                    next = self.parse()?;
                }
                let node = Rc::new(Node::Sequence(Sequence { items, line }));
                self.register(anchor, &node);
                Ok(node)
            }
            EventData::MappingStart { anchor, .. } => {
                let mut pairs = Vec::new();
                let mut next = self.parse()?;
                while !matches!(next.data, EventData::MappingEnd) {
                    let key = self.load_node(next)?;
                    let value_event = self.parse()?;
                    let value = self.load_node(value_event)?;
                    pairs.push((key, value));
                    next = self.parse()?;
                }
                check_duplicates(&pairs)?;
                let node = Rc::new(Node::Mapping(Mapping { pairs, line }));
                self.register(anchor, &node);
                Ok(node)
            }
            _ => Err(ReadError::Syntax {
                line: None,
                problem: "did not find expected node content".to_owned(),
            }),
        }
    }
}

/// 重複したキーを検出する。複数ある場合は、文字列順で最初のキー(の最初の出現位置)の行を示す
fn check_duplicates(pairs: &[(NodeRef, NodeRef)]) -> Result<(), ReadError> {
    let mut groups: Vec<(&NodeRef, usize)> = Vec::new();
    for (key, _) in pairs {
        match groups.iter_mut().find(|(first, _)| nodes_equal(first, key)) {
            Some((_, count)) => *count += 1,
            None => groups.push((key, 1)),
        }
    }
    let mut duplicates: Vec<&NodeRef> = groups
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(key, _)| key)
        .collect();
    if duplicates.is_empty() {
        return Ok(());
    }
    // スカラー同士だけが順序を持つ(Yamsの `Node` の `<`)
    duplicates.sort_by(|lhs, rhs| match (lhs.as_scalar(), rhs.as_scalar()) {
        (Some(lhs), Some(rhs)) => lhs.value.cmp(&rhs.value),
        _ => std::cmp::Ordering::Equal,
    });
    Err(ReadError::DuplicateKeys {
        line: duplicates[0].line(),
        keys: duplicates
            .iter()
            .map(|key| {
                key.as_scalar().map_or_else(
                    || "<uncovertable>".to_owned(),
                    |scalar| scalar.value.clone(),
                )
            })
            .collect(),
    })
}

// MARK: - 書き出し(Yams.Emitter)

/// ブロック形式のYAMLを書き出す。スカラーのスタイル(プレーン・引用符)は、Yamsと同じくlibyamlが決める
pub struct YamlWriter<'a> {
    emitter: Emitter<'a>,
}

type WriteResult = Result<(), String>;

/// `YamlWriter` の出力をテキストにする。
///
/// libyaml-saferは、本物のlibyaml 0.2.5と違って、U+10000以上の文字(絵文字など)を印字可能として
/// そのまま書き出す。本物は `\U0001F600` のようにエスケープするため、バイト列を揃えるために置き換える。
/// この文字を含む文字列は [`YamlWriter::text`] が必ず二重引用符で書くため、出力中のこの文字は
/// すべて二重引用符の中にあり、エスケープして構文は変わらない
pub fn into_text(output: Vec<u8>) -> Option<String> {
    let text = String::from_utf8(output).ok()?;
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if c.len_utf8() == 4 {
            escaped.push_str(&format!("\\U{:08X}", u32::from(c)));
        } else {
            escaped.push(c);
        }
    }
    Some(escaped)
}

impl<'a> YamlWriter<'a> {
    /// `output` に書き込む。インデントは2、折り返しなし、非ASCII文字はそのまま
    pub fn new(output: &'a mut Vec<u8>) -> Result<Self, String> {
        let mut emitter = Emitter::new();
        emitter.set_output_string(output);
        emitter.set_indent(2);
        emitter.set_width(-1);
        emitter.set_unicode(true);
        let mut writer = Self { emitter };
        writer.emit(Event::stream_start(Encoding::Utf8))?;
        writer.emit(Event::document_start(None, &[], true))?;
        Ok(writer)
    }

    fn emit(&mut self, event: Event) -> WriteResult {
        self.emitter
            .emit(event)
            .map_err(|error| error.problem().to_owned())
    }

    pub fn finish(mut self) -> WriteResult {
        self.emit(Event::document_end(true))?;
        self.emit(Event::stream_end())
    }

    pub fn begin_mapping(&mut self) -> WriteResult {
        self.emit(Event::mapping_start(None, None, true, MappingStyle::Any))
    }

    pub fn end_mapping(&mut self) -> WriteResult {
        self.emit(Event::mapping_end())
    }

    pub fn begin_sequence(&mut self) -> WriteResult {
        self.emit(Event::sequence_start(None, None, true, SequenceStyle::Any))
    }

    pub fn end_sequence(&mut self) -> WriteResult {
        self.emit(Event::sequence_end())
    }

    /// マッピングのキー。固定の語だけを渡す(引用符の判定はしない)
    pub fn key(&mut self, name: &str) -> WriteResult {
        self.scalar(name, ScalarStyle::Any)
    }

    /// 文字列。`true` や `123` のように別の型として読み戻される文字列は、単一引用符で囲む。
    /// U+10000以上の文字を含む文字列は二重引用符で囲む(本物のlibyaml 0.2.5は、これらを印字不可として
    /// 必ず二重引用符で書き、`\UXXXXXXXX` にエスケープする。エスケープは [`into_text`] が行う)
    pub fn text(&mut self, value: &str) -> WriteResult {
        let style = if value.chars().any(|c| c.len_utf8() == 4) {
            ScalarStyle::DoubleQuoted
        } else if needs_quoting(value) {
            ScalarStyle::SingleQuoted
        } else {
            ScalarStyle::Any
        };
        self.scalar(value, style)
    }

    pub fn flag(&mut self, value: bool) -> WriteResult {
        self.scalar(if value { "true" } else { "false" }, ScalarStyle::Any)
    }

    pub fn int(&mut self, value: i64) -> WriteResult {
        self.scalar(&value.to_string(), ScalarStyle::Any)
    }

    fn scalar(&mut self, value: &str, style: ScalarStyle) -> WriteResult {
        // タグは暗黙(プレーン・引用符のどちらでも省略可)として、出力には現れない
        self.emit(Event::scalar(None, None, value, true, true, style))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(text: &str) -> NodeRef {
        compose(text).unwrap().unwrap()
    }

    fn scalar_of(text: &str) -> NodeRef {
        root(text)
    }

    #[test]
    fn int_follows_the_yams_constructor() {
        let int = |text: &str| scalar_of(text).as_int();
        assert_eq!(int("1"), Some(1));
        assert_eq!(int("0"), Some(0));
        assert_eq!(int("+1"), Some(1));
        assert_eq!(int("-12"), Some(-12));
        assert_eq!(int("1_000"), Some(1000));
        assert_eq!(int("0x1F"), Some(31));
        assert_eq!(int("-0x10"), Some(-16));
        assert_eq!(int("0b101"), Some(5));
        assert_eq!(int("0o17"), Some(15));
        assert_eq!(int("017"), Some(15));
        assert_eq!(int("1:30"), Some(90));
        assert_eq!(int("-1:30"), Some(-90));
        assert_eq!(int("+1:00:00"), Some(3600));
        // 数として読めないもの
        assert_eq!(int("08"), None);
        assert_eq!(int("0x"), None);
        assert_eq!(int("one"), None);
        assert_eq!(int("1.5"), None);
        assert_eq!(int("1:xx"), None);
        assert_eq!(int("99999999999999999999"), None);
        // 引用符付きは文字列
        assert_eq!(scalar_of("\"1\"").as_int(), None);
        assert_eq!(scalar_of("'1'").as_int(), None);
        // 配列やマッピングは整数ではない
        assert_eq!(root("[1]").as_int(), None);
    }

    #[test]
    fn bool_is_case_insensitive_but_only_for_untagged_scalars() {
        let flag = |text: &str| scalar_of(text).as_bool();
        for text in ["true", "True", "TRUE", "tRuE", "yes", "Yes", "on", "ON"] {
            assert_eq!(flag(text), Some(true), "{text}");
        }
        for text in ["false", "False", "no", "No", "NO", "off", "Off", "oFF"] {
            assert_eq!(flag(text), Some(false), "{text}");
        }
        for text in ["y", "n", "1", "0", "ture", "t"] {
            assert_eq!(flag(text), None, "{text}");
        }
        assert_eq!(flag("\"true\""), None);
        assert_eq!(flag("'yes'"), None);
        assert_eq!(flag("!!str true"), None);
        assert_eq!(flag("!!bool yes"), Some(true));
        assert_eq!(root("[true]").as_bool(), None);
    }

    #[test]
    fn null_is_only_an_empty_or_null_looking_plain_scalar() {
        let nodes = root("[~, null, Null, NULL, '', 'null', \"~\", nULL, ]");
        let items = &nodes.as_sequence().unwrap().items;
        let nulls: Vec<bool> = items.iter().map(|item| item.is_null()).collect();
        assert_eq!(nulls, [true, true, true, true, false, false, false, false]);
        assert!(!root("[]").is_null());
        assert!(!root("{}").is_null());
    }

    #[test]
    fn strings_that_resolve_to_another_type_need_quotes() {
        for text in [
            "true",
            "No",
            "off",
            "123",
            "-1",
            "0x1F",
            "0b1",
            "017",
            "1_0",
            "1:30",
            "1.5",
            "1e3",
            ".5",
            ".inf",
            "-.INF",
            ".nan",
            "<<",
            "~",
            "null",
            "NULL",
            "",
            "=",
            "2024-01-01",
            "2024-1-1 1:00:00",
            "2024-01-01T10:00:00.5+09:00",
            "2024-01-01 10:00:00 Z",
        ] {
            assert!(needs_quoting(text), "{text:?}");
        }
        for text in [
            "tRue",
            "yep",
            "0x",
            "1.2.3",
            "12abc",
            "a1",
            "2024-01-0",
            "2024010a",
            "@me",
            "- x",
            "日本語",
            "NaN",
            "nan",
            "Null ",
            " true",
            "true ",
            "x\ntrue",
        ] {
            assert!(!needs_quoting(text), "{text:?}");
        }
    }

    #[test]
    fn a_trailing_line_break_does_not_hide_the_type() {
        // YamsはICUの正規表現を使い、`$` が末尾の改行の直前にもマッチする
        for text in [
            "true\n",
            "123\n",
            "null\n",
            "~\n",
            "2024-01-01\n",
            "\n",
            "true\r\n",
            "123\u{85}",
            "1\u{2028}",
        ] {
            assert!(needs_quoting(text), "{text:?}");
        }
        for text in ["true\n\n", "true\n ", "\n\n", "x\n"] {
            assert!(!needs_quoting(text), "{text:?}");
        }
    }

    #[test]
    fn writer_quotes_with_single_quotes_and_leaves_plain_text_alone() {
        let mut output = Vec::new();
        let mut writer = YamlWriter::new(&mut output).unwrap();
        writer.begin_sequence().unwrap();
        for text in ["true", "plain", "a: b", "日本語", "1行目\n2行目"] {
            writer.text(text).unwrap();
        }
        writer.flag(true).unwrap();
        writer.int(-3).unwrap();
        writer.end_sequence().unwrap();
        writer.finish().unwrap();

        assert_eq!(
            into_text(output).unwrap(),
            "- 'true'\n- plain\n- 'a: b'\n- 日本語\n- '1行目\n\n  2行目'\n- true\n- -3\n"
        );
    }

    #[test]
    fn astral_characters_are_escaped_in_double_quotes_like_libyaml() {
        let mut output = Vec::new();
        let mut writer = YamlWriter::new(&mut output).unwrap();
        writer.begin_mapping().unwrap();
        writer.key("name").unwrap();
        writer.text("😀 とBMP\u{FFFD}").unwrap();
        writer.key("other").unwrap();
        writer.text("𐀀").unwrap();
        writer.end_mapping().unwrap();
        writer.finish().unwrap();

        assert_eq!(
            into_text(output).unwrap(),
            "name: \"\\U0001F600 とBMP\u{FFFD}\"\nother: \"\\U00010000\"\n"
        );
    }

    #[test]
    fn compose_reports_one_based_lines() {
        let error = compose("a: 1\nb: [\nc: 2\n").unwrap_err();
        let ReadError::Syntax { line, .. } = error else {
            panic!("構文エラーのはず");
        };
        assert_eq!(line, Some(4));
        assert_eq!(root("a: 1\nb: 2\n").line(), 1);
        assert_eq!(root("\n\n- a\n").line(), 3);
    }

    #[test]
    fn compose_returns_none_for_empty_documents() {
        assert!(compose("").unwrap().is_none());
        assert!(compose("# コメントだけ\n").unwrap().is_none());
        assert!(compose("\n  \n").unwrap().is_none());
    }

    #[test]
    fn compose_rejects_a_second_document_at_its_start_line() {
        let ReadError::Syntax { line, problem } = compose("a: 1\n---\nb: 2\n").unwrap_err() else {
            panic!("構文エラーのはず");
        };
        assert_eq!(line, Some(2));
        assert!(problem.contains("another document"));
    }

    #[test]
    fn duplicate_keys_point_to_the_smallest_duplicated_key() {
        let ReadError::DuplicateKeys { line, keys } =
            compose("b: 1\na: 1\nb: 2\nc: 1\na: 2\n").unwrap_err()
        else {
            panic!("重複キーのはず");
        };
        // 文字列順で最初のキー(a)の、最初の出現の行
        assert_eq!(line, 2);
        assert_eq!(keys, ["a", "b"]);
        // 引用符の有無が違っても、同じ文字列は同じキー
        assert!(matches!(
            compose("a: 1\n'a': 2\n").unwrap_err(),
            ReadError::DuplicateKeys { line: 1, .. }
        ));
        // 型が違えば別のキー(1は整数、'1'は文字列)
        assert!(compose("1: a\n'1': b\n").is_ok());
        // 同じ構造のキー同士も重複(順序付きで比較する)
        assert!(matches!(
            compose("? [a, b]\n: 1\n? [a, b]\n: 2\n").unwrap_err(),
            ReadError::DuplicateKeys { line: 1, .. }
        ));
        assert!(compose("? [a, b]\n: 1\n? [b, a]\n: 2\n").is_ok());
        assert!(compose("? {a: 1}\n: 1\n? {a: 2}\n: 2\n").is_ok());
        assert!(matches!(
            compose("? {a: 1}\n: 1\n? {a: 1}\n: 2\n").unwrap_err(),
            ReadError::DuplicateKeys { .. }
        ));
    }

    #[test]
    fn aliases_share_the_anchored_node_and_report_its_line() {
        let document = root("a: &x\n  - 1\nb: *x\nc: &x\n  - 2\nd: *x\n");
        let pairs = &document.as_mapping().unwrap().pairs;
        let line_of_value = |index: usize| pairs[index].1.line();
        // アンカー付きのノードの位置は、アンカーの位置
        assert_eq!(line_of_value(0), 1);
        // 別名は、参照先の位置(行)を指す
        assert_eq!(line_of_value(1), 1);
        // 同じ名前のアンカーは後のものが前のものを隠す
        assert_eq!(line_of_value(3), 4);
        assert!(Rc::ptr_eq(&pairs[0].1, &pairs[1].1));
        assert!(matches!(
            compose("a: *missing\n").unwrap_err(),
            ReadError::Syntax { line: Some(1), .. }
        ));
    }

    #[test]
    fn a_leading_bom_is_skipped_but_shifts_the_column() {
        // 先頭のBOMの後にコメントが続けば読める。プレーンスカラーが続く場合は、本物のlibyamlと同じく桁がずれて構文エラー
        assert!(compose("\u{FEFF}# comment\na: 1\n").is_ok());
        assert!(compose("\u{FEFF}a: 1\nb: 2\n").is_err());
        // スカラーの先頭のBOMはYamsが落とす
        let document = root("a: \"\u{FEFF}x\"\n");
        let value = &document.as_mapping().unwrap().pairs[0].1;
        assert_eq!(value.as_scalar().unwrap().value, "x");
    }

    #[test]
    fn input_that_would_panic_libyaml_safer_becomes_an_error() {
        // 二重引用符の中で入力が `\` で終わる(本物のlibyamlは「未知のエスケープ」のエラー)。行は最終行
        for (text, line) in [
            ("a: \"x\\", 1),
            ("a: 1\nb: \"x\\", 2),
            ("a: 1\nb: \"x\\\\\\", 2),
        ] {
            let ReadError::Syntax { line: found, .. } = compose(text).unwrap_err() else {
                panic!("構文エラーのはず: {text:?}");
            };
            assert_eq!(found, Some(line), "{text:?}");
        }
        // 改行のないブロックスカラーで終わるファイル(libyaml-saferがパニックする)は、行なしのエラー
        assert!(matches!(
            compose("a: |\n  text").unwrap_err(),
            ReadError::Syntax { line: None, .. }
        ));
        // 改行があれば読める
        let document = root("a: |\n  text\n");
        assert_eq!(
            document.as_mapping().unwrap().pairs[0]
                .1
                .as_scalar()
                .unwrap()
                .value,
            "text\n"
        );
    }
}
