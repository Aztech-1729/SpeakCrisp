//! Launch-at-login (autostart) handling.
//!
//! Windows uses a quoted command in the current user's Run key. macOS 13+
//! registers a login item via `SMAppService`. The plugin's launch agent plist carries no app
//! association, so the System Settings Login Items pane attributes it to the
//! code-signing certificate's developer name instead of the app (#337).
//! `SMAppService` login items are attributed to the app bundle itself and
//! appear under "Open at Login" with the app's name and icon.

use tauri::AppHandle;
#[cfg(not(target_os = "windows"))]
use tauri_plugin_autostart::ManagerExt;

/// Apply the user's autostart preference using the best mechanism for the
/// current platform.
///
pub fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if macos::login_item_api_available() {
        macos::remove_plugin_launch_agent(app);
        return macos::set_login_item(enabled);
    }

    #[cfg(target_os = "windows")]
    {
        windows::set_login_item(&app.package_info().name, enabled).map_err(|e| e.to_string())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let manager = app.autolaunch();
        if enabled {
            manager.enable()
        } else if manager.is_enabled().map_err(|e| e.to_string())? {
            manager.disable()
        } else {
            Ok(())
        }
        .map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use std::ffi::OsString;
    use std::io::{self, ErrorKind};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use winreg::{
        enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
        RegKey,
    };

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    pub(super) fn set_login_item(name: &str, enabled: bool) -> io::Result<()> {
        let current_user = RegKey::predef(HKEY_CURRENT_USER);
        if enabled {
            let command = launch_command(&std::env::current_exe()?)?;
            let (key, _) = current_user.create_subkey(RUN_KEY)?;
            key.set_value(name, &command)
        } else {
            match current_user
                .open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
                .and_then(|key| key.delete_value(name))
            {
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                result => result,
            }
        }
    }

    fn launch_command(exe: &Path) -> io::Result<OsString> {
        // The Run value is a command line, so quote paths with spaces. Keep
        // the original Windows path instead of converting it to UTF-8.
        let mut command = OsString::from("\"");
        command.push(exe);
        command.push("\"");
        if command.encode_wide().count() > 260 {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "The SpeakCrisp path is too long for Windows startup registration",
            ));
        }
        Ok(command)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn startup_command_quotes_the_whole_unicode_path() {
            let path = Path::new(r"C:\Users\Renée Jones\AppData\Local\SpeakCrisp\speakcrisp.exe");
            assert_eq!(
                launch_command(path).unwrap(),
                OsString::from(
                    "\"C:\\Users\\Renée Jones\\AppData\\Local\\SpeakCrisp\\speakcrisp.exe\""
                )
            );
        }

        #[test]
        fn startup_command_rejects_a_path_over_the_run_key_limit() {
            let path = format!(r"C:\{}\speakcrisp.exe", "long-name\\".repeat(25));
            assert_eq!(
                launch_command(Path::new(&path)).unwrap_err().kind(),
                ErrorKind::InvalidInput
            );
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::path::{Path, PathBuf};

    use objc2::runtime::AnyClass;
    use objc2_service_management::{SMAppService, SMAppServiceStatus};
    use tauri::{AppHandle, Manager};

    /// `SMAppService` requires macOS 13. The ServiceManagement framework is
    /// linked unconditionally (it has existed since 10.6), so looking up the
    /// class doubles as the OS version check: present exactly when the API is
    /// usable.
    pub fn login_item_api_available() -> bool {
        AnyClass::get(c"SMAppService").is_some()
    }

    /// Register or unregister the app as a login item, skipping the call when
    /// the service is already in the requested state (unregistering a
    /// never-registered service returns an error on every launch otherwise).
    pub fn set_login_item(enabled: bool) -> Result<(), String> {
        let service = unsafe { SMAppService::mainAppService() };
        let status = unsafe { service.status() };

        if enabled {
            if status == SMAppServiceStatus::Enabled {
                return Ok(());
            }
            unsafe { service.registerAndReturnError() }.map_err(|e| e.to_string())?;
            log::info!("Registered login item via SMAppService");
        } else {
            if status == SMAppServiceStatus::NotRegistered || status == SMAppServiceStatus::NotFound
            {
                return Ok(());
            }
            unsafe { service.unregisterAndReturnError() }.map_err(|e| e.to_string())?;
            log::info!("Unregistered login item via SMAppService");
        }
        Ok(())
    }

    /// Remove the launch agent plist that tauri-plugin-autostart (via the
    /// auto-launch crate) wrote on older versions, so login doesn't start the
    /// app twice after migrating to `SMAppService`. Runs on every launch;
    /// missing file is the normal case.
    pub fn remove_plugin_launch_agent(app: &AppHandle) {
        let Ok(home) = app.path().home_dir() else {
            return;
        };
        remove_launch_agent_file(&plugin_launch_agent_path(&home, &app.package_info().name));
    }

    /// Path of the plist the auto-launch crate writes:
    /// `~/Library/LaunchAgents/{app name}.plist`.
    fn plugin_launch_agent_path(home: &Path, app_name: &str) -> PathBuf {
        home.join("Library")
            .join("LaunchAgents")
            .join(format!("{}.plist", app_name))
    }

    fn remove_launch_agent_file(path: &Path) {
        match std::fs::remove_file(path) {
            Ok(()) => log::info!("Removed legacy autostart launch agent {:?}", path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => log::warn!("Failed to remove legacy launch agent {:?}: {}", path, e),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Validates the assumption `login_item_api_available` rests on: the
        /// ServiceManagement framework is linked into the binary, so the
        /// class lookup finds `SMAppService` whenever the host is macOS 13+
        /// (which anything able to build this crate is).
        #[test]
        fn sm_app_service_class_resolves() {
            assert!(login_item_api_available());
        }

        #[test]
        fn launch_agent_path_matches_auto_launch_crate() {
            let path = plugin_launch_agent_path(Path::new("/Users/someone"), "Handy");
            assert_eq!(
                path,
                Path::new("/Users/someone/Library/LaunchAgents/Handy.plist")
            );
        }

        #[test]
        fn removes_existing_launch_agent() {
            let dir = tempfile::tempdir().unwrap();
            let plist = dir.path().join("Handy.plist");
            std::fs::write(&plist, "<plist/>").unwrap();

            remove_launch_agent_file(&plist);
            assert!(!plist.exists());
        }

        #[test]
        fn missing_launch_agent_is_a_no_op() {
            let dir = tempfile::tempdir().unwrap();
            remove_launch_agent_file(&dir.path().join("Handy.plist"));
        }
    }
}
