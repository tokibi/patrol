//! Reads the Swift app's UserDefaults (CFPreferences) read-only and passes it to `patrol_core::swift_import`.
//! The core decides what to import and how to convert it. This code only turns CF values into `PlistValue`,
//! and never calls a function that writes to the domain (`CFPreferencesSet*`, `CFPreferencesSynchronize` and so on).
//! Even in a development build (`com.tokibi.Patrol.dev`), it always reads the domain of the installed Swift app, so you can try it with real data.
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

/// The UserDefaults domain of the installed Swift app
pub const SWIFT_DOMAIN: &str = "com.tokibi.Patrol";

/// Only in a debug build can an environment variable replace the domain to read (for manual tests: prepare another domain that has values and try it)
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

/// Called once at startup. Before `Core::new`, it imports the Swift app's values into the store that the core reads. It prints only the counts of the result to stderr
pub fn import_swift_data(store: &dyn KeyValueStore) {
    let source = CfPreferences::new(&source_domain());
    let outcome = import_on_first_launch(&source, store);
    eprintln!("[patrol] {outcome}");
}

/// Reads the CFPreferences of the given domain. It looks only at the domain for the current user and any host
/// (unlike `CFPreferencesCopyAppValue`, it does not fall back to the global domain or other domains)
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
        // SAFETY: the constant is always a valid `&'static CFString`
        let (user, host) = unsafe { (kCFPreferencesCurrentUser, kCFPreferencesAnyHost) };
        let Some(keys) = CFPreferencesCopyKeyList(&self.domain, user, host) else {
            return Vec::new();
        };
        // SAFETY: the elements of the key list are CFStrings
        let keys = unsafe { keys.cast_unchecked::<CFString>() };
        keys.to_vec().iter().map(|key| key.to_string()).collect()
    }

    fn value(&self, key: &str) -> Option<PlistValue> {
        // SAFETY: the constant is always a valid `&'static CFString`
        let (user, host) = unsafe { (kCFPreferencesCurrentUser, kCFPreferencesAnyHost) };
        let value = CFPreferencesCopyValue(&CFString::from_str(key), &self.domain, user, host)?;
        plist_value(&value)
    }
}

/// Turns a CF property list value into `PlistValue`. A type that cannot be in a plist gives `None`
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
        // SAFETY: the elements of a property list array are CFType
        let array = unsafe { array.cast_unchecked::<CFType>() };
        return array
            .to_vec()
            .iter()
            .map(|item| plist_value(item))
            .collect::<Option<Vec<_>>>()
            .map(PlistValue::Array);
    }
    if let Some(dict) = value.downcast_ref::<CFDictionary>() {
        // SAFETY: the keys of a property list dictionary are CFString and the values are CFType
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
