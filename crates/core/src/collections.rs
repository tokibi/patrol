//! Small helpers for collections, used by several modules.

use std::collections::HashMap;
use std::hash::Hash;

/// Builds a dictionary looked up by key. If a key is duplicated, keeps the first (Swift's `uniquingKeysWith: { first, _ in first }`)
pub(crate) fn first_by_key<'a, T, K: Hash + Eq>(
    values: impl IntoIterator<Item = &'a T>,
    key: impl Fn(&T) -> K,
) -> HashMap<K, &'a T> {
    let mut map = HashMap::new();
    for value in values {
        map.entry(key(value)).or_insert(value);
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_first_of_duplicate_keys() {
        let values = [("a", 1), ("b", 2), ("a", 3)];
        let map = first_by_key(&values, |value| value.0);
        assert_eq!(map.len(), 2);
        assert_eq!(map["a"].1, 1);
        assert_eq!(map["b"].1, 2);
    }
}
