//! Launch at login (`Effect::SetLaunchAtLogin`). As in the Swift app, it registers and unregisters `SMAppService.mainApp`.
//! The OS holds the state, so `is_enabled` here, not the core's stored value, is the actual state.

#[cfg(target_os = "macos")]
mod macos {
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    pub fn is_enabled() -> bool {
        // SAFETY: a read-only method with no arguments
        unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        // SAFETY: a method with no arguments. A failure comes back as an NSError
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
