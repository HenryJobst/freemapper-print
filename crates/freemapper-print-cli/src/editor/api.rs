// SPDX-License-Identifier: AGPL-3.0-or-later

//! The API of the editor: `GET api/project`, `GET api/revision`, `GET api/preview`, `POST api/hit`,
//! `GET api/check` and `GET api/export/status` read; `POST api/op/{name}`, `POST api/undo` and `POST api/redo`
//! write the project file; `POST api/export` writes PDFs and `POST api/export/cancel` stops it.
//!
//! Neither names a file: the project file is the one `edit` was started with. A write names the revision the page
//! last saw in `X-Freemapper-Revision`; a changed file answers 409, a refused change 422 (core ADR 0030). Drawing a sheet takes seconds
//! on a large map, so it runs on a blocking task and the server stays responsive.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use axum::extract::{Path as UrlPath, Request};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use fluent_bundle::FluentArgs;
use freemapper_print::project::LoadedProject;
use freemapper_print::web::{REVISION_HEADER, refused, revision, stale, texts_language};
use serde::Deserialize;

use super::edits::{self, EditError, Screen};
use super::preview::{self, Drawn, PreviewError};
use super::start_api::Current;
use super::state::{History, Refusal};
use crate::ops::{self, OpError, SheetKey};
use crate::text::{Lang, TEXTS, Texts};

/// A sheet drawn for the project file's revision and its sources' signature, the key of a course sheet and a layout.
struct Cached {
    stamp: Stamp,
    sheet: Option<SheetKey>,
    layout: Option<String>,
    drawn: Arc<Drawn>,
}

/// What a sheet depends on: the project file's revision (core `revision` of its bytes) and the signature of the
/// files it names, such as map, course file and logos (length and modification time), so a map saved again is
/// noticed too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Stamp {
    pub(super) revision: String,
    pub(super) sources: String,
}

/// Test hook: the next sheet drawn for `project` (a cache miss) tells `reached` and waits for `release`, so a
/// test can send a newer request while an older one is being drawn.
#[cfg(test)]
pub(super) type Gate = (
    PathBuf,
    std::sync::mpsc::Sender<()>,
    std::sync::mpsc::Receiver<()>,
);
#[cfg(test)]
pub(super) static GATE: Mutex<Option<Gate>> = Mutex::new(None);

/// The export in progress, shared by the handlers and the server's end: one export at a time, a flag that stops
/// it after the sheet in hand, and the progress the page shows.
#[derive(Default)]
pub(super) struct ExportJob {
    running: AtomicBool,
    /// The person pressed Stop; reset when the next export starts.
    cancel: AtomicBool,
    /// The server is ending (`Fertig`, Ctrl+C): the export stops after the sheet in hand, whatever the page says.
    pub(super) closing: AtomicBool,
    /// Pages drawn so far.
    pages: AtomicUsize,
    /// The course (else the layout) of the page drawn last.
    last: Mutex<Option<String>>,
}

/// Clears `running` when the export ends, whatever way.
struct Running<'a>(&'a ExportJob);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.running.store(false, Ordering::SeqCst);
    }
}

/// Test hook: the first page an export of `project` reports tells `reached` and waits for `release`, before the
/// cancel flag is looked at.
#[cfg(test)]
pub(super) static EXPORT_GATE: Mutex<Vec<Gate>> = Mutex::new(Vec::new());

/// Test hook: how many sheets were drawn for each project file (each test has a project of its own).
#[cfg(test)]
pub(super) static DRAWS: std::sync::LazyLock<Mutex<HashMap<PathBuf, usize>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

/// How many pages the server remembers a preview counter for.
const PAGES_KEPT: usize = 32;

/// The language of a request: the person's setting, else the browser's, else English.
pub(super) fn request_lang(fixed: Option<&str>, headers: &HeaderMap) -> Lang {
    let accept = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok());
    let code = texts_language(fixed, accept);
    TEXTS
        .parse_lang_arg(code)
        .unwrap_or_else(|_| Lang::english())
}

/// What the handlers share.
pub(super) struct Api {
    /// The export in progress.
    pub(super) export: Arc<ExportJob>,
    /// The project file.
    pub(super) project: PathBuf,
    /// The language the person set, if any (see `editor::fixed_language`).
    pub(super) fixed: Option<String>,
    /// The highest `rev` each page has named in a preview request; a request with a lower one from the same page
    /// is superseded. `rev` counts the requests of one page and the page names itself with a random id, so a
    /// second tab or a reload never outranks (or is outranked by) another page. The map holds the most recently
    /// used [`PAGES_KEPT`] pages; an older page starts counting again.
    latest: Mutex<HashMap<String, (u64, u64)>>,
    /// Counts the entries of `latest`, to find the least recently used.
    tick: AtomicU64,
    /// One sheet is drawn at a time, so superseded requests wait here and drop out before they start.
    render: Mutex<()>,

    /// The last sheet drawn, for the click that follows its preview: the project file's revision, the course
    /// and the layout it was drawn for.
    last: Mutex<Option<Cached>>,
    /// Undo and redo; held for the whole of a write, so two writes never interleave.
    history: Mutex<History>,
}

impl Api {
    pub(super) fn new(project: PathBuf, fixed: Option<String>, export: Arc<ExportJob>) -> Self {
        Api {
            export,
            project,
            fixed,
            latest: Mutex::new(HashMap::new()),
            tick: AtomicU64::new(0),
            render: Mutex::new(()),
            last: Mutex::new(None),
            history: Mutex::new(History::default()),
        }
    }

    /// The language of this request: the person's setting, else the browser's, else English.
    pub(super) fn lang(&self, headers: &HeaderMap) -> Lang {
        request_lang(self.fixed.as_deref(), headers)
    }

    /// The revision of the project file as it is on disk now.
    fn file_revision(&self) -> Result<String, OpError> {
        std::fs::read(&self.project)
            .map(|bytes| revision(&bytes))
            .map_err(|source| OpError::LoadProject {
                path: self.project.clone(),
                source: anyhow::Error::new(source),
            })
    }

    /// The signature of the files the project names ([`named_files`]): length and modification time of each.
    /// Best effort: a project that does not load has the signature `unreadable`, and the next read says why.
    fn sources(&self) -> String {
        let Ok(loaded) = ops::load_project(&self.project) else {
            return "unreadable".to_owned();
        };
        named_files(&loaded)
            .iter()
            .map(|file| match std::fs::metadata(file) {
                Ok(meta) => {
                    let nanos = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_nanos());
                    format!("{}:{nanos}", meta.len())
                }
                Err(_) => "missing".to_owned(),
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    fn history_flags(&self) -> (bool, bool) {
        let history = self.history.lock().unwrap_or_else(|e| e.into_inner());
        (history.can_undo(), history.can_redo())
    }

    /// The project file's text as it is on disk now.
    fn read_text(&self) -> Result<String, OpError> {
        std::fs::read_to_string(&self.project).map_err(|source| OpError::LoadProject {
            path: self.project.clone(),
            source: anyhow::Error::new(source),
        })
    }

    /// Runs one edit under the revision guard. The history stays locked throughout.
    fn edit(&self, run: edits::Run, args: serde_json::Value, claimed: &str, lang: &Lang) -> Done {
        let mut history = self.history.lock().unwrap_or_else(|e| e.into_inner());
        let before = match self.read_text() {
            Ok(text) => text,
            Err(error) => return Done::Refused(sentence(lang, error, &self.project)),
        };
        let current = revision(before.as_bytes());
        if current != claimed {
            return Done::Stale(current);
        }
        let screen = Screen {
            sheets: &|sheet, layout| self.drawn_now(sheet, layout),
            sources: self.sources(),
        };
        let result = match run(&self.project, args, lang, &screen) {
            Ok(result) => result,
            Err(EditError::SheetChanged) => return Done::SheetChanged(screen.sources),
            Err(EditError::Form) => return Done::Form,
            Err(EditError::Op(error)) => {
                return Done::Refused(sentence(lang, error, &self.project));
            }
            Err(EditError::Say(id, value)) => {
                let texts = Texts::new(lang);
                return Done::Refused(
                    texts.get(id, Some(&args!("id" => value.clone(), "path" => value))),
                );
            }
        };
        let after = match self.read_text() {
            Ok(text) => text,
            Err(error) => return Done::Refused(sentence(lang, error, &self.project)),
        };
        if after != before {
            history.record(before, &after);
        }
        Done::Changed {
            revision: revision(after.as_bytes()),
            result,
            can_undo: history.can_undo(),
            can_redo: history.can_redo(),
        }
    }

    /// Undo or redo: the file as an earlier edit left it, if nobody else changed it since.
    fn step(&self, undo: bool, claimed: &str, lang: &Lang) -> Done {
        let texts = Texts::new(lang);
        let mut history = self.history.lock().unwrap_or_else(|e| e.into_inner());
        let current = match self.read_text() {
            Ok(text) => text,
            Err(error) => return Done::Refused(sentence(lang, error, &self.project)),
        };
        let target = if undo {
            history.undo_text(&current)
        } else {
            history.redo_text(&current)
        };
        let target = match target {
            Ok(text) => text.to_owned(),
            Err(Refusal::ChangedOutside) => {
                // No snapshot is safe over somebody else's change.
                history.forget();
                return Done::Refused(texts.get("edit-changed-outside", None));
            }
            Err(Refusal::Nothing) => {
                let id = if undo {
                    "edit-nothing-undo"
                } else {
                    "edit-nothing-redo"
                };
                return Done::Refused(texts.get(id, None));
            }
        };
        let now = revision(current.as_bytes());
        if now != claimed {
            return Done::Stale(now);
        }
        // The last look before the write: whoever wrote in the meantime is not overwritten.
        match self.read_text() {
            Ok(again) if again == current => {}
            Ok(_) => {
                history.forget();
                return Done::Refused(texts.get("edit-changed-outside", None));
            }
            Err(error) => return Done::Refused(sentence(lang, error, &self.project)),
        }
        if let Err(source) = freemapper_print::project::replace_text(&self.project, &target) {
            let error = OpError::WriteFile {
                path: self.project.clone(),
                source: anyhow::Error::new(source),
            };
            return Done::Refused(sentence(lang, error, &self.project));
        }
        if undo {
            history.commit_undo(current, &target);
        } else {
            history.commit_redo(current, &target);
        }
        Done::Changed {
            revision: revision(target.as_bytes()),
            result: serde_json::Value::Null,
            can_undo: history.can_undo(),
            can_redo: history.can_redo(),
        }
    }

    /// The revision of the project file and the signature of its sources, as they are on disk now.
    fn stamp(&self) -> Result<Stamp, OpError> {
        Ok(Stamp {
            revision: self.file_revision()?,
            sources: self.sources(),
        })
    }

    /// Records that `page` has asked for `rev`; whether an older request of the page was seen already.
    fn note_request(&self, page: &str, rev: u64) -> bool {
        let mut latest = self.latest.lock().unwrap_or_else(|e| e.into_inner());
        let tick = self.tick.fetch_add(1, Ordering::SeqCst);
        let entry = latest.entry(page.to_owned()).or_insert((0, tick));
        let newer = entry.0 > rev;
        *entry = (entry.0.max(rev), tick);
        if latest.len() > PAGES_KEPT
            && let Some(oldest) = latest
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(id, _)| id.clone())
        {
            latest.remove(&oldest);
        }
        newer
    }

    /// A newer request of the same page has been seen.
    fn superseded(&self, ask: Option<(&str, u64)>) -> bool {
        ask.is_some_and(|(page, rev)| {
            self.latest
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(page)
                .is_some_and(|(newest, _)| *newest > rev)
        })
    }

    /// The cached sheet, if it is for this stamp and choice.
    fn cached(
        &self,
        stamp: &Stamp,
        sheet: &Option<SheetKey>,
        layout: &Option<String>,
    ) -> Option<Arc<Drawn>> {
        let last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        last.as_ref()
            .filter(|hit| hit.stamp == *stamp && hit.sheet == *sheet && hit.layout == *layout)
            .map(|hit| Arc::clone(&hit.drawn))
    }

    /// The sheet for `sheet` and `layout`, drawn again only when the project file, its sources or the choice
    /// changed. One sheet is drawn at a time. `ask` names the page and its request number: a request that a
    /// newer one of the same page has outdated, when it comes to the front of the queue or when its sheet is
    /// done, gives `None`; a sheet drawn for an outdated request is answered but not kept, so the cache never falls
    /// back to an older choice.
    fn drawn(
        &self,
        sheet: Option<&SheetKey>,
        layout: Option<&str>,
        ask: Option<(&str, u64)>,
    ) -> Result<Option<(Arc<Drawn>, Stamp)>, OpError> {
        let stamp = self.stamp()?;
        let (sheet, layout) = (sheet.cloned(), layout.map(str::to_owned));
        if let Some(hit) = self.cached(&stamp, &sheet, &layout) {
            return Ok(Some((hit, stamp)));
        }
        #[cfg(test)]
        {
            let gate = {
                let mut slot = GATE.lock().unwrap_or_else(|e| e.into_inner());
                match slot.as_ref() {
                    Some((project, ..)) if *project == self.project => slot.take(),
                    _ => None,
                }
            };
            if let Some((_, reached, release)) = gate {
                let _ = reached.send(());
                let _ = release.recv_timeout(std::time::Duration::from_secs(30));
            }
        }
        let _turn = self.render.lock().unwrap_or_else(|e| e.into_inner());
        // Waiting took time: a newer request may have outdated this one, or drawn this very sheet.
        if self.superseded(ask) {
            return Ok(None);
        }
        if let Some(hit) = self.cached(&stamp, &sheet, &layout) {
            return Ok(Some((hit, stamp)));
        }
        #[cfg(test)]
        {
            *DRAWS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .entry(self.project.clone())
                .or_default() += 1;
        }
        let drawn = Arc::new(preview::draw(
            &self.project,
            sheet.as_ref(),
            layout.as_deref(),
        )?);
        if !self.superseded(ask) {
            *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(Cached {
                stamp: stamp.clone(),
                sheet,
                layout,
                drawn: Arc::clone(&drawn),
            });
        }
        Ok(Some((drawn, stamp)))
    }

    /// The sheet for a request without a number (a click, an edit): never outdated.
    fn drawn_now(
        &self,
        sheet: Option<&SheetKey>,
        layout: Option<&str>,
    ) -> Result<Arc<Drawn>, OpError> {
        Ok(self
            .drawn(sheet, layout, None)?
            .expect("a request without a number is never superseded")
            .0)
    }
}

/// The sentence for the person for a failed read, in the request's language. The page never gets an absolute
/// path: the folder of the project goes, and any other path shrinks to its file name.
fn refusal(lang: &Lang, error: OpError, project: &std::path::Path) -> Response {
    refused(&sentence(lang, error, project))
}

/// [`refusal`]'s sentence.
fn sentence(lang: &Lang, error: OpError, project: &std::path::Path) -> String {
    let texts = Texts::new(lang);
    let message = format!("{:#}", crate::errors::op_error(&texts, error));
    scrub(&message, project)
}

/// `message` without absolute paths (see [`refusal`]).
fn scrub(message: &str, project: &std::path::Path) -> String {
    let mut text = message.to_owned();
    if let Some(dir) = project.parent().and_then(|d| d.to_str())
        && !dir.is_empty()
    {
        for separator in ["/", "\\"] {
            text = text.replace(&format!("{dir}{separator}"), "");
        }
    }
    scrub_tokens(&text, false)
}

/// `text` with every word that is an absolute path cut to its file name: `/x/y`, `C:\x\y`, `C:/x/y` and `\\server\x`.
/// With `spare_quoted_unix` a quoted `/x/y` stays: in a note that is the person's own text (a course named
/// `/etc/passwd`), while real paths in notes come unquoted or are known paths cut before.
fn scrub_tokens(text: &str, spare_quoted_unix: bool) -> String {
    text.split_inclusive(char::is_whitespace)
        .map(|word| {
            let body = word.trim_start_matches(['"', '\'', '`', '(', '\u{201e}', '\u{201c}']);
            let lead = &word[..word.len() - body.len()];
            let unix = body.starts_with('/');
            let absolute = unix
                || body.starts_with("\\\\")
                || (body.len() > 2
                    && body.as_bytes()[0].is_ascii_alphabetic()
                    && body.as_bytes()[1] == b':'
                    && matches!(body.as_bytes()[2], b'/' | b'\\'));
            if !absolute || (spare_quoted_unix && unix && !lead.is_empty()) {
                return word.to_owned();
            }
            // Keep what follows the last separator, and the closing punctuation with it.
            let name = body.rsplit(['/', '\\']).next().unwrap_or(body);
            format!("{lead}{name}")
        })
        .collect()
}

pub(super) fn json(value: &serde_json::Value) -> Response {
    (
        [(header::CONTENT_TYPE, "application/json")],
        value.to_string(),
    )
        .into_response()
}

/// `GET api/revision`: `{ revision, sources, can_undo, can_redo }`: the revision of the
/// project file and the signature of the files it names, as they are now. The page reads the project again when either changes.
pub(super) async fn get_revision(Current(api): Current, headers: HeaderMap) -> Response {
    let lang = api.lang(&headers);
    let project = api.project.clone();
    match tokio::task::spawn_blocking(move || api.stamp().map(|stamp| (stamp, api.history_flags())))
        .await
    {
        Ok(Ok((stamp, (can_undo, can_redo)))) => json(&serde_json::json!({
            "revision": stamp.revision,
            "sources": stamp.sources,
            "can_undo": can_undo,
            "can_redo": can_redo,
        })),
        Ok(Err(error)) => refusal(&lang, error, &project),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET api/project`: `{ lang, revision, ...ProjectInfo }`, without the file's path; each course has the `key` of its
/// sheet.
pub(super) async fn get_project(Current(api): Current, headers: HeaderMap) -> Response {
    let lang = api.lang(&headers);
    let project = api.project.clone();
    let answer = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, OpError> {
        let stamp = api.stamp()?;
        let info = ops::project::info(&ops::project::InfoArgs {
            project: api.project.clone(),
        })?;
        let mut value = serde_json::to_value(&info).expect("a project description serialises");
        // The page asks for a sheet by its key; two sheets may have one name.
        for (at, course) in info.courses.iter().enumerate() {
            value["courses"][at]["key"] =
                serde_json::to_value(&course.key).expect("a sheet key serialises");
        }
        let object = value
            .as_object_mut()
            .expect("a project description is an object");
        // The page shows what the person gave; the absolute path stays on the server.
        object.remove("path");
        // The map and course file by name only: the page shows names, and a project may name them anywhere.
        for key in ["map", "courses_file"] {
            if let Some(name) = object
                .get(key)
                .and_then(|v| v.as_str())
                .and_then(|p| std::path::Path::new(p).file_name())
                .map(|n| n.to_string_lossy().into_owned())
            {
                object.insert(key.into(), name.into());
            }
        }
        object.insert("revision".into(), stamp.revision.into());
        object.insert("sources".into(), stamp.sources.into());
        let (can_undo, can_redo) = api.history_flags();
        object.insert("can_undo".into(), can_undo.into());
        object.insert("can_redo".into(), can_redo.into());
        Ok(value)
    })
    .await;
    match answer {
        Ok(Ok(mut value)) => {
            value["lang"] = lang.code().into();
            json(&value)
        }
        Ok(Err(error)) => refusal(&lang, error, &project),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Every `file` that is an absolute path becomes its file name; a path inside the project (`logos/a.svg`) stays,
/// since the form edits it as the project file has it. A path counts as absolute in either spelling, so a project
/// written on one system does not leak its folders on another.
fn absolute_files_to_names(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, v) in map.iter_mut() {
                match v {
                    serde_json::Value::String(path) if key == "file" && looks_absolute(path) => {
                        if let Some(name) = path.rsplit(['/', '\\']).find(|part| !part.is_empty()) {
                            *path = name.to_owned();
                        }
                    }
                    _ => absolute_files_to_names(v),
                }
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(absolute_files_to_names),
        _ => {}
    }
}

/// A path that starts at a root (`/`, `\`) or a drive (`C:`), whichever system wrote it.
fn looks_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with(['/', '\\'])
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        || std::path::Path::new(path).is_absolute()
}

/// `GET api/spec`: `{ revision, layouts, shared }`, the layouts and shared elements as the project file has them,
/// for the page's forms. Like the rest it names no file.
pub(super) async fn get_spec(Current(api): Current, headers: HeaderMap) -> Response {
    let lang = api.lang(&headers);
    let project = api.project.clone();
    let answer = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, OpError> {
        let text = api.read_text()?;
        let loaded = ops::load_project(&api.project)?;
        let mut value = serde_json::json!({
            "revision": revision(text.as_bytes()),
            "layouts": loaded.project.layouts,
            "shared": loaded.project.shared,
        });
        absolute_files_to_names(&mut value);
        Ok(value)
    })
    .await;
    match answer {
        Ok(Ok(value)) => json(&value),
        Ok(Err(error)) => refusal(&lang, error, &project),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The query string as `name -> value`, percent-decoded; `+` is a space.
pub(super) fn query(request_query: Option<&str>) -> HashMap<String, String> {
    request_query
        .unwrap_or_default()
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter_map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            Some((decode(name)?, decode(value)?))
        })
        .collect()
}

fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hex = text.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// 409 `{ "error": "superseded" }`: a newer preview request has come in; the page drops this answer.
fn superseded() -> Response {
    (
        StatusCode::CONFLICT,
        [(header::CONTENT_TYPE, "application/json")],
        r#"{"error":"superseded"}"#,
    )
        .into_response()
}

fn bad_request(what: &str) -> Response {
    (StatusCode::BAD_REQUEST, what.to_owned()).into_response()
}

/// The key of a course sheet in a query, `course=&code=&part=&twin=`; `None` without any of them. An empty value is
/// left out. A key that cannot be one is the name of the parameters, for a 400.
fn sheet_choice(params: &HashMap<String, String>) -> Result<Option<SheetKey>, &'static str> {
    let number = |name| match choice(params, name).map(|text| text.parse::<u32>()) {
        Some(Err(_)) => Err("sheet"),
        Some(Ok(number)) => Ok(Some(number)),
        None => Ok(None),
    };
    let (code, part, twin) = (choice(params, "code"), number("part")?, number("twin")?);
    match choice(params, "course") {
        Some(course) => Ok(Some(SheetKey {
            course,
            code,
            part,
            twin: twin.unwrap_or(0),
        })),
        None if code.is_none() && part.is_none() && twin.is_none() => Ok(None),
        None => Err("sheet"),
    }
}

/// An empty value is no choice.
fn choice(params: &HashMap<String, String>, name: &str) -> Option<String> {
    params.get(name).filter(|v| !v.is_empty()).cloned()
}

/// On a course sheet, its control description for the page's form: the id of the box, the placement row that applies
/// (`null` without one), whether a part takes it from its course (`row_of_course`), the box on the page, its cell
/// size, whether no free spot was found (`fallback`), the course's own layout and whether the sheet is drawn on it
/// (only there can the box be moved), the project's `min_cell_mm` and the notes about the box. `null` on a layout
/// sheet.
fn description_body(drawn: &Drawn, texts: &Texts) -> serde_json::Value {
    let (Some(course), Some(id)) = (&drawn.sheet.course, &drawn.description_id) else {
        return serde_json::Value::Null;
    };
    let result = drawn.report.description.as_ref();
    let row = drawn.description_row.as_ref();
    let inherited = drawn.sheet.part.is_some() && row.is_some_and(|row| row.part.is_none());
    let notes: Vec<_> = drawn
        .sheet
        .notes
        .iter()
        .filter(|notice| {
            matches!(&notice.value, crate::ops::note::NoteValue::Sheet(note)
                if crate::ops::descriptions::is_description_note(note, id))
        })
        .map(|notice| notice.describe(texts))
        .collect();
    serde_json::json!({
        "id": id,
        "sheet": drawn.key,
        "course": course,
        "row": drawn.description_row,
        "row_of_course": inherited,
        "rect_mm": drawn.description_box().map(|r| [r.min.0, r.min.1, r.max.0, r.max.1]),
        "cell_mm": result.map(|d| d.cell_mm),
        "fallback": result.is_some_and(|d| d.fallback),
        "layout": drawn.course_layout,
        "own_layout": drawn.course_layout.as_deref() == Some(drawn.sheet.layout.as_str()),
        "back_page": drawn.report.back_page,
        "min_cell_mm": drawn.min_cell_mm,
        "notes": notes,
    })
}

/// What `preview` answers. `stamp` is what the sheet was drawn from: its `sources` go back with an edit that depends on
/// where things lie on this sheet.
fn preview_body(
    drawn: &Drawn,
    stamp: &Stamp,
    lang: &Lang,
) -> Result<serde_json::Value, PreviewError> {
    let svg = drawn.svg().map_err(PreviewError::Svg)?;
    let texts = Texts::new(lang);
    let notes: Vec<_> = drawn
        .sheet
        .notes
        .iter()
        .map(|notice| notice.describe(&texts))
        .collect();
    // The control numbers in conflict, for the panel that offers the proposal: the sentence is the note's own.
    let conflicts: Vec<_> = drawn
        .sheet
        .notes
        .iter()
        .filter_map(|notice| match &notice.value {
            crate::ops::note::NoteValue::Sheet(
                freemapper_print::sheet::SheetNote::NumberConflict(c),
            ) => Some(serde_json::json!({
                "control": c.control,
                "course": c.course,
                "message": notice.describe(&texts).message,
                "searched": c.searched,
                "free": c.free,
            })),
            _ => None,
        })
        .collect();
    let numbers: Vec<_> = drawn
        .report
        .numbers
        .iter()
        .map(|(control, (x, y))| serde_json::json!({ "control": control, "centre_mm": [x, y] }))
        .collect();
    Ok(serde_json::json!({
        "description": description_body(drawn, &texts),
        "conflicts": conflicts,
        "numbers": numbers,
        "svg": svg,
        "page_mm": [drawn.page.page_mm.0, drawn.page.page_mm.1],
        "course": drawn.sheet.course,
        "sheet": drawn.key,
        "layout": drawn.sheet.layout,
        "revision": stamp.revision,
        "sources": stamp.sources,
        "print_scale": drawn.sheet.print.print_scale,
        "map_scale": drawn.sheet.map_scale,
        "notes": notes,
        "elements": drawn.elements(),
    }))
}

/// `GET api/preview?course=&code=&part=&twin=&layout=&page=&rev=`: `{ sheet, svg, page_mm, notes, elements, ... }`. The
/// first four are the key of a course sheet ([`SheetKey`]), as `api/project` lists it.
///
/// `page` is a random id the page makes when it opens, `rev` a number it counts up with each request. A request
/// whose `rev` is lower than one its page has sent already, when it arrives, when its turn to draw comes or when
/// its sheet is done, answers 409 `superseded`: the page shows its newest answer only. Pages do not outdate each
/// other.
pub(super) async fn get_preview(
    Current(api): Current,
    headers: HeaderMap,
    request: Request,
) -> Response {
    let params = query(request.uri().query());
    let lang = api.lang(&headers);
    let rev = match params.get("rev").filter(|v| !v.is_empty()) {
        None => None,
        Some(text) => match text.parse::<u64>() {
            Ok(rev) => Some(rev),
            Err(_) => return bad_request("rev"),
        },
    };
    let page = params.get("page").cloned().unwrap_or_default();
    if page.len() > 64
        || !page
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return bad_request("page");
    }
    if let Some(rev) = rev
        && api.note_request(&page, rev)
    {
        return superseded();
    }
    let layout = choice(&params, "layout");
    let sheet = match sheet_choice(&params) {
        Ok(sheet) => sheet,
        Err(what) => return bad_request(what),
    };
    let project = api.project.clone();
    let worker = Arc::clone(&api);
    let body_lang = lang.clone();
    let ask_page = page.clone();
    let answer = tokio::task::spawn_blocking(move || {
        let ask = rev.map(|rev| (ask_page.as_str(), rev));
        let Some((drawn, stamp)) = worker.drawn(sheet.as_ref(), layout.as_deref(), ask)? else {
            return Ok(None);
        };
        preview_body(&drawn, &stamp, &body_lang)
            .map(Some)
            .map_err(|e| match e {
                PreviewError::Op(error) => error,
                PreviewError::Svg(error) => OpError::Serve {
                    source: anyhow::Error::new(error),
                },
            })
    })
    .await;
    if api.superseded(rev.map(|rev| (page.as_str(), rev))) {
        return superseded();
    }
    match answer {
        Ok(Ok(Some(body))) => json(&body),
        Ok(Ok(None)) => superseded(),
        Ok(Err(error)) => refusal(&lang, error, &project),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The body of `POST api/hit`, without the key of the sheet.
#[derive(Deserialize)]
struct HitRequest {
    #[serde(default)]
    layout: Option<String>,
    x_mm: f64,
    y_mm: f64,
}

/// `POST api/hit { course, code, part, twin, layout, x_mm, y_mm }`, the first four the key of a course sheet:
/// `{ kind, id }` of what lies at the point of the page (mm, y down), or `{ kind: null, id: null }` where nothing
/// does.
pub(super) async fn post_hit(
    Current(api): Current,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let lang = api.lang(&headers);
    let Ok(mut body) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return bad_request("json");
    };
    let Ok(sheet) = edits::take_sheet(&mut body) else {
        return bad_request("sheet");
    };
    let Ok(request) = serde_json::from_value::<HitRequest>(body) else {
        return bad_request("json");
    };
    let layout = request.layout.filter(|v| !v.is_empty());
    let project = api.project.clone();
    let answer = tokio::task::spawn_blocking(move || {
        let drawn = api.drawn_now(sheet.as_ref(), layout.as_deref())?;
        Ok::<_, OpError>(drawn.pick(request.x_mm, request.y_mm))
    })
    .await;
    match answer {
        Ok(Ok(Some(pick))) => json(&serde_json::json!({ "kind": pick.kind, "id": pick.id })),
        Ok(Ok(None)) => json(&serde_json::json!({ "kind": null, "id": null })),
        Ok(Err(error)) => refusal(&lang, error, &project),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// What a write came to.
enum Done {
    Changed {
        revision: String,
        result: serde_json::Value,
        can_undo: bool,
        can_redo: bool,
    },
    /// The file is not the one the page named; its revision now.
    Stale(String),
    /// A file the project names (map, course file, logo) changed after the sheet was drawn; the signature now.
    SheetChanged(String),
    /// The change was refused with this sentence; the file is as it was.
    Refused(String),
    /// The arguments do not have the op's form.
    Form,
}

/// The revision the page names; `None` when the header is missing (400).
fn claimed(headers: &HeaderMap) -> Option<String> {
    headers
        .get(REVISION_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn answer(done: Done, lang: &Lang) -> Response {
    match done {
        Done::Changed {
            revision,
            result,
            can_undo,
            can_redo,
        } => json(&serde_json::json!({
            "revision": revision,
            "can_undo": can_undo,
            "can_redo": can_redo,
            "result": result,
        })),
        Done::Stale(current) => stale(&current, &Texts::new(lang).get("edit-stale", None)),
        Done::SheetChanged(sources) => (
            StatusCode::CONFLICT,
            json(&serde_json::json!({
                "sources": sources,
                "error": Texts::new(lang).get("edit-sheet-changed", None),
            })),
        )
            .into_response(),
        Done::Refused(sentence) => refused(&sentence),
        Done::Form => bad_request("form"),
    }
}

/// `POST api/op/{name}` with `X-Freemapper-Revision` and the op's arguments as JSON: 200 `{ revision, can_undo,
/// can_redo, result }`, 400 for a missing revision or a form that does not fit, 404 for a name that is no op, 409
/// when the file is no longer the one the page saw, or with `{ sources, error }` when a file the project
/// names changed after the sheet was drawn, 422 for a change that is refused (the file stays as it was).
pub(super) async fn post_op(
    Current(api): Current,
    UrlPath(name): UrlPath<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let Some(run) = edits::find(&name) else {
        return (StatusCode::NOT_FOUND, "op").into_response();
    };
    let Some(claimed) = claimed(&headers) else {
        return bad_request("revision");
    };
    let Ok(args) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return bad_request("json");
    };
    let lang = api.lang(&headers);
    let for_answer = lang.clone();
    match tokio::task::spawn_blocking(move || api.edit(run, args, &claimed, &lang)).await {
        Ok(done) => answer(done, &for_answer),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn step(api: Arc<Api>, headers: HeaderMap, undo: bool) -> Response {
    let Some(claimed) = claimed(&headers) else {
        return bad_request("revision");
    };
    let lang = api.lang(&headers);
    let for_answer = lang.clone();
    match tokio::task::spawn_blocking(move || api.step(undo, &claimed, &lang)).await {
        Ok(done) => answer(done, &for_answer),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `POST api/undo` with `X-Freemapper-Revision`: puts the file back as it was before the last edit; the answer is
/// that of `post_op` with a `null` result. 422 when there is nothing to undo or the file changed outside.
pub(super) async fn post_undo(
    Current(api): Current,
    headers: HeaderMap,
    _body: axum::body::Bytes,
) -> Response {
    step(api, headers, true).await
}

/// `POST api/redo`: the edit undo took back.
pub(super) async fn post_redo(
    Current(api): Current,
    headers: HeaderMap,
    _body: axum::body::Bytes,
) -> Response {
    step(api, headers, false).await
}

/// The body of `POST api/export`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportRequest {
    out_dir: String,
    /// The course sheets to export, by their keys; empty for all.
    #[serde(default)]
    sheets: Vec<SheetKey>,
    #[serde(default)]
    layouts: Vec<String>,
    #[serde(default)]
    single_file: bool,
}

/// `value` with `clean` applied to every string, except under the key `keep`.
fn scrub_value(value: &mut serde_json::Value, keep: &str, clean: &dyn Fn(&str) -> String) {
    match value {
        serde_json::Value::String(text) => *text = clean(text),
        serde_json::Value::Array(items) => {
            items.iter_mut().for_each(|v| scrub_value(v, keep, clean));
        }
        serde_json::Value::Object(map) => {
            for (key, v) in map.iter_mut() {
                if key != keep {
                    scrub_value(v, keep, clean);
                }
            }
        }
        _ => {}
    }
}

/// A note or an export message for the page: the paths of the project and its files cut by name, then any other
/// absolute path (an operating system error may name one) cut to its file name, but a quoted `/x` stays whole.
fn scrub_notes(text: &str, project: &std::path::Path) -> String {
    scrub_tokens(&scrub_known(text, project), true)
}

/// Every file the project names: the map, the course file, the team table and the files of the elements (logos).
fn named_files(loaded: &LoadedProject) -> Vec<std::path::PathBuf> {
    let project = &loaded.project;
    let sources = [&project.sources.courses, &project.sources.assignments];
    let elements = project
        .layouts
        .iter()
        .flat_map(|l| l.elements.iter())
        .chain(project.shared.iter());
    let named = sources
        .into_iter()
        .flatten()
        .chain(elements.filter_map(|e| e.file.as_ref()));
    std::iter::once(loaded.map_path())
        .chain(named.map(|p| loaded.resolve(p)))
        .collect()
}

/// `text` without the paths of the project folder and of the files the project names, and nothing else.
fn scrub_known(text: &str, project: &std::path::Path) -> String {
    let mut files: Vec<std::path::PathBuf> = vec![project.to_path_buf()];
    if let Ok(loaded) = ops::load_project(project) {
        files.extend(named_files(&loaded));
    }
    // The longest first, so a folder never cuts the middle of a file's path.
    let mut paths: Vec<(String, String)> = files
        .iter()
        .map(|p| {
            let name = p
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            (p.display().to_string(), name)
        })
        .collect();
    paths.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
    let mut out = text.to_owned();
    for (path, name) in &paths {
        out = out.replace(path.as_str(), name);
    }
    let mut dirs: Vec<String> = files
        .iter()
        .filter_map(|p| p.parent().map(|d| d.display().to_string()))
        .filter(|d| !d.is_empty())
        .collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.len()));
    dirs.dedup();
    for dir in dirs {
        for separator in ["/", "\\"] {
            out = out.replace(&format!("{dir}{separator}"), "");
        }
    }
    out
}

/// The export's answer: what `export_project` returns, with each file by its name (the folder is the one the person
/// typed).
fn export_answer(
    texts: &Texts,
    result: &ops::export::ExportResult,
    project: &std::path::Path,
) -> serde_json::Value {
    let out = crate::report::export_out(
        texts,
        result,
        crate::mcp::MAX_ENTRIES,
        crate::mcp::MAX_NOTES,
    );
    let mut value = serde_json::to_value(out).expect("an export result serialises");
    if let Some(files) = value["files"].as_array_mut() {
        for file in files {
            let name = file["path"]
                .as_str()
                .and_then(|p| std::path::Path::new(p).file_name())
                .map(|n| n.to_string_lossy().into_owned());
            if let Some(name) = name {
                file["path"] = name.into();
            }
        }
    }
    scrub_value(&mut value, "out_dir", &|text| scrub_notes(text, project));
    value["stopped"] = false.into();
    value
}

/// `POST api/export { out_dir, sheets?, layouts?, single_file? }`: writes the PDFs as `export_project` does and
/// answers `{ out_dir, files, notes, reminder, stopped, ... }`. `out_dir` is the one path the person types; it must
/// be absolute, exist and not lead out of the project through a link. 422 for a refusal (nothing written for it).
/// Stopped by `POST api/export/cancel`, it answers 200 with `stopped: true` and a sentence that counts the PDFs
/// written. One export runs at a time.
pub(super) async fn post_export(
    Current(api): Current,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let lang = api.lang(&headers);
    let texts = Texts::new(&lang);
    let Ok(request) = serde_json::from_slice::<ExportRequest>(&body) else {
        return bad_request("form");
    };
    if !request.layouts.is_empty() && (!request.sheets.is_empty() || request.single_file) {
        return refused(&texts.plain("mcp-error-export-layouts"));
    }
    // The one path the person types: it must be a full path (the server does not know where the browser is).
    if request.out_dir.trim().is_empty() {
        return refused(&texts.plain("editor-export-no-dir"));
    }
    if request.out_dir.contains('\0') {
        return bad_request("form");
    }
    let out_dir = std::path::PathBuf::from(&request.out_dir);
    if !out_dir.is_absolute() {
        return refused(&texts.get(
            "editor-export-relative",
            Some(&args!("path" => crate::words::printable(&request.out_dir))),
        ));
    }
    let project = api.project.clone();
    if !out_dir.is_dir() {
        let error = OpError::OutDirMissing { path: out_dir };
        return refusal(&lang, error, &project);
    }
    let job = Arc::clone(&api.export);
    if job.running.swap(true, Ordering::SeqCst) {
        return refused(&texts.plain("editor-export-running"));
    }
    job.cancel.store(false, Ordering::SeqCst);
    job.pages.store(0, Ordering::SeqCst);
    *job.last.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let for_answer = lang.clone();
    let typed = request.out_dir.clone();
    let worker_project = project.clone();
    let answer = tokio::task::spawn_blocking(move || {
        let _running = Running(&job);
        #[cfg(test)]
        let mut gated = false;
        let result = ops::export::export(
            &ops::export::ExportArgs {
                project: worker_project.clone(),
                layouts: request.layouts,
                courses: Vec::new(),
                sheets: request.sheets,
                single_file: request.single_file,
                out_dir: Some(out_dir),
                views: Vec::new(),
                variants: Vec::new(),
            },
            &mut |progress| {
                if let ops::export::ExportProgress::Page { page, .. } = &progress {
                    job.pages.fetch_add(1, Ordering::SeqCst);
                    let label = page
                        .sheet
                        .course
                        .clone()
                        .unwrap_or_else(|| page.sheet.layout.clone());
                    *job.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(label);
                    #[cfg(test)]
                    if !gated {
                        gated = true;
                        let gate = {
                            let mut slot = EXPORT_GATE.lock().unwrap_or_else(|e| e.into_inner());
                            let at = slot.iter().position(|(p, ..)| *p == worker_project);
                            at.map(|at| slot.remove(at))
                        };
                        if let Some((_, reached, release)) = gate {
                            let _ = reached.send(());
                            let _ = release.recv_timeout(std::time::Duration::from_secs(30));
                        }
                    }
                }
                if job.cancel.load(Ordering::SeqCst) || job.closing.load(Ordering::SeqCst) {
                    std::ops::ControlFlow::Break(())
                } else {
                    std::ops::ControlFlow::Continue(())
                }
            },
        );
        (result, worker_project)
    })
    .await;
    match answer {
        Ok((Ok(result), project)) => {
            let mut value = export_answer(&Texts::new(&for_answer), &result, &project);
            // The folder as the person typed it.
            value["out_dir"] = typed.into();
            json(&value)
        }
        Ok((Err(OpError::ExportStopped { written }), project)) => json(&serde_json::json!({
            "stopped": true,
            "count": written.len(),
            "message": sentence(&for_answer, OpError::ExportStopped { written }, &project),
        })),
        Ok((Err(error), project)) => refusal(&for_answer, error, &project),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET api/export/status`: `{ running, pages, last }`, the progress the page shows in its status bar.
pub(super) async fn get_export_status(Current(api): Current) -> Response {
    let job = &api.export;
    let last = job.last.lock().unwrap_or_else(|e| e.into_inner()).clone();
    json(&serde_json::json!({
        "running": job.running.load(Ordering::SeqCst),
        "pages": job.pages.load(Ordering::SeqCst),
        "last": last,
    }))
}

/// `POST api/export/cancel`: the running export stops after the sheet in hand; `{ running }` says whether there was one.
pub(super) async fn post_export_cancel(
    Current(api): Current,
    _body: axum::body::Bytes,
) -> Response {
    let running = api.export.running.load(Ordering::SeqCst);
    if running {
        api.export.cancel.store(true, Ordering::SeqCst);
    }
    json(&serde_json::json!({ "running": running }))
}

/// `GET api/check`: what `check_project` returns (`map_scale`, `needs_attention`, `course_file`, `courses`,
/// `layouts`, each note with `kind`, `severity`, `course` and `message`), for the page's notices.
pub(super) async fn get_check(Current(api): Current, headers: HeaderMap) -> Response {
    let lang = api.lang(&headers);
    let project = api.project.clone();
    let for_check = lang.clone();
    let answer = tokio::task::spawn_blocking(move || {
        let result = ops::check::check(&ops::check::CheckArgs {
            project: api.project.clone(),
        })?;
        let out = crate::report::check_out(
            &Texts::new(&for_check),
            &result,
            crate::mcp::MAX_ENTRIES,
            crate::mcp::MAX_NOTES,
        );
        Ok::<_, OpError>(serde_json::to_value(out).expect("a check result serialises"))
    })
    .await;
    match answer {
        Ok(Ok(mut value)) => {
            scrub_value(&mut value, "", &|text| scrub_notes(text, &project));
            json(&value)
        }
        Ok(Err(error)) => refusal(&lang, error, &project),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_shrink_to_file_names() {
        let project = std::path::Path::new("/home/ann/event/freemapper-print.toml");
        let text = scrub(
            "cannot read /home/ann/event/luebeck.omap: no such file; also \"/etc/x/y.ppen\" and C:\\Users\\a\\b.omap, D/H 12 stays",
            project,
        );
        assert_eq!(
            text,
            "cannot read luebeck.omap: no such file; also \"y.ppen\" and b.omap, D/H 12 stays"
        );
    }

    #[test]
    fn the_query_is_percent_decoded() {
        let q = query(Some("course=D%2FH%2012&layout=a4+x&rev=3&empty=&flag"));
        assert_eq!(q["course"], "D/H 12");
        assert_eq!(q["layout"], "a4 x");
        assert_eq!(q["rev"], "3");
        assert_eq!(q["empty"], "");
        assert_eq!(q["flag"], "");
        let umlaut = query(Some("course=L%C3%BCbeck"));
        assert_eq!(umlaut["course"], "Lübeck");
        // A broken escape drops the pair, never the request.
        assert!(!query(Some("a=%zz&b=1")).contains_key("a"));
        assert_eq!(query(Some("a=%zz&b=1"))["b"], "1");
        assert!(query(None).is_empty());
    }

    #[test]
    fn scrub_known_cuts_the_paths_of_the_project_and_nothing_else() {
        let dir = crate::ops::testing::viktoriapark_copy();
        let project = dir.path().join("freemapper-print.toml");
        let map = dir.path().join("berlin-viktoriapark.omap");
        let text = format!(
            "course \"/etc/passwd\" on {}, file {} and {}/x.pdf",
            map.display(),
            project.display(),
            dir.path().display()
        );
        assert_eq!(
            scrub_known(&text, &project),
            "course \"/etc/passwd\" on berlin-viktoriapark.omap, file freemapper-print.toml and x.pdf"
        );
    }

    #[test]
    fn absolute_logo_files_shrink_to_names_and_relative_ones_stay() {
        let mut value = serde_json::json!({
            "shared": [{ "file": "/home/ann/x/logo.png" }, { "file": "logos/a.svg" }],
            "layouts": [{ "elements": [{ "file": "/home/ann/y/b.png" }, { "text": "/etc/passwd" }] }],
        });
        absolute_files_to_names(&mut value);
        assert_eq!(value["shared"][0]["file"], "logo.png");
        assert_eq!(value["shared"][1]["file"], "logos/a.svg");
        assert_eq!(value["layouts"][0]["elements"][1]["text"], "/etc/passwd");
    }

    #[test]
    fn notes_lose_every_absolute_path_but_keep_a_quoted_course_name() {
        let dir = crate::ops::testing::luebeck_copy();
        let project = dir.path().join("freemapper-print.toml");
        // A logo outside the project folder, named by an absolute path.
        let outside = tempfile::tempdir().unwrap();
        let logo = outside.path().join("club.png");
        let text = std::fs::read_to_string(&project)
            .unwrap()
            .replace("logos/beispiel-sponsor.png", &logo.display().to_string());
        std::fs::write(&project, text).unwrap();
        let notes = format!(
            "the logo {} is missing; os says: cannot open {}/other.bin, also C:\\Users\\ann\\x.png and \\\\srv\\share\\y.png and C:/z/w.png; course \"/etc/passwd\" stays",
            logo.display(),
            outside.path().display(),
        );
        let clean = scrub_notes(&notes, &project);
        assert_eq!(
            clean,
            "the logo club.png is missing; os says: cannot open other.bin, also x.png and y.png and w.png; course \"/etc/passwd\" stays"
        );
    }

    #[test]
    fn the_page_table_keeps_at_most_32_pages_and_never_drops_the_one_just_served() {
        let api = Api::new(
            PathBuf::from("freemapper-print.toml"),
            None,
            Arc::new(ExportJob::default()),
        );
        for n in 0..40 {
            let page = format!("page{n}");
            api.note_request(&page, 5);
            let latest = api.latest.lock().unwrap();
            assert!(latest.len() <= PAGES_KEPT, "{}", latest.len());
            assert!(latest.contains_key(&page), "{page} was evicted at once");
        }
        // The oldest ones are gone and start counting again; the newest are still held.
        assert!(api.note_request("page39", 4));
        assert!(!api.note_request("page0", 4));
    }
}
