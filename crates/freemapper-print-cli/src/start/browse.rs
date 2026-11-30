// SPDX-License-Identifier: AGPL-3.0-or-later

//! The file browser of the start page: folders and the files of one kind, the start places and the
//! default folder for a new project.
// Used from the start page routes only (a later task); that task removes this allow.
#![allow(dead_code)]

use freemapper_print::project::Date;
use serde::Serialize;
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Which files a listing shows besides the folders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kinds {
    /// `.omap` files.
    Omap,
    /// `.ppen` and `.xml` files.
    Courses,
    /// No files, folders only.
    Folder,
}

impl Kinds {
    fn extensions(self) -> &'static [&'static str] {
        match self {
            Kinds::Omap => &["omap"],
            Kinds::Courses => &["ppen", "xml"],
            Kinds::Folder => &[],
        }
    }
}

/// A folder or file in a listing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
}

/// A start place: the documents folder, the home folder or a drive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    pub name: String,
    pub path: String,
}

/// The answer of one browse call.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Listing {
    pub dir: Option<PathBuf>,
    pub parent: Option<PathBuf>,
    pub folders: Vec<Entry>,
    pub files: Vec<Entry>,
    pub places: Vec<Place>,
}

/// Why a folder cannot be listed.
#[derive(Debug, PartialEq, Eq)]
pub enum BrowseError {
    NotAbsolute,
    Dotted,
    NotAFolder,
    Unreadable(String),
}

impl fmt::Display for BrowseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BrowseError::NotAbsolute => f.write_str("The folder path must be absolute."),
            BrowseError::Dotted => f.write_str("The folder path must not contain \"..\"."),
            BrowseError::NotAFolder => f.write_str("This path is not a folder."),
            BrowseError::Unreadable(why) if why.is_empty() => {
                f.write_str("The folder cannot be read.")
            }
            BrowseError::Unreadable(why) => write!(f, "The folder cannot be read: {why}."),
        }
    }
}

/// Lists `dir`: its folders and the files of `kinds`, each sorted by name without regard to case,
/// without hidden entries. Without `dir` it gives only the start places.
pub fn browse(dir: Option<&Path>, kinds: Kinds) -> Result<Listing, BrowseError> {
    let Some(dir) = dir else {
        return Ok(Listing {
            dir: None,
            parent: None,
            folders: Vec::new(),
            files: Vec::new(),
            places: places(),
        });
    };
    if !dir.is_absolute() {
        return Err(BrowseError::NotAbsolute);
    }
    if dir.components().any(|c| c == Component::ParentDir) {
        return Err(BrowseError::Dotted);
    }
    if !dir.is_dir() {
        return Err(BrowseError::NotAFolder);
    }
    let read = fs::read_dir(dir).map_err(|e| unreadable(&e))?;
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for item in read.flatten() {
        let Some(name) = item.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let path = item.path();
        let Some(path_text) = path.to_str().map(str::to_owned) else {
            continue;
        };
        // One `metadata` call follows a link to what it points to and no further.
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if is_hidden(&name, &meta) {
            continue;
        }
        let entry = Entry {
            name,
            path: path_text,
        };
        if meta.is_dir() {
            folders.push(entry);
        } else if meta.is_file() && has_extension(&path, kinds) {
            files.push(entry);
        }
    }
    sort_entries(&mut folders);
    sort_entries(&mut files);
    Ok(Listing {
        dir: Some(dir.to_path_buf()),
        parent: dir.parent().map(Path::to_path_buf),
        folders,
        files,
        places: Vec::new(),
    })
}

fn sort_entries(entries: &mut [Entry]) {
    entries.sort_by_key(|e| (e.name.to_lowercase(), e.name.clone()));
}

fn unreadable(e: &std::io::Error) -> BrowseError {
    use std::io::ErrorKind;
    BrowseError::Unreadable(
        match e.kind() {
            ErrorKind::PermissionDenied => "permission denied",
            ErrorKind::NotFound => "it does not exist",
            _ => "",
        }
        .to_owned(),
    )
}

fn has_extension(path: &Path, kinds: Kinds) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .is_some_and(|e| kinds.extensions().contains(&e.as_str()))
}

fn is_hidden(name: &str, meta: &fs::Metadata) -> bool {
    if name.starts_with('.') {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Hidden (0x2) or system (0x4).
        if meta.file_attributes() & 0x6 != 0 {
            return true;
        }
    }
    let _ = meta;
    false
}

/// The start places that exist: documents folder, home folder and, on Windows, the drives.
pub fn places() -> Vec<Place> {
    let mut out = Vec::new();
    for (name, dir) in [
        ("Documents", dirs::document_dir()),
        ("Home", dirs::home_dir()),
    ] {
        if let Some(path) = dir
            .filter(|d| d.is_dir())
            .and_then(|d| d.to_str().map(str::to_owned))
        {
            out.push(Place {
                name: name.to_owned(),
                path,
            });
        }
    }
    #[cfg(windows)]
    for letter in 'A'..='Z' {
        let path = format!("{letter}:\\");
        if Path::new(&path).is_dir() {
            out.push(Place {
                name: format!("{letter}:"),
                path,
            });
        }
    }
    out
}

/// The folder under which new projects go: `freemapper` in the documents folder, else in the home
/// folder, else in the current folder (the folder freemapper itself uses).
pub fn default_root() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default()
        .join("freemapper")
}

/// `<root>/<map name>-<date>`, with `-2`, `-3` and so on while that path exists.
pub fn default_folder(root: &Path, map: &Path, today: Date) -> PathBuf {
    let stem = map
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "map".to_owned());
    let base = format!("{stem}-{today}");
    let first = root.join(&base);
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| root.join(format!("{base}-{n}")))
        .find(|p| !p.exists())
        .expect("an unused name exists")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.name.as_str()).collect()
    }

    fn sample() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        fs::create_dir(p.join("b-folder")).unwrap();
        fs::create_dir(p.join("A-folder")).unwrap();
        fs::create_dir(p.join(".hidden-folder")).unwrap();
        fs::write(p.join("zeta.omap"), "").unwrap();
        fs::write(p.join("Alpha.OMAP"), "").unwrap();
        fs::write(p.join("course.ppen"), "").unwrap();
        fs::write(p.join("courses.xml"), "").unwrap();
        fs::write(p.join("notes.txt"), "").unwrap();
        fs::write(p.join(".hidden.omap"), "").unwrap();
        dir
    }

    #[test]
    fn lists_folders_and_the_wanted_files_sorted() {
        let dir = sample();
        let l = browse(Some(dir.path()), Kinds::Omap).unwrap();
        assert_eq!(l.dir.as_deref(), Some(dir.path()));
        assert_eq!(l.parent.as_deref(), dir.path().parent());
        assert_eq!(names(&l.folders), ["A-folder", "b-folder"]);
        assert_eq!(names(&l.files), ["Alpha.OMAP", "zeta.omap"]);
        assert!(l.places.is_empty());
        assert_eq!(
            l.files[0].path,
            dir.path().join("Alpha.OMAP").to_string_lossy()
        );
    }

    #[test]
    fn omap_kind_shows_only_omap() {
        let dir = sample();
        let l = browse(Some(dir.path()), Kinds::Omap).unwrap();
        assert!(
            l.files
                .iter()
                .all(|f| f.name.to_lowercase().ends_with(".omap"))
        );
    }

    #[test]
    fn courses_kind_shows_ppen_and_xml() {
        let dir = sample();
        let l = browse(Some(dir.path()), Kinds::Courses).unwrap();
        assert_eq!(names(&l.files), ["course.ppen", "courses.xml"]);
    }

    #[test]
    fn folder_kind_lists_no_files() {
        let dir = sample();
        let l = browse(Some(dir.path()), Kinds::Folder).unwrap();
        assert_eq!(names(&l.folders), ["A-folder", "b-folder"]);
        assert!(l.files.is_empty());
    }

    #[test]
    fn hidden_entries_are_left_out() {
        let dir = sample();
        let l = browse(Some(dir.path()), Kinds::Omap).unwrap();
        assert!(
            l.folders
                .iter()
                .chain(&l.files)
                .all(|e| !e.name.starts_with('.'))
        );
    }

    #[test]
    fn a_relative_path_is_refused() {
        let err = browse(Some(Path::new("some/where")), Kinds::Omap).unwrap_err();
        assert_eq!(err, BrowseError::NotAbsolute);
    }

    #[test]
    fn a_path_with_dots_is_refused() {
        let dir = sample();
        let dotted = dir.path().join("b-folder").join("..");
        let err = browse(Some(&dotted), Kinds::Omap).unwrap_err();
        assert_eq!(err, BrowseError::Dotted);
    }

    #[test]
    fn a_file_is_no_folder() {
        let dir = sample();
        let err = browse(Some(&dir.path().join("notes.txt")), Kinds::Omap).unwrap_err();
        assert_eq!(err, BrowseError::NotAFolder);
        let err = browse(Some(&dir.path().join("missing")), Kinds::Omap).unwrap_err();
        assert_eq!(err, BrowseError::NotAFolder);
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_folder_gives_a_message() {
        use std::os::unix::fs::PermissionsExt;
        let dir = sample();
        let locked = dir.path().join("b-folder");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let result = browse(Some(&locked), Kinds::Omap);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        if result.is_ok() {
            // Running as root: the mode does not stop the read.
            return;
        }
        let err = result.unwrap_err();
        assert!(matches!(err, BrowseError::Unreadable(_)));
        assert_eq!(
            err.to_string(),
            "The folder cannot be read: permission denied."
        );
    }

    #[test]
    fn unreadable_sentences_are_plain() {
        use std::io::{Error, ErrorKind};
        let text = |k| unreadable(&Error::from(k)).to_string();
        assert_eq!(
            text(ErrorKind::PermissionDenied),
            "The folder cannot be read: permission denied."
        );
        assert_eq!(
            text(ErrorKind::NotFound),
            "The folder cannot be read: it does not exist."
        );
        assert_eq!(text(ErrorKind::Other), "The folder cannot be read.");
    }

    #[test]
    fn names_that_differ_only_in_case_sort_the_same_way_every_time() {
        let e = |n: &str| Entry {
            name: n.to_owned(),
            path: n.to_owned(),
        };
        let mut a = vec![e("a.omap"), e("A.omap"), e("b.omap")];
        let mut b = vec![e("b.omap"), e("A.omap"), e("a.omap")];
        sort_entries(&mut a);
        sort_entries(&mut b);
        assert_eq!(a, b);
    }

    #[cfg(unix)]
    #[test]
    fn links_are_listed_as_what_they_point_to() {
        let dir = sample();
        let p = dir.path();
        std::os::unix::fs::symlink(p.join("b-folder"), p.join("link-dir")).unwrap();
        std::os::unix::fs::symlink(p.join("zeta.omap"), p.join("link.omap")).unwrap();
        std::os::unix::fs::symlink(p.join("notes.txt"), p.join("link.txt")).unwrap();
        std::os::unix::fs::symlink(p.join("gone"), p.join("broken.omap")).unwrap();
        let l = browse(Some(p), Kinds::Omap).unwrap();
        assert!(names(&l.folders).contains(&"link-dir"));
        assert!(names(&l.files).contains(&"link.omap"));
        assert!(!names(&l.files).contains(&"link.txt"));
        assert!(!names(&l.files).contains(&"broken.omap"));
    }

    #[test]
    fn without_dir_it_gives_places_only() {
        let l = browse(None, Kinds::Omap).unwrap();
        assert!(l.dir.is_none() && l.parent.is_none());
        assert!(l.folders.is_empty() && l.files.is_empty());
        assert_eq!(l.places, places());
        assert!(places().iter().all(|p| Path::new(&p.path).is_dir()));
    }

    #[test]
    fn a_root_has_no_parent() {
        let root = std::env::current_dir()
            .unwrap()
            .ancestors()
            .last()
            .unwrap()
            .to_path_buf();
        let l = browse(Some(&root), Kinds::Folder).unwrap();
        assert!(l.parent.is_none());
    }

    #[test]
    fn default_folder_counts_up_when_it_exists() {
        let root = tempfile::tempdir().unwrap();
        let map = Path::new("/maps/Park Run.omap");
        let today = Date {
            year: 2026,
            month: 3,
            day: 7,
        };
        let first = default_folder(root.path(), map, today);
        assert_eq!(first, root.path().join("Park Run-2026-03-07"));
        fs::create_dir(&first).unwrap();
        let second = default_folder(root.path(), map, today);
        assert_eq!(second, root.path().join("Park Run-2026-03-07-2"));
        fs::create_dir(&second).unwrap();
        assert_eq!(
            default_folder(root.path(), map, today),
            root.path().join("Park Run-2026-03-07-3")
        );
    }

    #[test]
    fn default_root_ends_in_freemapper() {
        assert!(default_root().ends_with("freemapper"));
    }
}
