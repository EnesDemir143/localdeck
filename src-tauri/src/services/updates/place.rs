//! Where this LocalDeck is installed, and whether an update could take its place.

use std::path::{Path, PathBuf};
use tauri::{AppHandle, Runtime as TauriRuntime};

/// The executable of an installation that can replace itself: one inside a macOS app, or an
/// AppImage. `None` for what a package manager installed and for a build that isn't packaged.
#[cfg(target_os = "macos")]
pub fn self_updating_executable<R: TauriRuntime>(_app: &AppHandle<R>) -> Option<PathBuf> {
    // Tauri calls every macOS build an app, one that runs from `target` too, so look at the path.
    let executable = tauri::utils::platform::current_exe().ok()?;
    app_bundle(&executable).is_some().then_some(executable)
}

#[cfg(target_os = "linux")]
pub fn self_updating_executable<R: TauriRuntime>(app: &AppHandle<R>) -> Option<PathBuf> {
    use tauri::utils::{config::BundleType, platform::bundle_type};
    use tauri::Manager;
    // The variable alone is not enough: a program started by another AppImage inherits it.
    (bundle_type() == Some(BundleType::AppImage))
        .then(|| app.env().appimage.map(PathBuf::from))
        .flatten()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn self_updating_executable<R: TauriRuntime>(_app: &AppHandle<R>) -> Option<PathBuf> {
    None
}

/// `/Applications/LocalDeck.app` for the executable inside it.
fn app_bundle(executable: &Path) -> Option<&Path> {
    let macos = executable
        .parent()
        .filter(|dir| dir.ends_with("Contents/MacOS"))?;
    macos
        .ancestors()
        .nth(2)
        .filter(|bundle| bundle.extension().is_some_and(|ext| ext == "app"))
}

/// Whether the user may replace the installation. Not in a mounted disk image, nor where macOS runs
/// an app that is still in the download folder: both are read-only. Asked beforehand, because the
/// installer would otherwise ask for an administrator's password.
pub fn is_replaceable(executable: &Path) -> bool {
    let installed = app_bundle(executable).unwrap_or(executable);
    // Moving a folder needs write access to the folder itself as well.
    is_writable(installed) && installed.parent().is_some_and(is_writable)
}

#[cfg(unix)]
fn is_writable(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `path` is a valid NUL-terminated string that outlives the call, which only reads it.
    unsafe { libc::access(path.as_ptr(), libc::W_OK) == 0 }
}

#[cfg(not(unix))]
fn is_writable(_path: &Path) -> bool {
    false
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn only_an_executable_inside_an_app_has_a_bundle() {
        let bundle = |path: &str| app_bundle(Path::new(path)).map(Path::to_path_buf);
        assert_eq!(
            bundle("/Applications/LocalDeck.app/Contents/MacOS/localdeck"),
            Some("/Applications/LocalDeck.app".into())
        );
        assert_eq!(bundle("/src/target/debug/localdeck"), None);
        assert_eq!(bundle("/src/Contents/MacOS/localdeck"), None);
    }

    #[test]
    fn a_read_only_folder_is_not_replaceable() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("apps");
        let macos = folder.join("LocalDeck.app/Contents/MacOS");
        fs::create_dir_all(&macos).unwrap();
        let app = macos.join("localdeck");
        let image = folder.join("LocalDeck.AppImage");
        fs::write(&app, "").unwrap();
        fs::write(&image, "").unwrap();
        assert!(is_replaceable(&app));
        assert!(is_replaceable(&image));
        assert!(!is_replaceable(&folder.join("moved away")));

        fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
        // SAFETY: no preconditions. Root may write everywhere.
        let root = unsafe { libc::geteuid() } == 0;
        let replaceable = [is_replaceable(&app), is_replaceable(&image)];
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(replaceable, [root, root]);
    }
}
