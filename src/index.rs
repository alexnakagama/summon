//! Index of installed applications, read from `.desktop` files.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use freedesktop_desktop_entry::DesktopEntry;

/// Only the untranslated values are used: summon understands English only.
const NO_LOCALES: &[&str] = &[];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub keywords: Vec<String>,
    pub path: PathBuf,
}

/// The `applications` directories of this session, highest priority first.
pub fn default_dirs() -> Vec<PathBuf> {
    freedesktop_desktop_entry::default_paths().collect()
}

/// Reads every launchable app under `dirs`. The first file with a given id wins,
/// even when it hides the app.
pub fn scan(dirs: &[PathBuf]) -> Vec<AppEntry> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for dir in dirs {
        scan_dir(dir, "", &mut seen, &mut apps);
    }
    apps
}

/// `prefix` holds the subdirectory part of the id, as in `kde-` for `kde/foo.desktop`.
fn scan_dir(dir: &Path, prefix: &str, seen: &mut HashSet<String>, apps: &mut Vec<AppEntry>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let path = entry.path();
        let file_name = entry.file_name();
        let Some(file_name) = file_name.to_str() else {
            continue;
        };
        // `file_type` does not follow symlinks, so directory loops are impossible.
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            scan_dir(&path, &format!("{prefix}{file_name}-"), seen, apps);
            continue;
        }
        let Some(stem) = file_name.strip_suffix(".desktop") else {
            continue;
        };
        let id = format!("{prefix}{stem}");
        if !seen.insert(id.clone()) {
            continue;
        }
        if let Some(app) = read_app(id, path) {
            apps.push(app);
        }
    }
}

fn read_app(id: String, path: PathBuf) -> Option<AppEntry> {
    let entry = DesktopEntry::from_path(&path, Some(NO_LOCALES)).ok()?;
    if entry.type_() != Some("Application") || entry.no_display() || entry.hidden() {
        return None;
    }
    Some(AppEntry {
        name: entry.name(NO_LOCALES)?.into_owned(),
        generic_name: entry.generic_name(NO_LOCALES).map(|n| n.into_owned()),
        keywords: entry
            .keywords(NO_LOCALES)
            .unwrap_or_default()
            .into_iter()
            .filter(|k| !k.is_empty())
            .map(|k| k.into_owned())
            .collect(),
        id,
        path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures() -> Vec<AppEntry> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/applications");
        scan(&[root.join("user"), root.join("system"), root.join("missing")])
    }

    #[test]
    fn lists_only_launchable_apps() {
        let mut ids: Vec<_> = fixtures().into_iter().map(|a| a.id).collect();
        ids.sort();
        assert_eq!(ids, ["org.kde.kcalc", "org.mozilla.firefox", "sub-nested"]);
    }

    #[test]
    fn first_dir_wins_and_fields_are_read() {
        let apps = fixtures();
        let firefox = apps.iter().find(|a| a.id == "org.mozilla.firefox").unwrap();
        assert_eq!(firefox.name, "Firefox (user)");
        assert_eq!(firefox.generic_name.as_deref(), Some("Web Browser"));
        assert_eq!(firefox.keywords, ["internet", "www"]);
        assert!(firefox.path.ends_with("user/org.mozilla.firefox.desktop"));
    }
}
