//! Permission, secure input, login item, Dock icon and bundle detection.

use std::path::Path;
use std::process::Command;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_core_graphics::{CGPreflightListenEventAccess, CGRequestListenEventAccess};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

const LISTEN_SETTINGS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent";

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

pub fn can_listen() -> bool {
    CGPreflightListenEventAccess()
}

pub fn request_listen() {
    // The answer arrives later; `can_listen` reports it.
    CGRequestListenEventAccess();
}

pub fn open_listen_settings() {
    match Command::new("open").arg(LISTEN_SETTINGS).status() {
        Ok(status) if status.success() => {}
        other => log::warn!("cannot open the privacy settings: {other:?}"),
    }
}

pub fn secure_input_active() -> bool {
    // SAFETY: takes nothing and only reads system state.
    unsafe { IsSecureEventInputEnabled() != 0 }
}

/// `<name>.app/Contents/MacOS/<exe>`.
fn in_bundle(exe: &Path) -> bool {
    let mut up = exe.ancestors().skip(1);
    let ends =
        |dir: Option<&Path>, name: &str| dir.and_then(Path::file_name) == Some(name.as_ref());
    ends(up.next(), "MacOS")
        && ends(up.next(), "Contents")
        && up
            .next()
            .is_some_and(|app| app.extension() == Some("app".as_ref()))
}

pub fn bundled() -> bool {
    std::env::current_exe().is_ok_and(|exe| in_bundle(&exe))
}

pub fn autostart_enabled() -> bool {
    if !bundled() {
        return false;
    }
    // SAFETY: class method with no preconditions.
    let service = unsafe { SMAppService::mainAppService() };
    // SAFETY: reads a property of a live object.
    let status = unsafe { service.status() };
    status == SMAppServiceStatus::Enabled
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    if !bundled() {
        return Err("Open at login only works when Upstroke runs from Upstroke.app".into());
    }
    if on == autostart_enabled() {
        return Ok(());
    }
    // SAFETY: class method with no preconditions.
    let service = unsafe { SMAppService::mainAppService() };
    let result = if on {
        // SAFETY: registers the running app bundle; errors are returned.
        unsafe { service.registerAndReturnError() }
    } else {
        // SAFETY: removes that registration; errors are returned.
        unsafe { service.unregisterAndReturnError() }
    };
    result.map_err(|e| e.localizedDescription().to_string())
}

pub fn set_dock_visible(visible: bool) {
    let Some(main_thread) = MainThreadMarker::new() else {
        log::warn!("the Dock icon can only be changed from the main thread");
        return;
    };
    let policy = if visible {
        NSApplicationActivationPolicy::Regular
    } else {
        NSApplicationActivationPolicy::Accessory
    };
    if !NSApplication::sharedApplication(main_thread).setActivationPolicy(policy) {
        log::warn!("macOS refused to change the Dock icon");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_a_bundle() {
        assert!(in_bundle(Path::new(
            "/Applications/Upstroke.app/Contents/MacOS/upstroke"
        )));
        assert!(!in_bundle(Path::new("/code/target/debug/upstroke")));
        assert!(!in_bundle(Path::new("/x/Contents/MacOS/upstroke")));
    }

    #[test]
    fn autostart_needs_a_bundle() {
        // The test binary is not bundled, so this never touches the login items.
        assert!(!bundled());
        assert!(!autostart_enabled());
        assert!(set_autostart(true).unwrap_err().contains(".app"));
    }
}
