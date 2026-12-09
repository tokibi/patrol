//! 永続化の抽象。SwiftのUserDefaultsに相当する、キーと値(JSON文字列)の素朴なストア。
//!
//! 値はキーごとのJSON文字列で、Swift版が `Data` で保存していたJSON(配列など)と、
//! `bool` で保存していたフラグ(`true`)をそのまま入れられる。
//! キーはSwift版と同じ名前(`sections.v1` など)を使う。これにより、Swift版のUserDefaultsの値を
//! キーごとにコピーするだけで取り込める。実際の保存先(ファイルなど)はシェル側が実装する。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// キーごとにJSON文字列を読み書きする。書き込みの失敗は呼び出し元へ返さない
/// (UserDefaultsの `set` と同じ。保存先の失敗の扱いは実装側が決める)
pub trait KeyValueStore: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str);
}

impl<T: KeyValueStore + ?Sized> KeyValueStore for Arc<T> {
    fn get(&self, key: &str) -> Option<String> {
        (**self).get(key)
    }

    fn set(&self, key: &str, value: &str) {
        (**self).set(key, value);
    }
}

/// メモリ上だけのストア。テスト用
#[derive(Debug, Default)]
pub struct MemoryStore {
    values: Mutex<HashMap<String, String>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl KeyValueStore for MemoryStore {
    fn get(&self, key: &str) -> Option<String> {
        let values = self.values.lock().unwrap_or_else(PoisonError::into_inner);
        values.get(key).cloned()
    }

    fn set(&self, key: &str, value: &str) {
        let mut values = self.values.lock().unwrap_or_else(PoisonError::into_inner);
        values.insert(key.to_owned(), value.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_returns_what_was_set() {
        let store = MemoryStore::new();
        assert_eq!(store.get("k"), None);
        store.set("k", "[1]");
        assert_eq!(store.get("k").as_deref(), Some("[1]"));
        store.set("k", "[2]");
        assert_eq!(store.get("k").as_deref(), Some("[2]"));
        assert_eq!(store.get("other"), None);
    }

    #[test]
    fn shared_store_is_visible_through_every_handle() {
        let store = Arc::new(MemoryStore::new());
        let other: Arc<dyn KeyValueStore> = store.clone();
        store.set("k", "true");
        assert_eq!(other.get("k").as_deref(), Some("true"));
    }
}
