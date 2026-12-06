// SPDX-License-Identifier: AGPL-3.0-or-later

//! The file browser of the start page: folders and the files of one kind, the start places and the
//! default folder for a new project.

use freemapper_print::project::Date;
use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::text::Texts;

/// Which files a listing shows besides the folders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kinds {
    /// Map files: `.omap` and `.ocd`.
    Omap,
    /// `.ppen` and `.xml` files.
    Courses,
    /// No files, folders only.
    Folder,
}

impl Kinds {
    fn extensions(self) -> &'static [&'static str] {
        match self {
            Kinds::Omap => &["omap", "ocd"],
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

/// Why a folder cannot be read.
#[derive(Debug, PartialEq, Eq)]
pub enum Cause {
    Denied,
    Missing,
    Other,
}

/// Why a folder cannot be listed.
#[derive(Debug, PartialEq, Eq)]
pub enum BrowseError {
    NotAbsolute,
    Dotted,
    NotAFolder,
    Unreadable(Cause),
}

impl BrowseError {
    /// The one sentence for the person, in the language of `texts`.
    pub fn message(&self, texts: &Texts) -> String {
        match self {
            BrowseError::NotAbsolute => texts.plain("start-browse-not-absolute"),
            BrowseError::Dotted => texts.plain("start-browse-dotted"),
            BrowseError::NotAFolder => texts.plain("start-browse-not-folder"),
            BrowseError::Unreadable(Cause::Other) => texts.plain("start-browse-unreadable"),
            BrowseError::Unreadable(cause) => {
                let why = texts.plain(match cause {
                    Cause::Denied => "start-browse-denied",
                    _ => "start-browse-missing",
                });
                let mut args = fluent_bundle::FluentArgs::new();
                args.set("why", why);
                texts.get("start-browse-unreadable-why", Some(&args))
            }
        }
    }
}

/// Lists `dir`: its folders and the files of `kinds`, each sorted by name without regard to case,
/// without hidden entries. Without `dir` it gives only the start places.
pub fn browse(dir: Option<&Path>, kinds: Kinds, texts: &Texts) -> Result<Listing, BrowseError> {
    let Some(dir) = dir else {
        return Ok(Listing {
            dir: None,
            parent: None,
            folders: Vec::new(),
            files: Vec::new(),
            places: places(texts),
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
    BrowseError::Unreadable(match e.kind() {
        ErrorKind::PermissionDenied => Cause::Denied,
        ErrorKind::NotFound => Cause::Missing,
        _ => Cause::Other,
    })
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
pub fn places(texts: &Texts) -> Vec<Place> {
    let mut out = Vec::new();
    for (id, dir) in [
        ("start-place-documents", dirs::document_dir()),
        ("start-place-home", dirs::home_dir()),
    ] {
        if let Some(path) = dir
            .filter(|d| d.is_dir())
            .and_then(|d| d.to_str().map(str::to_owned))
        {
            out.push(Place {
                name: texts.plain(id),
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

    fn en() -> Texts {
        Texts::new(&crate::text::Lang::english())
    }

    fn de() -> Texts {
        Texts::new(&crate::text::TEXTS.parse_lang_arg("de").unwrap())
    }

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
        fs::write(p.join("Club.OCD"), "").unwrap();
        fs::write(p.join("course.ppen"), "").unwrap();
        fs::write(p.join("courses.xml"), "").unwrap();
        fs::write(p.join("notes.txt"), "").unwrap();
        fs::write(p.join(".hidden.omap"), "").unwrap();
        dir
    }

    #[test]
    fn lists_folders_and_the_wanted_files_sorted() {
        let dir = sample();
        let l = browse(Some(dir.path()), Kinds::Omap, &en()).unwrap();
        assert_eq!(l.dir.as_deref(), Some(dir.path()));
        assert_eq!(l.parent.as_deref(), dir.path().parent());
        assert_eq!(names(&l.folders), ["A-folder", "b-folder"]);
        assert_eq!(names(&l.files), ["Alpha.OMAP", "Club.OCD", "zeta.omap"]);
        assert!(l.places.is_empty());
        assert_eq!(
            l.files[0].path,
            dir.path().join("Alpha.OMAP").to_string_lossy()
        );
    }

    #[test]
    fn browse_lists_ocd_files_for_kind_omap() {
        let dir = sample();
        let l = browse(Some(dir.path()), Kinds::Omap, &en()).unwrap();
        assert!(names(&l.files).contains(&"Club.OCD"), "{:?}", l.files);
        assert!(l.files.iter().all(|f| {
            let name = f.name.to_lowercase();
            name.ends_with(".omap") || name.ends_with(".ocd")
        }));
        // Other kinds do not list them.
        let l = browse(Some(dir.path()), Kinds::Courses, &en()).unwrap();
        assert!(!names(&l.files).contains(&"Club.OCD"));
    }

    #[test]
    fn courses_kind_shows_ppen_and_xml() {
        let dir = sample();
        let l = browse(Some(dir.path()), Kinds::Courses, &en()).unwrap();
        assert_eq!(names(&l.files), ["course.ppen", "courses.xml"]);
    }

    #[test]
    fn folder_kind_lists_no_files() {
        let dir = sample();
        let l = browse(Some(dir.path()), Kinds::Folder, &en()).unwrap();
        assert_eq!(names(&l.folders), ["A-folder", "b-folder"]);
        assert!(l.files.is_empty());
    }

    #[test]
    fn hidden_entries_are_left_out() {
        let dir = sample();
        let l = browse(Some(dir.path()), Kinds::Omap, &en()).unwrap();
        assert!(
            l.folders
                .iter()
                .chain(&l.files)
                .all(|e| !e.name.starts_with('.'))
        );
    }

    #[test]
    fn refusals_and_places_speak_the_language_of_the_request() {
        assert_eq!(
            BrowseError::NotAbsolute.message(&en()),
            "The folder path must be absolute."
        );
        assert_eq!(
            BrowseError::NotAbsolute.message(&de()),
            "Der Ordnerpfad muss absolut sein."
        );
        assert_eq!(
            BrowseError::NotAFolder.message(&de()),
            "Dieser Pfad ist kein Ordner."
        );
        assert_eq!(
            BrowseError::Unreadable(Cause::Denied).message(&de()),
            "Der Ordner lässt sich nicht lesen: Zugriff verweigert."
        );
        assert_eq!(
            BrowseError::Unreadable(Cause::Other).message(&de()),
            "Der Ordner lässt sich nicht lesen."
        );
        let names = |texts: &Texts| {
            places(texts)
                .into_iter()
                .map(|p| p.name)
                .filter(|n| !n.ends_with(':'))
                .collect::<Vec<_>>()
        };
        if dirs::home_dir().is_some_and(|d| d.is_dir()) {
            assert!(names(&en()).contains(&"Home".to_owned()));
            assert!(names(&de()).contains(&"Persönlicher Ordner".to_owned()));
        }
    }

    #[test]
    fn a_relative_path_is_refused() {
        let err = browse(Some(Path::new("some/where")), Kinds::Omap, &en()).unwrap_err();
        assert_eq!(err, BrowseError::NotAbsolute);
    }

    #[test]
    fn a_path_with_dots_is_refused() {
        let dir = sample();
        let dotted = dir.path().join("b-folder").join("..");
        let err = browse(Some(&dotted), Kinds::Omap, &en()).unwrap_err();
        assert_eq!(err, BrowseError::Dotted);
    }

    #[test]
    fn a_file_is_no_folder() {
        let dir = sample();
        let err = browse(Some(&dir.path().join("notes.txt")), Kinds::Omap, &en()).unwrap_err();
        assert_eq!(err, BrowseError::NotAFolder);
        let err = browse(Some(&dir.path().join("missing")), Kinds::Omap, &en()).unwrap_err();
        assert_eq!(err, BrowseError::NotAFolder);
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_folder_gives_a_message() {
        use std::os::unix::fs::PermissionsExt;
        let dir = sample();
        let locked = dir.path().join("b-folder");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let result = browse(Some(&locked), Kinds::Omap, &en());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        if result.is_ok() {
            // Running as root: the mode does not stop the read.
            return;
        }
        let err = result.unwrap_err();
        assert!(matches!(err, BrowseError::Unreadable(_)));
        assert_eq!(
            err.message(&en()),
            "The folder cannot be read: permission denied."
        );
    }

    #[test]
    fn unreadable_sentences_are_plain() {
        use std::io::{Error, ErrorKind};
        let text = |k| unreadable(&Error::from(k)).message(&en());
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
        let l = browse(Some(p), Kinds::Omap, &en()).unwrap();
        assert!(names(&l.folders).contains(&"link-dir"));
        assert!(names(&l.files).contains(&"link.omap"));
        assert!(!names(&l.files).contains(&"link.txt"));
        assert!(!names(&l.files).contains(&"broken.omap"));
    }

    #[test]
    fn without_dir_it_gives_places_only() {
        let l = browse(None, Kinds::Omap, &en()).unwrap();
        assert!(l.dir.is_none() && l.parent.is_none());
        assert!(l.folders.is_empty() && l.files.is_empty());
        assert_eq!(l.places, places(&en()));
        assert!(places(&en()).iter().all(|p| Path::new(&p.path).is_dir()));
    }

    #[test]
    fn a_root_has_no_parent() {
        let root = std::env::current_dir()
            .unwrap()
            .ancestors()
            .last()
            .unwrap()
            .to_path_buf();
        let l = browse(Some(&root), Kinds::Folder, &en()).unwrap();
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
