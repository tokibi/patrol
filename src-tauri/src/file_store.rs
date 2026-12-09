//! `KeyValueStore` のファイル実装。キーごとに1ファイルで、アプリのデータディレクトリ
//! (`~/Library/Application Support/<identifier>/`)に置く。Swift版のUserDefaultsには触れない
//! (`com.tokibi.Patrol` ドメインはインストール済みのSwift版のもの)。
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use patrol_core::kv_store::KeyValueStore;

pub struct FileStore {
    directory: PathBuf,
}

impl FileStore {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    /// アプリのデータディレクトリ(`tauri.conf.json` のidentifier配下)に置く
    pub fn for_app(app: &tauri::AppHandle) -> tauri::Result<Self> {
        use tauri::Manager as _;
        Ok(Self::new(app.path().app_data_dir()?))
    }

    fn path(&self, key: &str) -> PathBuf {
        self.directory.join(file_name(key))
    }
}

impl KeyValueStore for FileStore {
    fn get(&self, key: &str) -> Option<String> {
        match fs::read_to_string(self.path(key)) {
            Ok(value) => Some(value),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                eprintln!("[patrol] {key} を読めない: {error}");
                None
            }
        }
    }

    /// 書き込みの失敗は呼び出し元へ返さず、ログに残す(UserDefaultsの `set` と同じ)
    fn set(&self, key: &str, value: &str) {
        if let Err(error) = write_atomically(&self.directory, &file_name(key), value) {
            eprintln!("[patrol] {key} を書き込めない: {error}");
        }
    }
}

/// キーをファイル名にする。Swift版のキー(`snapshot.v1`、`selectedChannelID` など)はそのまま読める形のまま、
/// 英数字・`.`・`-`・`_` 以外のバイト(`/`、`:`、空白、日本語など)と `%` は `%XX` に、先頭の `.` も `%2E` にする。
/// こうすると、パスの区切りや `..` によるディレクトリの外への書き込み、隠しファイルができず、
/// 異なるキーが同じファイルに重ならない(`%` も変換するため)。
/// なお、macOSの既定のファイルシステムは大文字小文字を区別しないため、大文字小文字だけが違うキーは同じファイルになる。
/// キーはコアが固定で持つ名前なので、そのような組み合わせは作らない
fn file_name(key: &str) -> String {
    let mut name = String::with_capacity(key.len() + 5);
    for (index, byte) in key.bytes().enumerate() {
        let safe = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_')
            || (byte == b'.' && index > 0);
        if safe {
            name.push(char::from(byte));
        } else {
            name.push_str(&format!("%{byte:02X}"));
        }
    }
    name.push_str(".json");
    name
}

/// 同じディレクトリの一時ファイルへ書いてからrenameする。書き込み途中のファイルを読まれず、
/// 途中で落ちても元の内容が残る
fn write_atomically(directory: &Path, file_name: &str, value: &str) -> std::io::Result<()> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(directory)?;
    // 同じキーへの同時書き込みでも一時ファイルが重ならないよう、プロセスIDと連番を付ける。
    // `.tmp` で終わる名前は `file_name` の結果(`.json` で終わる)と重ならない
    let temporary = directory.join(format!(
        ".{file_name}.{}-{}.tmp",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(value.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, directory.join(file_name))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, FileStore) {
        let directory = tempfile::tempdir().unwrap();
        let store = FileStore::new(directory.path().join("data"));
        (directory, store)
    }

    #[test]
    fn returns_what_was_set_and_nothing_for_a_missing_key() {
        let (_directory, store) = store();
        assert_eq!(store.get("k"), None);
        store.set("k", "[1]");
        assert_eq!(store.get("k").as_deref(), Some("[1]"));
        store.set("k", "[2,3]");
        assert_eq!(store.get("k").as_deref(), Some("[2,3]"));
        assert_eq!(store.get("other"), None);
    }

    #[test]
    fn values_survive_a_new_store_over_the_same_directory() {
        let (directory, store) = store();
        store.set("snapshot.v1", "{\"a\":\"日本語\"}");
        let reopened = FileStore::new(directory.path().join("data"));
        assert_eq!(
            reopened.get("snapshot.v1").as_deref(),
            Some("{\"a\":\"日本語\"}")
        );
    }

    #[test]
    fn a_write_leaves_no_temporary_file_behind() {
        let (directory, store) = store();
        store.set("a", "1");
        store.set("a", "2");
        store.set("b", "3");
        let mut names: Vec<String> = fs::read_dir(directory.path().join("data"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["a.json", "b.json"]);
    }

    #[test]
    fn concurrent_writes_to_one_key_leave_one_complete_value() {
        let (_directory, store) = store();
        let store = std::sync::Arc::new(store);
        let threads: Vec<_> = (0..8)
            .map(|index| {
                let store = store.clone();
                std::thread::spawn(move || {
                    for _ in 0..20 {
                        store.set("k", &format!("[{}]", index.to_string().repeat(500)));
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        let value = store.get("k").unwrap();
        assert_eq!(value.len(), 502);
        let digit = value.as_bytes()[1];
        assert!(value[1..501].bytes().all(|byte| byte == digit));
    }

    #[test]
    fn swift_key_names_stay_readable_file_names() {
        for (key, name) in [
            ("snapshot.v1", "snapshot.v1.json"),
            ("channels.v1.mutedSeeded", "channels.v1.mutedSeeded.json"),
            ("selectedChannelID", "selectedChannelID.json"),
            ("collapsedSections", "collapsedSections.json"),
        ] {
            assert_eq!(file_name(key), name);
        }
    }

    #[test]
    fn unsafe_keys_are_escaped_and_stay_inside_the_directory() {
        for (key, name) in [
            ("../escape", "%2E.%2Fescape.json"),
            ("a/b", "a%2Fb.json"),
            (".hidden", "%2Ehidden.json"),
            ("..", "%2E..json"),
            ("a b:c", "a%20b%3Ac.json"),
            ("日本語", "%E6%97%A5%E6%9C%AC%E8%AA%9E.json"),
            ("100%", "100%25.json"),
            ("", ".json"),
        ] {
            assert_eq!(file_name(key), name, "{key:?}");
        }

        let (directory, store) = store();
        store.set("../escape", "x");
        assert_eq!(store.get("../escape").as_deref(), Some("x"));
        assert!(!directory.path().join("escape").exists());
        assert!(!directory.path().join("escape.json").exists());
    }

    #[test]
    fn different_keys_never_share_a_file() {
        // `%` も変換するため、エスケープ後の文字列と同じ綴りのキーとも重ならない
        assert_ne!(file_name("a/b"), file_name("a%2Fb"));
    }
}
