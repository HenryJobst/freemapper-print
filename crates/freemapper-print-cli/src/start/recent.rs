// SPDX-License-Identifier: AGPL-3.0-or-later

//! The list of recently opened projects, kept in `recent.json` in the user's config folder.
// Used from the start page routes only (a later task); that task removes this allow.
#![allow(dead_code)]

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// The most projects the list keeps.
pub const MAX: usize = 10;

const FILE_NAME: &str = "recent.json";

/// The recent-projects list. Only associated functions; the state lives in the file.
pub struct Recent;

/// The folder that holds `recent.json`: `freemapper-print` in the user's config folder.
pub fn recent_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("freemapper-print"))
}

impl Recent {
    /// Reads the list, newest first. A missing or broken file reads as empty; relative and
    /// non-string entries are dropped.
    pub fn load(dir: &Path) -> Vec<PathBuf> {
        let Ok(text) = std::fs::read_to_string(dir.join(FILE_NAME)) else {
            return Vec::new();
        };
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
            return Vec::new();
        };
        let Some(items) = value.get("projects").and_then(|p| p.as_array()) else {
            return Vec::new();
        };
        let mut list: Vec<PathBuf> = Vec::new();
        for path in items
            .iter()
            .filter_map(|v| v.as_str())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
        {
            if !list.contains(&path) {
                list.push(path);
            }
        }
        list.truncate(MAX);
        list
    }

    /// Puts `project` (an absolute path) at the front, removes duplicates and keeps `MAX` entries.
    pub fn push(dir: &Path, project: &Path) -> io::Result<()> {
        if !project.is_absolute() {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "the project path is not absolute",
            ));
        }
        let mut list = Self::load(dir);
        list.retain(|p| p != project);
        list.insert(0, project.to_path_buf());
        list.truncate(MAX);
        let mut paths: Vec<&str> = Vec::with_capacity(list.len());
        for p in &list {
            paths.push(p.to_str().ok_or_else(|| {
                io::Error::new(
                    ErrorKind::InvalidInput,
                    "the project path is not valid UTF-8",
                )
            })?);
        }
        let json = serde_json::json!({ "projects": paths });
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE_NAME}.{}.tmp", std::process::id()));
        let written = std::fs::write(&tmp, json.to_string())
            .and_then(|()| std::fs::rename(&tmp, dir.join(FILE_NAME)));
        if written.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        written
    }

    /// Drops the paths whose file is gone.
    pub fn visible(list: Vec<PathBuf>) -> Vec<PathBuf> {
        list.into_iter().filter(|p| p.is_file()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name).join("freemapper-print.toml");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "").unwrap();
        p
    }

    #[test]
    fn push_puts_the_newest_first_without_duplicates() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("cfg");
        let (a, b) = (project(t.path(), "a"), project(t.path(), "b"));
        Recent::push(&dir, &a).unwrap();
        Recent::push(&dir, &b).unwrap();
        Recent::push(&dir, &a).unwrap();
        assert_eq!(Recent::load(&dir), vec![a, b]);
    }

    #[test]
    fn the_list_holds_ten() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("cfg");
        let all: Vec<PathBuf> = (0..12)
            .map(|i| t.path().join(format!("p{i}.toml")))
            .collect();
        for p in &all {
            Recent::push(&dir, p).unwrap();
        }
        let got = Recent::load(&dir);
        assert_eq!(got.len(), MAX);
        assert_eq!(got[0], all[11]);
        assert_eq!(got[9], all[2]);
    }

    #[test]
    fn a_broken_file_reads_as_empty() {
        let t = tempfile::tempdir().unwrap();
        assert!(Recent::load(&t.path().join("missing")).is_empty());
        std::fs::write(t.path().join(FILE_NAME), "{not json").unwrap();
        assert!(Recent::load(t.path()).is_empty());
        std::fs::write(t.path().join(FILE_NAME), r#"{"projects": 3}"#).unwrap();
        assert!(Recent::load(t.path()).is_empty());
    }

    #[test]
    fn relative_paths_are_ignored_on_load_and_refused_on_push() {
        let t = tempfile::tempdir().unwrap();
        let err = Recent::push(t.path(), Path::new("rel/p.toml")).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        let abs = t.path().join("p.toml");
        let json = serde_json::json!({"projects": ["rel/p.toml", 5, abs]});
        std::fs::write(t.path().join(FILE_NAME), json.to_string()).unwrap();
        assert_eq!(Recent::load(t.path()), vec![abs]);
    }

    #[test]
    fn a_deleted_project_is_not_visible() {
        let t = tempfile::tempdir().unwrap();
        let a = project(t.path(), "a");
        let gone = t.path().join("gone.toml");
        assert_eq!(Recent::visible(vec![gone, a.clone()]), vec![a]);
    }

    #[test]
    fn an_unwritable_dir_gives_an_error_not_a_panic() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("file");
        std::fs::write(&file, "x").unwrap();
        // A folder below a regular file can never be created, on any platform.
        let r = Recent::push(&file.join("cfg"), &t.path().join("p.toml"));
        assert!(r.is_err());
    }

    #[test]
    fn a_directory_in_the_list_is_not_visible() {
        let t = tempfile::tempdir().unwrap();
        assert!(Recent::visible(vec![t.path().to_path_buf()]).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_is_not_utf8_is_refused() {
        use std::os::unix::ffi::OsStrExt;
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("cfg");
        let bad = t.path().join(std::ffi::OsStr::from_bytes(b"p\xff.toml"));
        let err = Recent::push(&dir, &bad).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert!(!dir.join(FILE_NAME).exists());
    }

    #[test]
    fn an_empty_file_and_a_top_level_array_read_as_empty() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join(FILE_NAME), "").unwrap();
        assert!(Recent::load(t.path()).is_empty());
        std::fs::write(t.path().join(FILE_NAME), "[]").unwrap();
        assert!(Recent::load(t.path()).is_empty());
    }

    #[test]
    fn a_file_with_a_byte_order_mark_loads() {
        let t = tempfile::tempdir().unwrap();
        let abs = t.path().join("p.toml");
        let json = format!("\u{feff}{}", serde_json::json!({"projects": [abs]}));
        std::fs::write(t.path().join(FILE_NAME), json).unwrap();
        assert_eq!(Recent::load(t.path()), vec![abs]);
    }

    #[test]
    fn a_hand_edited_file_is_capped_and_deduplicated() {
        let t = tempfile::tempdir().unwrap();
        let mut all: Vec<PathBuf> = (0..11).map(|i| t.path().join(format!("p{i}"))).collect();
        all.insert(3, all[0].clone());
        assert_eq!(all.len(), 12);
        let json = serde_json::json!({ "projects": all });
        std::fs::write(t.path().join(FILE_NAME), json.to_string()).unwrap();
        let got = Recent::load(t.path());
        assert_eq!(got.len(), MAX);
        assert_eq!(got.iter().filter(|p| **p == all[0]).count(), 1);
        assert_eq!(got[..3], all[..3]);
    }

    #[test]
    fn a_successful_push_leaves_only_the_list() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("cfg");
        Recent::push(&dir, &t.path().join("p.toml")).unwrap();
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from(FILE_NAME)]);
    }
}
