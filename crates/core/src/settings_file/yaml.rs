//! Reading and writing YAML for the settings file.
//!
//! The Swift app parses and generates YAML with Yams (libyaml). Users carry files between versions, so to get
//! the same interpretation and the same bytes from the same input, this uses the parser and emitter derived from the same libyaml (libyaml-safer)
//! and ports Yams's type resolution (Resolver and Constructor) and Composer on top of it

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use libyaml_safer::{
    Emitter, Encoding, Event, EventData, MappingStyle, Parser, ScalarStyle, SequenceStyle,
};
use regex::Regex;

const STR_TAG: &str = "tag:yaml.org,2002:str";
/// No tag (`!`). It is `.nonSpecific` in Yams. Type resolution resolves it to str
const NON_SPECIFIC_TAG: &str = "!";

// MARK: - Node (Yams.Node)

pub type NodeRef = Rc<Node>;

/// A YAML node. An alias shares the node it refers to (as in Yams, it is not copied once per alias)
#[derive(Debug)]
pub enum Node {
    Scalar(Scalar),
    Sequence(Sequence),
    Mapping(Mapping),
}

#[derive(Debug)]
pub struct Scalar {
    pub value: String,
    /// The explicit tag. A quoted or block scalar without a tag is treated as str by libyaml
    tag: Option<String>,
    /// Whether it is a plain scalar (not `"x"` `'x'` `|` `>`)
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
    /// The node's position (1-based line number). An alias has the position of the node it refers to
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

    /// An empty value (`key:` / `null` / `~`). Only plain scalars count, and `'null'` and `''` are strings
    pub fn is_null(&self) -> bool {
        self.as_scalar().is_some_and(|scalar| {
            scalar.plain && matches!(scalar.value.as_str(), "" | "~" | "null" | "Null" | "NULL")
        })
    }

    /// A YAML 1.1 boolean (`true` / `yes` / `on` and `false` / `no` / `off`, case-insensitive).
    /// A value with a str tag (such as a quoted one) is not read as a boolean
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

    /// An integer. Only plain scalars count, and it also reads `0x` `0b` `0o` and `0`-prefixed forms, `_` separators and base 60
    pub fn as_int(&self) -> Option<i64> {
        let scalar = self.as_scalar()?;
        if !scalar.plain {
            return None;
        }
        construct_int(&scalar.value)
    }
}

/// Yams's `Int.construct(from:)`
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

/// Base 60 (`1:30` = 90)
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

// MARK: - Type resolution (Yams.Resolver)

/// The rules that decide the implicit tag. They evaluate the same patterns as Yams's `Resolver.default`, in the same order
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
                // Yams uses `^...$` of NSRegularExpression (ICU). The ICU `$` matches at the end of input and also
                // just before a trailing newline (\n \v \f \r \u0085     \r\n), so this behaves the same way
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

/// The implicit tag name (`bool` `int` ...). `str` if no rule matches
fn implicit_tag(value: &str) -> &'static str {
    resolver_rules()
        .iter()
        .find(|(_, regex)| regex.is_match(value))
        .map_or("str", |(tag, _)| tag)
}

/// Whether a string would be read back as another type (whether it needs quotes when written)
pub fn needs_quoting(value: &str) -> bool {
    implicit_tag(value) != "str"
}

impl Scalar {
    /// The resolved tag name. The explicit tag if there is one, otherwise decided from the value
    fn resolved_tag(&self) -> String {
        match self.tag.as_deref() {
            None => format!("tag:yaml.org,2002:{}", implicit_tag(&self.value)),
            Some(NON_SPECIFIC_TAG) => STR_TAG.to_owned(),
            Some(tag) => tag.to_owned(),
        }
    }
}

/// Equality of Yams's `Node` (used to detect duplicate keys). Scalars compare by string and resolved tag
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

// MARK: - Reading (Yams.Parser)

/// YAML read errors
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// Syntax errors and the like. `line` is 1-based (None for an error with no position)
    Syntax {
        line: Option<usize>,
        problem: String,
    },
    /// A key is duplicated in the same mapping. `line` is the line of the first of the duplicated keys
    DuplicateKeys { line: usize, keys: Vec<String> },
}

/// Returns the root node of the first document. None if it is empty (only comments).
/// Several documents are an error
///
/// The libyaml-safer scanner panics when the input ends with `\` inside double quotes (the real libyaml is NUL-terminated and
/// reports an "unknown escape" error). So that a user's file cannot crash the core,
/// the panic is converted to an error. If the input ends with `\`, it reads again with whitespace appended (this gives an unterminated string error,
/// and the error line is the last line, the same as the real one)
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
    // As in Yams, the encoding is fixed to UTF-8 (no automatic detection by BOM).
    // The scanner skips a BOM at the start of a line (this advances the column by 1, so a plain scalar right after the BOM
    // is a syntax error, the same as the real libyaml)
    parser.set_encoding(Encoding::Utf8);
    parser.set_input_string(&mut input);
    let mut composer = Composer {
        parser,
        anchors: HashMap::new(),
    };
    composer.parse()?; // Discards STREAM-START
    if matches!(composer.parse()?.data, EventData::StreamEnd) {
        return Ok(None);
    }
    let first = composer.parse()?;
    let root = composer.load_node(first)?;
    composer.parse()?; // Discards DOCUMENT-END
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
    /// From anchor name to node. A later node with the same name hides the earlier one
    anchors: HashMap<String, NodeRef>,
}

impl Composer<'_, '_> {
    fn parse(&mut self) -> Result<Event, ReadError> {
        self.parser.parse().map_err(|error| ReadError::Syntax {
            // An error with a position (scanner / parser / composer) gets the line of the problem, and a reader error gets no line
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
                // Yams builds the scalar value with `String(bytes:encoding: .utf8)`, and Foundation drops a leading BOM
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

/// Detects a duplicated key. When there are several, it points to the line of (the first occurrence of) the first key in string order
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
    // Only scalars have an order (Yams's `<` on `Node`)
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

// MARK: - Writing (Yams.Emitter)

/// Writes block-style YAML. As in Yams, libyaml decides the scalar style (plain or quoted)
pub struct YamlWriter<'a> {
    emitter: Emitter<'a>,
}

type WriteResult = Result<(), String>;

/// Turns the output of `YamlWriter` into text.
///
/// Unlike the real libyaml 0.2.5, libyaml-safer treats characters of U+10000 and above (such as emoji) as printable
/// and writes them as they are. The real one escapes them like `\U0001F600`, so this replaces them to make the bytes match.
/// A string containing such a character is always written in double quotes by [`YamlWriter::text`], so every one of these characters
/// in the output is inside double quotes, and escaping them does not change the syntax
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
    /// Writes to `output`. Indent of 2, no line folding, and non-ASCII characters as they are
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

    /// A mapping key. Pass only fixed words (no quoting decision is made)
    pub fn key(&mut self, name: &str) -> WriteResult {
        self.scalar(name, ScalarStyle::Any)
    }

    /// A string. A string that would be read back as another type, such as `true` or `123`, is wrapped in single quotes.
    /// A string containing a character of U+10000 or above is wrapped in double quotes (the real libyaml 0.2.5 treats these as non-printable and
    /// always writes them in double quotes, escaped as `\UXXXXXXXX`. [`into_text`] does the escaping)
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
        // The tag is implicit (it can be omitted for both plain and quoted), so it does not appear in the output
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
        // Things that cannot be read as a number
        assert_eq!(int("08"), None);
        assert_eq!(int("0x"), None);
        assert_eq!(int("one"), None);
        assert_eq!(int("1.5"), None);
        assert_eq!(int("1:xx"), None);
        assert_eq!(int("99999999999999999999"), None);
        // A quoted value is a string
        assert_eq!(scalar_of("\"1\"").as_int(), None);
        assert_eq!(scalar_of("'1'").as_int(), None);
        // Arrays and mappings are not integers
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
        // Yams uses ICU regular expressions, and `$` also matches just before a trailing newline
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
        // The line of the first occurrence of the first key (a) in string order
        assert_eq!(line, 2);
        assert_eq!(keys, ["a", "b"]);
        // The same string is the same key, with or without quotes
        assert!(matches!(
            compose("a: 1\n'a': 2\n").unwrap_err(),
            ReadError::DuplicateKeys { line: 1, .. }
        ));
        // A different type is a different key (1 is an integer, '1' is a string)
        assert!(compose("1: a\n'1': b\n").is_ok());
        // Keys with the same structure also count as duplicates (compared with order)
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
        // The position of a node with an anchor is the anchor's position
        assert_eq!(line_of_value(0), 1);
        // An alias points to the position (line) of the node it refers to
        assert_eq!(line_of_value(1), 1);
        // An anchor with the same name hides the earlier one
        assert_eq!(line_of_value(3), 4);
        assert!(Rc::ptr_eq(&pairs[0].1, &pairs[1].1));
        assert!(matches!(
            compose("a: *missing\n").unwrap_err(),
            ReadError::Syntax { line: Some(1), .. }
        ));
    }

    #[test]
    fn a_leading_bom_is_skipped_but_shifts_the_column() {
        // A comment after a leading BOM can be read. If a plain scalar follows, the column shifts and it is a syntax error, the same as the real libyaml
        assert!(compose("\u{FEFF}# comment\na: 1\n").is_ok());
        assert!(compose("\u{FEFF}a: 1\nb: 2\n").is_err());
        // Yams drops a BOM at the start of a scalar
        let document = root("a: \"\u{FEFF}x\"\n");
        let value = &document.as_mapping().unwrap().pairs[0].1;
        assert_eq!(value.as_scalar().unwrap().value, "x");
    }

    #[test]
    fn input_that_would_panic_libyaml_safer_becomes_an_error() {
        // The input ends with `\` inside double quotes (the real libyaml gives an "unknown escape" error). The line is the last line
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
        // A file ending in a block scalar with no newline (libyaml-safer panics on it) gives an error with no line
        assert!(matches!(
            compose("a: |\n  text").unwrap_err(),
            ReadError::Syntax { line: None, .. }
        ));
        // It can be read if there is a newline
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
