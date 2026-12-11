//! Writing and reading the YAML settings file (version 1) of channels and queries.

#[cfg(test)]
mod tests;
mod yaml;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::Hash;

use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::channels::ChannelConfig;
use crate::hosts::GitHubHost;
use crate::ids::{parse_uuid_string, uuid_string, ChannelId, HostId, IdGenerator, QueryId};
use crate::queries::QueryConfig;
use yaml::{Node, NodeRef, ReadError, YamlWriter};

/// Errors from reading and writing the settings file. An error caused by a specific line keeps the line number (1-based) in `line`.
/// The UI builds the wording from `kind`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub struct SettingsFileError {
    pub line: Option<usize>,
    pub kind: SettingsFileErrorKind,
}

impl SettingsFileError {
    pub fn new(line: Option<usize>, kind: SettingsFileErrorKind) -> Self {
        Self { line, kind }
    }
}

/// The key and value in the error are as written in the file (the key name stays as the file's key name)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(
    export,
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SettingsFileErrorKind {
    /// Write: writing the YAML failed. `detail` is the YAML library's error message (in English)
    WriteFailed { detail: String },
    /// Write: the generated YAML was not UTF-8
    NotUtf8,
    /// Write: the host a query fetches from is not registered in the host list
    QueryHostMissing { query: String },
    /// Read: the file is empty
    Empty,
    /// Read: it cannot be parsed as YAML. `problem` is libyaml's error message (in English)
    Syntax { problem: String },
    /// Read: a key is duplicated
    DuplicateKeys { keys: Vec<String> },
    /// Read: it is not in the "key: value" form (a mapping)
    NotMapping { context: SettingsFileContext },
    /// Read: there is an unknown key. `allowed` lists the keys that can be used
    UnknownKey {
        context: SettingsFileContext,
        key: String,
        allowed: Vec<String>,
    },
    /// Read: a required key is missing
    MissingKey {
        context: SettingsFileContext,
        key: String,
    },
    /// Read: a value that must be a list is something else
    NotList { key: String },
    /// Read: a value that must be a string is something else
    NotString { key: String },
    /// Read: a value that cannot be empty is empty
    EmptyValue { key: String },
    /// Read: a value that must be a boolean is something else
    NotBool { key: String },
    /// Read: a value that must be in UUID format is something else
    NotUuid { key: String },
    /// Read: an id is duplicated in the file
    DuplicateId { key: String, id: String },
    /// Read: `version` is not an integer
    VersionNotInteger,
    /// Read: an unsupported version
    UnsupportedVersion {
        #[ts(type = "number")]
        version: i64,
        #[ts(type = "number")]
        supported: i64,
    },
    /// Read: the queries exceed the limit
    TooManyQueries { max: usize },
    /// Read: the hostname is invalid
    InvalidHostname { hostname: String },
}

/// The place in the mapping that the error points to
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum SettingsFileContext {
    /// The top level of the file
    Root,
    Channel,
    /// The channel's `notify`
    Notify,
    Query,
}

/// An English description for logs. Not used in the UI (the UI builds the wording from `kind`)
impl fmt::Display for SettingsFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(formatter, "line {line}: ")?;
        }
        write!(formatter, "{:?}", self.kind)
    }
}

impl std::error::Error for SettingsFileError {}

/// What was read from the settings file. Returned in the stored format (`ChannelConfig`, `QueryConfig`, `GitHubHost`)
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedSettings {
    pub channels: Vec<ChannelConfig>,
    /// The queries flattened in channel order (stored format)
    pub queries: Vec<QueryConfig>,
    /// The host list to store (existing hosts + `added_hosts`)
    pub hosts: Vec<GitHubHost>,
    /// Unregistered hosts that the file references (for display in the confirmation dialog)
    pub added_hosts: Vec<GitHubHost>,
}

// MARK: - Keys

/// The keys a mapping can use. The declaration order is the order of "allowed keys" in the error message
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
/// The leading comment. Fixed regardless of language
const HEADER: &str = "# Patrol channels and queries\n";

// MARK: - Export

/// Queries whose channel is not in `channels` are not written
/// (they are not shown in the app and cannot be fixed from the UI). A query that references a host missing from the host list
/// is an error, because its host cannot be identified and writing it as github.com would change its meaning
pub fn export(
    channels: &[ChannelConfig],
    queries: &[QueryConfig],
    hosts: &[GitHubHost],
) -> Result<String, SettingsFileError> {
    let mut output = Vec::new();
    {
        let generation_failed = |detail: String| {
            SettingsFileError::new(None, SettingsFileErrorKind::WriteFailed { detail })
        };
        let mut writer = YamlWriter::new(&mut output).map_err(generation_failed)?;
        write_root(&mut writer, channels, queries, hosts, generation_failed)?;
        writer.finish().map_err(generation_failed)?;
    }
    let body = yaml::into_text(output)
        .ok_or_else(|| SettingsFileError::new(None, SettingsFileErrorKind::NotUtf8))?;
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
                        SettingsFileErrorKind::QueryHostMissing {
                            query: query.name.clone(),
                        },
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

/// `hosts` is the current host list of the destination. Unregistered hosts that the file references are
/// added one at a time in order of first appearance and returned. The type of a value follows YAML type resolution
/// (`yes` is a boolean, and a quoted `"true"` is a string).
/// Ids for channels and queries without an id, and ids of unregistered hosts, are numbered from `ids`
pub fn decode(
    text: &str,
    hosts: &[GitHubHost],
    ids: &mut dyn IdGenerator,
) -> Result<ImportedSettings, SettingsFileError> {
    let root = compose(text)?;
    let top = Fields::<RootKey>::new(&root, SettingsFileContext::Root)?;

    let version_entry = top.required(RootKey::Version)?;
    let Some(file_version) = version_entry.value.as_int() else {
        return Err(SettingsFileError::new(
            Some(version_entry.line),
            SettingsFileErrorKind::VersionNotInteger,
        ));
    };
    if file_version != VERSION {
        return Err(SettingsFileError::new(
            Some(version_entry.line),
            SettingsFileErrorKind::UnsupportedVersion {
                version: file_version,
                supported: VERSION,
            },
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
            // To avoid reading a whole file bloated with aliases, the limit is checked while reading
            if queries.len() >= QueryConfig::MAX_QUERIES {
                return Err(SettingsFileError::new(
                    None,
                    SettingsFileErrorKind::TooManyQueries {
                        max: QueryConfig::MAX_QUERIES,
                    },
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
        Ok(None) => Err(SettingsFileError::new(None, SettingsFileErrorKind::Empty)),
        Err(error) => Err(read_error(error)),
    }
}

/// A YAML error with a position is converted to an error with a line number
fn read_error(error: ReadError) -> SettingsFileError {
    match error {
        ReadError::Syntax { line, problem } => {
            SettingsFileError::new(line, SettingsFileErrorKind::Syntax { problem })
        }
        ReadError::DuplicateKeys { line, keys } => {
            SettingsFileError::new(Some(line), SettingsFileErrorKind::DuplicateKeys { keys })
        }
    }
}

fn decode_channel(
    node: &Node,
    used_ids: &mut HashSet<Uuid>,
    ids: &mut dyn IdGenerator,
) -> Result<(ChannelConfig, Vec<NodeRef>), SettingsFileError> {
    let fields = Fields::<ChannelKey>::new(node, SettingsFileContext::Channel)?;
    let id = ChannelId::new(fields.uuid(ChannelKey::Id, used_ids, ids)?);
    let name = fields.required_string(ChannelKey::Name)?;
    let mut channel = ChannelConfig::new(id, name);
    if let Some(symbol) = fields.optional_string(ChannelKey::Symbol)? {
        channel.symbol_name = symbol;
    }
    channel.shows_in_menu_bar = fields.bool(ChannelKey::ShowInMenuBar)?.unwrap_or(true);
    if let Some(notify_entry) = fields.optional(ChannelKey::Notify) {
        let notify = Fields::<NotifyKey>::new(&notify_entry.value, SettingsFileContext::Notify)?;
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
    let fields = Fields::<QueryKey>::new(node, SettingsFileContext::Query)?;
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

/// Foundation's `CharacterSet.whitespacesAndNewlines`. It is Unicode whitespace (White_Space), to which
/// only Foundation adds U+200B (zero-width space)
fn is_whitespace_or_newline(c: char) -> bool {
    c.is_whitespace() || c == '\u{200B}'
}

/// Resolves a hostname to `QueryConfig.host_id`, registering unregistered hostnames one at a time in order of first appearance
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

    /// github.com is None (meaning github.com)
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
                SettingsFileErrorKind::InvalidHostname {
                    hostname: raw_hostname.to_owned(),
                },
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

/// Validates the keys of one mapping and reads the values with types. An unknown key is an error, to catch typos.
/// A key with an empty value (`key:` / `null` / `~`) counts as not specified for an optional key and as missing for a required key.
/// The error's line number points to the key's line for an entry, and to the value's line when the value has the wrong type
struct Fields<K: FieldKey> {
    context: SettingsFileContext,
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
    fn new(node: &Node, context: SettingsFileContext) -> Result<Self, SettingsFileError> {
        let Some(mapping) = node.as_mapping() else {
            return Err(SettingsFileError::new(
                Some(node.line()),
                SettingsFileErrorKind::NotMapping { context },
            ));
        };
        let mut entries = HashMap::new();
        for (key_node, value) in &mapping.pairs {
            let key = key_node
                .as_scalar()
                .and_then(|scalar| K::ALL.iter().copied().find(|key| key.raw() == scalar.value));
            let Some(key) = key else {
                let allowed = K::ALL.iter().map(|key| key.raw().to_owned()).collect();
                let unknown = key_node
                    .as_scalar()
                    .map_or("?", |scalar| scalar.value.as_str());
                return Err(SettingsFileError::new(
                    Some(key_node.line()),
                    SettingsFileErrorKind::UnknownKey {
                        context,
                        key: unknown.to_owned(),
                        allowed,
                    },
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
            context,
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
                SettingsFileErrorKind::MissingKey {
                    context: self.context,
                    key: key.raw().to_owned(),
                },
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
                    SettingsFileErrorKind::NotList {
                        key: entry.key.raw().to_owned(),
                    },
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
                    SettingsFileErrorKind::NotString {
                        key: entry.key.raw().to_owned(),
                    },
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

    /// A string of only whitespace or newlines counts as empty and is rejected. The value itself is returned unchanged
    fn non_empty(&self, entry: &Entry<K>) -> Result<String, SettingsFileError> {
        let text = self.string(entry)?;
        if text.chars().all(is_whitespace_or_newline) {
            return Err(SettingsFileError::new(
                Some(entry.line),
                SettingsFileErrorKind::EmptyValue {
                    key: entry.key.raw().to_owned(),
                },
            ));
        }
        Ok(text)
    }

    /// Accepts only YAML booleans (`true` / `yes` / `on` and `false` / `no` / `off`, case-insensitive).
    /// A quoted value is read as a string, so it is rejected
    fn bool(&self, key: K) -> Result<Option<bool>, SettingsFileError> {
        let Some(entry) = self.optional(key) else {
            return Ok(None);
        };
        entry.value.as_bool().map(Some).ok_or_else(|| {
            SettingsFileError::new(
                Some(entry.line),
                SettingsFileErrorKind::NotBool {
                    key: key.raw().to_owned(),
                },
            )
        })
    }

    /// When omitted, a new UUID is assigned. An id that is duplicated in the file is rejected, because separate channels (queries)
    /// would be linked to the same history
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
                SettingsFileErrorKind::NotUuid {
                    key: key.raw().to_owned(),
                },
            ));
        };
        if !used_ids.insert(id) {
            return Err(SettingsFileError::new(
                Some(entry.line),
                SettingsFileErrorKind::DuplicateId {
                    key: key.raw().to_owned(),
                    id: uuid_string(id),
                },
            ));
        }
        Ok(id)
    }
}
