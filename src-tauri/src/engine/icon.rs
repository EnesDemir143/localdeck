//! A project's own icon, looked up in the handful of places frameworks and tools put one.
//!
//! Never walks the repository. Read only when the UI asks for it, not on every scan.

use std::fs;
use std::path::{Path, PathBuf};

/// Room for a 512 px icon, yet small enough to hand to the UI inline.
const MAX_ICON_BYTES: u64 = 256 * 1024;

/// Best first: drawn as an app icon, then sharp web icons, then logos. An `.ico` comes last because
/// it is often only 16 px.
const NAMES: &[&str] = &[
    "apple-touch-icon.png",
    "128x128.png",
    "icon.svg",
    "icon.png",
    "favicon.svg",
    "favicon.png",
    "logo.svg",
    "logo.png",
    "favicon.ico",
];

/// Relative to the project root; `""` is the root itself.
const FOLDERS: &[&str] = &[
    "",
    "public",
    "static",
    "src-tauri/icons",
    "app",
    "src/app",
    "assets",
    "assets/img",
    "assets/images",
    "src/assets",
    "build",
    "resources",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectIcon {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

/// `root` is canonical, as stored for every project.
pub fn find_icon(root: &Path) -> Option<ProjectIcon> {
    let mut usual = NAMES.iter().flat_map(|name| {
        FOLDERS
            .iter()
            .map(move |folder| root.join(folder).join(name))
    });
    usual.find_map(|path| read_icon(root, &path)).or_else(|| {
        xcode_icons(root)
            .iter()
            .find_map(|path| read_icon(root, path))
    })
}

/// `<target>/Assets.xcassets/AppIcon.appiconset/*`, the biggest (sharpest) first.
fn xcode_icons(root: &Path) -> Vec<PathBuf> {
    let Ok(targets) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut icons: Vec<(u64, PathBuf)> = targets
        .flatten()
        .filter_map(|target| {
            fs::read_dir(target.path().join("Assets.xcassets/AppIcon.appiconset")).ok()
        })
        .flat_map(|icons| icons.flatten())
        .filter_map(|icon| Some((icon.metadata().ok()?.len(), icon.path())))
        .collect();
    icons.sort_unstable_by(|a, b| b.cmp(a));
    icons.into_iter().map(|(_, path)| path).collect()
}

fn read_icon(root: &Path, path: &Path) -> Option<ProjectIcon> {
    let mime = match path.extension()?.to_str()? {
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        _ => return None,
    };
    // A link may point anywhere; only the project's own files are handed to the UI.
    let path = fs::canonicalize(path)
        .ok()
        .filter(|p| p.starts_with(root))?;
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_ICON_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    Some(ProjectIcon { mime, bytes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn project(files: &[(&str, &[u8])]) -> (TempDir, PathBuf) {
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        for (path, bytes) in files {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        (tmp, root)
    }

    fn found(root: &Path) -> Option<(&'static str, Vec<u8>)> {
        find_icon(root).map(|icon| (icon.mime, icon.bytes))
    }

    #[test]
    fn an_app_icon_beats_a_logo_beats_an_ico_whatever_folder_they_are_in() {
        let (_tmp, root) = project(&[
            ("favicon.ico", b"ico"),
            ("public/logo.svg", b"logo"),
            ("assets/img/apple-touch-icon.png", b"touch"),
        ]);
        assert_eq!(found(&root), Some(("image/png", b"touch".to_vec())));
        fs::remove_file(root.join("assets/img/apple-touch-icon.png")).unwrap();
        assert_eq!(found(&root), Some(("image/svg+xml", b"logo".to_vec())));
        fs::remove_file(root.join("public/logo.svg")).unwrap();
        assert_eq!(found(&root), Some(("image/x-icon", b"ico".to_vec())));
        fs::remove_file(root.join("favicon.ico")).unwrap();
        assert_eq!(found(&root), None);
    }

    #[test]
    fn an_xcode_project_uses_its_biggest_icon_that_fits() {
        let set = "Meter/Assets.xcassets/AppIcon.appiconset";
        let huge = vec![0; MAX_ICON_BYTES as usize + 1];
        let (_tmp, root) = project(&[
            (&format!("{set}/icon_16x16.png"), b"16"),
            (&format!("{set}/icon_128x128.png"), b"128 px"),
            (&format!("{set}/icon_512x512@2x.png"), &huge),
            (&format!("{set}/Contents.json"), b"{ \"images\": [] }"),
        ]);
        assert_eq!(found(&root), Some(("image/png", b"128 px".to_vec())));
    }

    #[test]
    fn empty_files_and_links_out_of_the_project_are_skipped() {
        let (_elsewhere, outside) = project(&[("secret.png", b"secret")]);
        let (_tmp, root) = project(&[("icon.png", b""), ("logo.png", b"logo")]);
        std::os::unix::fs::symlink(outside.join("secret.png"), root.join("favicon.png")).unwrap();
        assert_eq!(found(&root), Some(("image/png", b"logo".to_vec())));
    }
}
