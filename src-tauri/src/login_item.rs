//! ログイン時の自動起動(`Effect::SetLaunchAtLogin`)。Swift版と同じく `SMAppService.mainApp` に登録・解除する。
//! OSが状態を持つため、コアの保存値ではなくここの `is_enabled` が実際の状態になる。

#[cfg(target_os = "macos")]
mod macos {
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    pub fn is_enabled() -> bool {
        // SAFETY: 引数のない読み取り専用のメソッド
        unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        // SAFETY: 引数のないメソッド。失敗はNSErrorで返る
        let result = unsafe {
            let service = SMAppService::mainAppService();
            if enabled {
                service.registerAndReturnError()
            } else {
                service.unregisterAndReturnError()
            }
        };
        result.map_err(|error| error.localizedDescription().to_string())
    }
}

#[cfg(target_os = "macos")]
pub use macos::{is_enabled, set};

#[cfg(not(target_os = "macos"))]
pub fn is_enabled() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn set(_enabled: bool) -> Result<(), String> {
    Err("ログイン項目はmacOSのみ対応".to_owned())
}
