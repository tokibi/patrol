//! 設定ファイルのダイアログ(`Effect::ExportSettings` / `Effect::ImportSettingsRequested`)。
//! Swift版と同じく、保存パネルの既定名は `patrol-settings.yaml`、種類はYAML。
//! パネルが開いている間はフォーカスを奪われても浮遊パネルを閉じない(`panel::run_modal`)。
//! 結果は `Action::SettingsFileRead` / `Action::SettingsFileFailed` でコアへ返す。
use std::io;
use std::path::{Path, PathBuf};

use patrol_core::{Action, FileFailure};
use tauri::AppHandle;

use crate::{ipc, panel};

/// 保存パネルの既定のファイル名
const DEFAULT_FILE_NAME: &str = "patrol-settings.yaml";

/// 書き出したファイルの書き込みに失敗したときだけ、コアへ報告する操作になる
fn export_result(result: io::Result<()>) -> Option<Action> {
    result.err().map(|error| Action::SettingsFileFailed {
        failure: FileFailure::Write,
        message: error.to_string(),
    })
}

/// 読み込んだ内容、または読み込みの失敗をコアへ渡す操作にする
fn import_result(result: io::Result<String>) -> Action {
    match result {
        Ok(text) => Action::SettingsFileRead { text },
        Err(error) => Action::SettingsFileFailed {
            failure: FileFailure::Read,
            message: error.to_string(),
        },
    }
}

/// 保存パネルで選ばれた場所へ書き出す。選ばずに閉じたら何もしない
pub fn export(app: &AppHandle, text: String) {
    run_on_main(app, move |app| {
        let Some(path) = panel::run_modal(app, pick_save_path) else {
            return;
        };
        eprintln!("[patrol] 設定を書き出す: {}", path.display());
        if let Some(action) = export_result(std::fs::write(&path, text)) {
            apply(app, action);
        }
    });
}

/// 開くパネルで選ばれたファイルを読み、内容をコアへ渡す。選ばずに閉じたら何もしない
pub fn import(app: &AppHandle) {
    run_on_main(app, |app| {
        let Some(path) = panel::run_modal(app, pick_open_path) else {
            return;
        };
        eprintln!("[patrol] 設定を読み込む: {}", path.display());
        apply(app, import_result(read(&path)));
    });
}

fn read(path: &Path) -> io::Result<String> {
    std::fs::read_to_string(path)
}

fn apply(app: &AppHandle, action: Action) {
    if let Err(e) = ipc::apply(app, action) {
        eprintln!("[patrol] dispatch に失敗: {e}");
    }
}

/// パネルはメインスレッドで開く。呼び出し元(IPCのコマンドの処理の途中)のスタックの外で動かすため、いったんスレッドを挟む
fn run_on_main(app: &AppHandle, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || f(&handle));
    });
}

#[cfg(target_os = "macos")]
fn pick_save_path() -> Option<PathBuf> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseOK, NSSavePanel};
    use objc2_foundation::NSString;

    let mtm = MainThreadMarker::new()?;
    let panel = NSSavePanel::savePanel(mtm);
    panel.setAllowedContentTypes(&yaml_types());
    panel.setNameFieldStringValue(&NSString::from_str(DEFAULT_FILE_NAME));
    panel.setCanCreateDirectories(true);
    #[expect(
        clippy::disallowed_methods,
        reason = "`export` passes this function to `panel::run_modal`, and the modal is shown inside it"
    )]
    let response = panel.runModal();
    if response != NSModalResponseOK {
        return None;
    }
    panel
        .URL()?
        .path()
        .map(|path| PathBuf::from(path.to_string()))
}

#[cfg(target_os = "macos")]
fn pick_open_path() -> Option<PathBuf> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};

    let mtm = MainThreadMarker::new()?;
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setAllowedContentTypes(&yaml_types());
    panel.setAllowsMultipleSelection(false);
    panel.setCanChooseDirectories(false);
    #[expect(
        clippy::disallowed_methods,
        reason = "`import` passes this function to `panel::run_modal`, and the modal is shown inside it"
    )]
    let response = panel.runModal();
    if response != NSModalResponseOK {
        return None;
    }
    panel
        .URL()?
        .path()
        .map(|path| PathBuf::from(path.to_string()))
}

/// 拡張子 yaml と yml
#[cfg(target_os = "macos")]
fn yaml_types(
) -> objc2::rc::Retained<objc2_foundation::NSArray<objc2_uniform_type_identifiers::UTType>> {
    use objc2_foundation::{NSArray, NSString};
    use objc2_uniform_type_identifiers::UTType;

    let types: Vec<_> = ["yaml", "yml"]
        .into_iter()
        .filter_map(|extension| UTType::typeWithFilenameExtension(&NSString::from_str(extension)))
        .collect();
    NSArray::from_retained_slice(&types)
}

#[cfg(not(target_os = "macos"))]
fn pick_save_path() -> Option<PathBuf> {
    eprintln!("[patrol] 設定ファイルのダイアログはmacOSのみ対応 ({DEFAULT_FILE_NAME})");
    None
}

#[cfg(not(target_os = "macos"))]
fn pick_open_path() -> Option<PathBuf> {
    eprintln!("[patrol] 設定ファイルのダイアログはmacOSのみ対応");
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_successful_write_reports_nothing() {
        assert_eq!(export_result(Ok(())), None);
    }

    #[test]
    fn a_failed_write_is_reported_as_a_write_failure() {
        let error = io::Error::new(io::ErrorKind::PermissionDenied, "denied");

        assert_eq!(
            export_result(Err(error)),
            Some(Action::SettingsFileFailed {
                failure: FileFailure::Write,
                message: "denied".to_owned()
            })
        );
    }

    #[test]
    fn the_text_that_was_read_is_passed_to_the_core() {
        assert_eq!(
            import_result(Ok("channels: []".to_owned())),
            Action::SettingsFileRead {
                text: "channels: []".to_owned()
            }
        );
    }

    #[test]
    fn an_unreadable_file_is_reported_as_a_read_failure() {
        let directory = tempfile::tempdir().unwrap();

        let action = import_result(read(&directory.path().join("missing.yaml")));

        assert!(matches!(
            action,
            Action::SettingsFileFailed {
                failure: FileFailure::Read,
                ..
            }
        ));
    }

    #[test]
    fn a_file_that_is_not_utf8_is_reported_as_a_read_failure() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("binary.yaml");
        std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();

        assert!(matches!(
            import_result(read(&path)),
            Action::SettingsFileFailed {
                failure: FileFailure::Read,
                ..
            }
        ));
    }
}
