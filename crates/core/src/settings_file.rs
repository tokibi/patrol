//! チャンネルとクエリのYAML設定ファイル(version 1)の書き出しと読み込み。

#[cfg(test)]
mod tests;
mod yaml;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::Hash;

use uuid::Uuid;

use crate::channels::ChannelConfig;
use crate::hosts::GitHubHost;
use crate::ids::{parse_uuid_string, uuid_string, ChannelId, HostId, IdGenerator, QueryId};
use crate::queries::QueryConfig;
use yaml::{Node, NodeRef, ReadError, YamlWriter};

/// 設定ファイルの読み書きで発生したエラー。特定の行に起因するエラーは、`line` に行番号(1始まり)を保持する
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsFileError {
    pub line: Option<usize>,
    pub message: String,
}

impl SettingsFileError {
    pub fn new(line: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

/// ユーザーに見せる文言(行番号があれば「N行目: 」を付ける)
impl fmt::Display for SettingsFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(formatter, "{line}行目: {}", self.message),
            None => formatter.write_str(&self.message),
        }
    }
}

impl std::error::Error for SettingsFileError {}

/// 設定ファイルから読み込んだ内容。保存形式(`ChannelConfig`・`QueryConfig`・`GitHubHost`)のまま返す
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedSettings {
    pub channels: Vec<ChannelConfig>,
    /// チャンネル順に平坦化したクエリ(保存形式)
    pub queries: Vec<QueryConfig>,
    /// 保存するホスト一覧(既存 + `added_hosts`)
    pub hosts: Vec<GitHubHost>,
    /// ファイルで参照されている未登録のホスト(確認ダイアログでの表示用)
    pub added_hosts: Vec<GitHubHost>,
}

// MARK: - Keys

/// マッピングで使えるキー。宣言順がエラーメッセージの「使用できるキー」の順になる
trait FieldKey: Copy + Eq + Hash + 'static {
    const ALL: &'static [Self];
    fn raw(self) -> &'static str;
}

macro_rules! field_keys {
    ($name:ident { $($variant:ident => $raw:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        enum $name { $($variant),+ }

        impl FieldKey for $name {
            const ALL: &'static [Self] = &[$(Self::$variant),+];

            fn raw(self) -> &'static str {
                match self { $(Self::$variant => $raw),+ }
            }
        }
    };
}

field_keys!(RootKey { Version => "version", Channels => "channels" });
field_keys!(ChannelKey {
    Id => "id",
    Name => "name",
    Symbol => "symbol",
    ShowInMenuBar => "showInMenuBar",
    Notify => "notify",
    Queries => "queries",
});
field_keys!(NotifyKey {
    NewMatch => "newMatch",
    CiChange => "ciChange",
    ReviewDecision => "reviewDecision",
    NewComment => "newComment",
});
field_keys!(QueryKey { Id => "id", Name => "name", Query => "query", Host => "host" });

const VERSION: i64 = 1;
const HEADER: &str = "# Patrol チャンネル・クエリ設定\n";

// MARK: - Export

/// `queries` のうち、所属チャンネルが `channels` に存在しないものは書き出さない
/// (アプリ上に表示されず、UIから修正できないため)。ホスト一覧に存在しないホストを参照するクエリは、
/// 取得先を特定できず、github.com として書き出すと意味が変わってしまうため、エラーにする
pub fn export(
    channels: &[ChannelConfig],
    queries: &[QueryConfig],
    hosts: &[GitHubHost],
) -> Result<String, SettingsFileError> {
    let mut output = Vec::new();
    {
        let generation_failed = |error: String| {
            SettingsFileError::new(None, format!("YAMLの生成に失敗しました({error})"))
        };
        let mut writer = YamlWriter::new(&mut output).map_err(generation_failed)?;
        write_root(&mut writer, channels, queries, hosts, generation_failed)?;
        writer.finish().map_err(generation_failed)?;
    }
    let body = yaml::into_text(output).ok_or_else(|| {
        SettingsFileError::new(None, "YAMLの生成に失敗しました(UTF-8ではありません)")
    })?;
    Ok(format!("{HEADER}{body}"))
}

fn write_root(
    writer: &mut YamlWriter<'_>,
    channels: &[ChannelConfig],
    queries: &[QueryConfig],
    hosts: &[GitHubHost],
    failed: impl Fn(String) -> SettingsFileError + Copy,
) -> Result<(), SettingsFileError> {
    let w = |result: Result<(), String>| result.map_err(failed);
    w(writer.begin_mapping())?;
    w(writer.key(RootKey::Version.raw()))?;
    w(writer.int(VERSION))?;
    w(writer.key(RootKey::Channels.raw()))?;
    w(writer.begin_sequence())?;
    for channel in channels {
        w(writer.begin_mapping())?;
        w(writer.key(ChannelKey::Id.raw()))?;
        w(writer.text(&channel.id.to_string()))?;
        w(writer.key(ChannelKey::Name.raw()))?;
        w(writer.text(&channel.name))?;
        w(writer.key(ChannelKey::Symbol.raw()))?;
        w(writer.text(&channel.symbol_name))?;
        w(writer.key(ChannelKey::ShowInMenuBar.raw()))?;
        w(writer.flag(channel.shows_in_menu_bar))?;
        w(writer.key(ChannelKey::Notify.raw()))?;
        w(writer.begin_mapping())?;
        for (key, value) in [
            (NotifyKey::NewMatch, channel.notify_on_new_match),
            (NotifyKey::CiChange, channel.notify_on_ci_change),
            (NotifyKey::ReviewDecision, channel.notify_on_review_decision),
            (NotifyKey::NewComment, channel.notify_on_new_comment),
        ] {
            w(writer.key(key.raw()))?;
            w(writer.flag(value))?;
        }
        w(writer.end_mapping())?;
        w(writer.key(ChannelKey::Queries.raw()))?;
        w(writer.begin_sequence())?;
        for query in queries
            .iter()
            .filter(|query| query.channel_id == channel.id)
        {
            w(writer.begin_mapping())?;
            w(writer.key(QueryKey::Id.raw()))?;
            w(writer.text(&query.id.to_string()))?;
            w(writer.key(QueryKey::Name.raw()))?;
            w(writer.text(&query.name))?;
            w(writer.key(QueryKey::Query.raw()))?;
            w(writer.text(&query.search_query))?;
            if let Some(host_id) = query.host_id {
                let Some(host) = hosts.iter().find(|host| host.id == host_id) else {
                    return Err(SettingsFileError::new(
                        None,
                        format!(
                            "クエリ「{}」の取得先ホストが、ホスト一覧に登録されていません",
                            query.name
                        ),
                    ));
                };
                if host.hostname != GitHubHost::DOT_COM_HOSTNAME {
                    w(writer.key(QueryKey::Host.raw()))?;
                    w(writer.text(&host.hostname))?;
                }
            }
            w(writer.end_mapping())?;
        }
        w(writer.end_sequence())?;
        w(writer.end_mapping())?;
    }
    w(writer.end_sequence())?;
    w(writer.end_mapping())
}

// MARK: - Decode

/// `hosts` は読み込み先の現在のホスト一覧で、ファイルで参照されている未登録のホストは
/// 初出の順に1つずつ追加して返す。値の型はYAMLの型解決に従う
/// (`yes` は真偽値、引用符付きの `"true"` は文字列)。
/// idを省略したチャンネル・クエリと、未登録のホストのidは `ids` から採番する
pub fn decode(
    text: &str,
    hosts: &[GitHubHost],
    ids: &mut dyn IdGenerator,
) -> Result<ImportedSettings, SettingsFileError> {
    let root = compose(text)?;
    let top = Fields::<RootKey>::new(&root, "ファイルの最上位")?;

    let version_entry = top.required(RootKey::Version)?;
    let Some(file_version) = version_entry.value.as_int() else {
        return Err(SettingsFileError::new(
            Some(version_entry.line),
            "「version」には整数を指定してください",
        ));
    };
    if file_version != VERSION {
        return Err(SettingsFileError::new(
            Some(version_entry.line),
            format!(
                "version {file_version} には対応していません(対応しているバージョン: {VERSION})"
            ),
        ));
    }

    let channel_nodes = top.sequence(&top.required(RootKey::Channels)?)?;

    let mut channels: Vec<ChannelConfig> = Vec::new();
    let mut queries: Vec<QueryConfig> = Vec::new();
    let mut channel_ids: HashSet<Uuid> = HashSet::new();
    let mut query_ids: HashSet<Uuid> = HashSet::new();
    let mut resolver = HostResolver::new(hosts);
    for channel_node in &channel_nodes {
        let (channel, query_nodes) = decode_channel(channel_node, &mut channel_ids, ids)?;
        for query_node in &query_nodes {
            // エイリアスで肥大化させたファイルをすべて読み込まないよう、上限は読み込みながら確認する
            if queries.len() >= QueryConfig::MAX_QUERIES {
                return Err(SettingsFileError::new(
                    None,
                    format!("クエリは合計{}件まで登録できます", QueryConfig::MAX_QUERIES),
                ));
            }
            queries.push(decode_query(
                query_node,
                channel.id,
                &mut query_ids,
                &mut resolver,
                ids,
            )?);
        }
        channels.push(channel);
    }
    let added_hosts = resolver.added;
    Ok(ImportedSettings {
        channels,
        queries,
        hosts: hosts
            .iter()
            .cloned()
            .chain(added_hosts.iter().cloned())
            .collect(),
        added_hosts,
    })
}

fn compose(text: &str) -> Result<NodeRef, SettingsFileError> {
    match yaml::compose(text) {
        Ok(Some(root)) => Ok(root),
        Ok(None) => Err(SettingsFileError::new(None, "ファイルが空です")),
        Err(error) => Err(read_error(error)),
    }
}

/// 位置情報を持つYAMLのエラーは、行番号付きのエラーに変換する
fn read_error(error: ReadError) -> SettingsFileError {
    match error {
        ReadError::Syntax { line, problem } => {
            SettingsFileError::new(line, format!("YAMLとして解析できません({problem})"))
        }
        ReadError::DuplicateKeys { line, keys } => {
            let keys: String = keys.iter().map(|key| format!("「{key}」")).collect();
            SettingsFileError::new(Some(line), format!("キー{keys}が重複しています"))
        }
    }
}

fn decode_channel(
    node: &Node,
    used_ids: &mut HashSet<Uuid>,
    ids: &mut dyn IdGenerator,
) -> Result<(ChannelConfig, Vec<NodeRef>), SettingsFileError> {
    let fields = Fields::<ChannelKey>::new(node, "チャンネル")?;
    let id = ChannelId::new(fields.uuid(ChannelKey::Id, used_ids, ids)?);
    let name = fields.required_string(ChannelKey::Name)?;
    let mut channel = ChannelConfig::new(id, name);
    if let Some(symbol) = fields.optional_string(ChannelKey::Symbol)? {
        channel.symbol_name = symbol;
    }
    channel.shows_in_menu_bar = fields.bool(ChannelKey::ShowInMenuBar)?.unwrap_or(true);
    if let Some(notify_entry) = fields.optional(ChannelKey::Notify) {
        let notify = Fields::<NotifyKey>::new(&notify_entry.value, "notify")?;
        channel.notify_on_new_match = notify.bool(NotifyKey::NewMatch)?.unwrap_or(false);
        channel.notify_on_ci_change = notify.bool(NotifyKey::CiChange)?.unwrap_or(false);
        channel.notify_on_review_decision =
            notify.bool(NotifyKey::ReviewDecision)?.unwrap_or(false);
        channel.notify_on_new_comment = notify.bool(NotifyKey::NewComment)?.unwrap_or(false);
    }
    let query_nodes = match fields.optional(ChannelKey::Queries) {
        Some(queries_entry) => fields.sequence(&queries_entry)?,
        None => Vec::new(),
    };
    Ok((channel, query_nodes))
}

fn decode_query(
    node: &Node,
    channel_id: ChannelId,
    used_ids: &mut HashSet<Uuid>,
    resolver: &mut HostResolver<'_>,
    ids: &mut dyn IdGenerator,
) -> Result<QueryConfig, SettingsFileError> {
    let fields = Fields::<QueryKey>::new(node, "クエリ")?;
    let id = QueryId::new(fields.uuid(QueryKey::Id, used_ids, ids)?);
    let name = fields.required_string(QueryKey::Name)?;
    let search_query = fields.required_string(QueryKey::Query)?;
    let mut query = QueryConfig::new(id, name, search_query, channel_id);
    if let Some(host_entry) = fields.optional(QueryKey::Host) {
        query.host_id = resolver.resolve(&fields.string(&host_entry)?, host_entry.line, ids)?;
    }
    Ok(query)
}

// MARK: - Helpers

/// Foundationの `CharacterSet.whitespacesAndNewlines`。Unicodeの空白(White_Space)に、
/// FoundationだけがU+200B(ゼロ幅スペース)を含める
fn is_whitespace_or_newline(c: char) -> bool {
    c.is_whitespace() || c == '\u{200B}'
}

/// 未登録のホスト名を初出の順に1つずつ登録しながら、ホスト名を `QueryConfig.host_id` に解決する
struct HostResolver<'a> {
    existing: &'a [GitHubHost],
    added: Vec<GitHubHost>,
}

impl<'a> HostResolver<'a> {
    fn new(existing: &'a [GitHubHost]) -> Self {
        Self {
            existing,
            added: Vec::new(),
        }
    }

    /// github.com は None(= github.com)
    fn resolve(
        &mut self,
        raw_hostname: &str,
        line: usize,
        ids: &mut dyn IdGenerator,
    ) -> Result<Option<HostId>, SettingsFileError> {
        let hostname = raw_hostname.to_lowercase();
        if hostname == GitHubHost::DOT_COM_HOSTNAME {
            return Ok(None);
        }
        if !GitHubHost::is_valid_hostname(&hostname) {
            return Err(SettingsFileError::new(
                Some(line),
                format!("ホスト名「{raw_hostname}」は無効です(例: ghes.example.com)"),
            ));
        }
        if let Some(known) = self
            .existing
            .iter()
            .chain(&self.added)
            .find(|host| host.hostname == hostname)
        {
            return Ok(Some(known.id));
        }
        let host = GitHubHost::new(HostId::new(ids.new_uuid()), hostname);
        let id = host.id;
        self.added.push(host);
        Ok(Some(id))
    }
}

/// マッピング1つ分のキーを検証し、型付きで値を読み出す。タイプミスを検出するため、不明なキーはエラーにする。
/// 値が空(`key:` / `null` / `~`)のキーは、任意キーでは未指定、必須キーでは欠落として扱う。
/// エラーの行番号は、エントリについてはキーの行、値の型が異なる場合は値の行を指す
struct Fields<K: FieldKey> {
    what: &'static str,
    line: usize,
    entries: HashMap<K, Entry<K>>,
}

struct Entry<K> {
    key: K,
    line: usize,
    value: NodeRef,
}

impl<K> Clone for Entry<K>
where
    K: Copy,
{
    fn clone(&self) -> Self {
        Self {
            key: self.key,
            line: self.line,
            value: NodeRef::clone(&self.value),
        }
    }
}

impl<K: FieldKey> Fields<K> {
    fn new(node: &Node, what: &'static str) -> Result<Self, SettingsFileError> {
        let Some(mapping) = node.as_mapping() else {
            return Err(SettingsFileError::new(
                Some(node.line()),
                format!("{what}は「キー: 値」の形式で記述してください"),
            ));
        };
        let mut entries = HashMap::new();
        for (key_node, value) in &mapping.pairs {
            let key = key_node
                .as_scalar()
                .and_then(|scalar| K::ALL.iter().copied().find(|key| key.raw() == scalar.value));
            let Some(key) = key else {
                let allowed: Vec<&str> = K::ALL.iter().map(|key| key.raw()).collect();
                let unknown = key_node
                    .as_scalar()
                    .map_or("?", |scalar| scalar.value.as_str());
                return Err(SettingsFileError::new(
                    Some(key_node.line()),
                    format!(
                        "{what}に不明なキー「{unknown}」があります(使用できるキー: {})",
                        allowed.join(" ")
                    ),
                ));
            };
            entries.insert(
                key,
                Entry {
                    key,
                    line: key_node.line(),
                    value: NodeRef::clone(value),
                },
            );
        }
        Ok(Self {
            what,
            line: node.line(),
            entries,
        })
    }

    fn optional(&self, key: K) -> Option<Entry<K>> {
        self.entries
            .get(&key)
            .filter(|entry| !entry.value.is_null())
            .cloned()
    }

    fn required(&self, key: K) -> Result<Entry<K>, SettingsFileError> {
        self.optional(key).ok_or_else(|| {
            SettingsFileError::new(
                Some(self.entries.get(&key).map_or(self.line, |entry| entry.line)),
                format!("{}に必須のキー「{}」がありません", self.what, key.raw()),
            )
        })
    }

    fn sequence(&self, entry: &Entry<K>) -> Result<Vec<NodeRef>, SettingsFileError> {
        entry
            .value
            .as_sequence()
            .map(|sequence| sequence.items.clone())
            .ok_or_else(|| {
                SettingsFileError::new(
                    Some(entry.line),
                    format!("「{}」にはリストを指定してください", entry.key.raw()),
                )
            })
    }

    fn string(&self, entry: &Entry<K>) -> Result<String, SettingsFileError> {
        entry
            .value
            .as_scalar()
            .map(|scalar| scalar.value.clone())
            .ok_or_else(|| {
                SettingsFileError::new(
                    Some(entry.line),
                    format!("「{}」には文字列を指定してください", entry.key.raw()),
                )
            })
    }

    fn required_string(&self, key: K) -> Result<String, SettingsFileError> {
        self.non_empty(&self.required(key)?)
    }

    fn optional_string(&self, key: K) -> Result<Option<String>, SettingsFileError> {
        self.optional(key)
            .map(|entry| self.non_empty(&entry))
            .transpose()
    }

    /// 空白や改行のみの文字列は空とみなして拒否する。値そのものは加工せずに返す
    fn non_empty(&self, entry: &Entry<K>) -> Result<String, SettingsFileError> {
        let text = self.string(entry)?;
        if text.chars().all(is_whitespace_or_newline) {
            return Err(SettingsFileError::new(
                Some(entry.line),
                format!("「{}」は空にできません", entry.key.raw()),
            ));
        }
        Ok(text)
    }

    /// YAMLの真偽値(`true` / `yes` / `on` と `false` / `no` / `off`。大文字小文字は問わない)のみを受け付ける。
    /// 引用符付きの値は文字列として解釈されるため拒否する
    fn bool(&self, key: K) -> Result<Option<bool>, SettingsFileError> {
        let Some(entry) = self.optional(key) else {
            return Ok(None);
        };
        entry.value.as_bool().map(Some).ok_or_else(|| {
            SettingsFileError::new(
                Some(entry.line),
                format!("「{}」には true または false を指定してください", key.raw()),
            )
        })
    }

    /// 省略時は新しいUUIDを割り当てる。ファイル内で重複するidは、別々のチャンネル(クエリ)が
    /// 同じ履歴に関連付けられてしまうため拒否する
    fn uuid(
        &self,
        key: K,
        used_ids: &mut HashSet<Uuid>,
        ids: &mut dyn IdGenerator,
    ) -> Result<Uuid, SettingsFileError> {
        let Some(entry) = self.optional(key) else {
            return Ok(ids.new_uuid());
        };
        let Some(id) = parse_uuid_string(&self.string(&entry)?) else {
            return Err(SettingsFileError::new(
                Some(entry.line),
                format!("「{}」にはUUID形式の値を指定してください", key.raw()),
            ));
        };
        if !used_ids.insert(id) {
            return Err(SettingsFileError::new(
                Some(entry.line),
                format!("{}「{}」が重複しています", key.raw(), uuid_string(id)),
            ));
        }
        Ok(id)
    }
}
