//! An abstraction of persistence. A plain store of keys and values (JSON strings), equivalent to Swift's UserDefaults.
//!
//! A value is a JSON string per key. It can hold as they are the JSON that the Swift version stored as `Data` (arrays and so on), and
//! the flags it stored as `bool` (`true`).
//! Keys use the same names as the Swift version (`sections.v1` and so on). So the Swift version's UserDefaults values
//! can be imported by copying them key by key. The shell implements the real storage (a file or the like).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Reads and writes a JSON string per key. A write failure is not returned to the caller
/// (the same as UserDefaults `set`. How to handle a storage failure is up to the implementation)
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

/// A store in memory only. For tests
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
