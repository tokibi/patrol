//! Swift版のUserDefaults(CFPreferences)を読み取り専用で読み、`patrol_core::swift_import` へ渡す。
//! 何を取り込むかと変換はコアが決める。ここはCFの値を `PlistValue` に直すだけで、
//! ドメインへ書き込む関数(`CFPreferencesSet*`、`CFPreferencesSynchronize` など)は一切呼ばない。
//! 開発ビルド(`com.tokibi.Patrol.dev`)でも、読むのは常にインストール済みのSwift版のドメインで、実データで試せる。
use std::collections::BTreeMap;

use objc2_core_foundation::{
    kCFPreferencesAnyHost, kCFPreferencesCurrentUser, CFArray, CFBoolean, CFData, CFDate,
    CFDictionary, CFNumber, CFPreferencesCopyKeyList, CFPreferencesCopyValue, CFRetained, CFString,
    CFType,
};
use patrol_core::kv_store::KeyValueStore;
use patrol_core::swift_import::{
    import_on_first_launch, PlistNumber, PlistValue, PreferencesSource,
};

/// インストール済みのSwift版のUserDefaultsドメイン
pub const SWIFT_DOMAIN: &str = "com.tokibi.Patrol";

/// デバッグビルドだけ、読むドメインを環境変数で差し替えられる(手動テスト用。値の入った別ドメインを用意して試す)
#[cfg(debug_assertions)]
const DOMAIN_OVERRIDE_ENV: &str = "PATROL_SWIFT_DOMAIN";

fn source_domain() -> String {
    #[cfg(debug_assertions)]
    if let Ok(domain) = std::env::var(DOMAIN_OVERRIDE_ENV) {
        eprintln!("[patrol] Swift版の取り込み元を {domain} に差し替えた");
        return domain;
    }
    SWIFT_DOMAIN.to_owned()
}

/// 起動時に1回呼ぶ。`Core::new` より前に、コアが読むストアへSwift版の値を取り込む。結果は件数だけをstderrに出す
pub fn import_swift_data(store: &dyn KeyValueStore) {
    let source = CfPreferences::new(&source_domain());
    let outcome = import_on_first_launch(&source, store);
    eprintln!("[patrol] {outcome}");
}

/// 指定ドメインのCFPreferencesを読む。現在のユーザー・全ホストのドメインだけを見る
/// (`CFPreferencesCopyAppValue` と違い、大域ドメインや他のドメインへのフォールバックをしない)
pub struct CfPreferences {
    domain: CFRetained<CFString>,
}

impl CfPreferences {
    pub fn new(domain: &str) -> Self {
        Self {
            domain: CFString::from_str(domain),
        }
    }
}

impl PreferencesSource for CfPreferences {
    fn keys(&self) -> Vec<String> {
        // SAFETY: 定数は常に有効な `&'static CFString`
        let (user, host) = unsafe { (kCFPreferencesCurrentUser, kCFPreferencesAnyHost) };
        let Some(keys) = CFPreferencesCopyKeyList(&self.domain, user, host) else {
            return Vec::new();
        };
        // SAFETY: キー一覧の要素はCFString
        let keys = unsafe { keys.cast_unchecked::<CFString>() };
        keys.to_vec().iter().map(|key| key.to_string()).collect()
    }

    fn value(&self, key: &str) -> Option<PlistValue> {
        // SAFETY: 定数は常に有効な `&'static CFString`
        let (user, host) = unsafe { (kCFPreferencesCurrentUser, kCFPreferencesAnyHost) };
        let value = CFPreferencesCopyValue(&CFString::from_str(key), &self.domain, user, host)?;
        plist_value(&value)
    }
}

/// CFのプロパティリストの値を `PlistValue` に直す。plistに入らない型は `None`
fn plist_value(value: &CFType) -> Option<PlistValue> {
    if let Some(boolean) = value.downcast_ref::<CFBoolean>() {
        return Some(PlistValue::Bool(boolean.as_bool()));
    }
    if let Some(number) = value.downcast_ref::<CFNumber>() {
        return if number.is_float_type() {
            number
                .as_f64()
                .map(|n| PlistValue::Number(PlistNumber::Real(n)))
        } else {
            number
                .as_i64()
                .map(|n| PlistValue::Number(PlistNumber::Int(n)))
        };
    }
    if let Some(string) = value.downcast_ref::<CFString>() {
        return Some(PlistValue::String(string.to_string()));
    }
    if let Some(data) = value.downcast_ref::<CFData>() {
        return Some(PlistValue::Data(data.to_vec()));
    }
    if let Some(date) = value.downcast_ref::<CFDate>() {
        return Some(PlistValue::Date(date.absolute_time()));
    }
    if let Some(array) = value.downcast_ref::<CFArray>() {
        // SAFETY: プロパティリストの配列の要素はCFType
        let array = unsafe { array.cast_unchecked::<CFType>() };
        return array
            .to_vec()
            .iter()
            .map(|item| plist_value(item))
            .collect::<Option<Vec<_>>>()
            .map(PlistValue::Array);
    }
    if let Some(dict) = value.downcast_ref::<CFDictionary>() {
        // SAFETY: プロパティリストの辞書のキーはCFString、値はCFType
        let dict = unsafe { dict.cast_unchecked::<CFString, CFType>() };
        let (keys, values) = dict.to_vecs();
        return keys
            .iter()
            .zip(&values)
            .map(|(key, item)| Some((key.to_string(), plist_value(item)?)))
            .collect::<Option<BTreeMap<_, _>>>()
            .map(PlistValue::Dict);
    }
    None
}

#[cfg(test)]
mod tests;
