// SPDX-License-Identifier: AGPL-3.0-or-later

//! The start mode of the editor server: the project slot and the `api/start/*` routes (issue #23).
//!
//! The server starts without a project when the program is started without arguments. The editor routes answer
//! 409 `{ "start": true }` until `POST api/start/create` or `POST api/start/open` fills the slot; after that the
//! slot never changes (one start serves one project) and the address stays the same. Once the slot is filled,
//! every `api/start/*` route (also in `edit <project>` mode, where it is filled from the start) answers 409
//! `{ "started": true }` and does nothing else.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use fluent_bundle::FluentArgs;
use freemapper_print::project::FILE_NAME;
use freemapper_print::scale::MapKind;

use super::api::{Api, ExportJob, json, query, request_lang};
use crate::ops::{self, OpError};
use crate::start::browse::{self, Kinds};
use crate::start::recent::Recent;
use crate::text::Texts;

/// What every route shares: the project slot, read once per request, and the state of the start routes.
pub(super) struct Shared {
    slot: RwLock<Option<Arc<Api>>>,
    fixed: Option<String>,
    export: Arc<ExportJob>,
    /// Where `recent.json` lives; `None` without a config folder.
    recent_dir: Option<PathBuf>,
    /// Held by `create` and `open` for the whole call: two calls never interleave, and it is the only place the
    /// recent list is written (`Recent::push` has no lock of its own).
    start: Mutex<()>,
}

impl Shared {
    pub(super) fn new(
        project: Option<PathBuf>,
        fixed: Option<String>,
        export: Arc<ExportJob>,
        recent_dir: Option<PathBuf>,
    ) -> Self {
        let shared = Shared {
            slot: RwLock::new(None),
            fixed,
            export,
            recent_dir,
            start: Mutex::new(()),
        };
        if let Some(project) = project {
            shared.fill(project);
        }
        shared
    }

    /// The texts for what goes to the console: the language the person fixed, else English.
    fn process_texts(&self) -> Texts {
        let lang = self
            .fixed
            .as_deref()
            .and_then(|code| crate::text::TEXTS.parse_lang_arg(code).ok())
            .unwrap_or_else(crate::text::Lang::english);
        Texts::new(&lang)
    }

    /// The answer of a start route once the slot is filled, else `None`.
    fn started(&self) -> Option<Response> {
        self.current()
            .map(|_| conflict(&serde_json::json!({ "started": true })))
    }

    fn current(&self) -> Option<Arc<Api>> {
        self.slot.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn fill(&self, project: PathBuf) {
        let api = Api::new(project, self.fixed.clone(), Arc::clone(&self.export));
        *self.slot.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(api));
    }

    /// Fills the slot with `project` and puts it on the recent list. The caller holds `start`.
    fn start_with(&self, project: PathBuf) {
        if let Some(dir) = &self.recent_dir
            && let Err(error) = Recent::push(dir, &project)
        {
            let texts = self.process_texts();
            eprintln!(
                "{}",
                texts.get(
                    "start-recent-write-failed",
                    Some(&args!("reason" => error.to_string()))
                )
            );
        }
        self.fill(project);
    }
}

/// The project of this request. Without one the request is answered 409 `{ "start": true }`.
pub(super) struct Current(pub(super) Arc<Api>);

impl FromRequestParts<Arc<Shared>> for Current {
    type Rejection = Response;

    async fn from_request_parts(
        _parts: &mut Parts,
        shared: &Arc<Shared>,
    ) -> Result<Self, Self::Rejection> {
        shared
            .current()
            .map(Current)
            .ok_or_else(|| conflict(&serde_json::json!({ "start": true })))
    }
}

fn conflict(body: &serde_json::Value) -> Response {
    (
        StatusCode::CONFLICT,
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}

/// 400 with one sentence for the person as plain text.
fn bad(sentence: String) -> Response {
    (
        StatusCode::BAD_REQUEST,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        sentence,
    )
        .into_response()
}

fn sentence(texts: &Texts, error: OpError) -> String {
    format!("{:#}", crate::errors::op_error(texts, error))
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// `GET api/start/recent`: `{ "projects": [{ "path", "folder" }] }`, newest first, the files that still exist.
pub(super) async fn get_recent(State(shared): State<Arc<Shared>>) -> Response {
    if let Some(done) = shared.started() {
        return done;
    }
    let dir = shared.recent_dir.clone();
    let list = tokio::task::spawn_blocking(move || {
        dir.map(|d| Recent::visible(Recent::load(&d)))
            .unwrap_or_default()
    })
    .await
    .unwrap_or_default();
    let projects: Vec<_> = list
        .iter()
        .map(|path| {
            let folder = path
                .parent()
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            serde_json::json!({ "path": shown(path), "folder": folder })
        })
        .collect();
    json(&serde_json::json!({ "projects": projects }))
}

/// `GET api/start/browse?dir=&kinds=omap|courses|folder`: the `Listing` of `dir`; 400 with the reason when it
/// cannot be listed. Without `dir` only the start places come back.
pub(super) async fn get_browse(State(shared): State<Arc<Shared>>, request: Request) -> Response {
    if let Some(done) = shared.started() {
        return done;
    }
    let texts = Texts::new(&request_lang(shared.fixed.as_deref(), request.headers()));
    let params = query(request.uri().query());
    let kinds = match params.get("kinds").map(String::as_str) {
        Some("omap") => Kinds::Omap,
        Some("courses") => Kinds::Courses,
        Some("folder") => Kinds::Folder,
        _ => return bad(texts.plain("start-error-browse-kinds")),
    };
    let dir = params
        .get("dir")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from);
    let found = {
        let texts = texts.clone();
        tokio::task::spawn_blocking(move || browse::browse(dir.as_deref(), kinds, &texts)).await
    };
    match found {
        Ok(Ok(listing)) => match serde_json::to_value(&listing) {
            Ok(value) => json(&value),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Ok(Err(error)) => bad(error.message(&texts)),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET api/start/defaults?map=`: `{ "folder" }`, the folder a project for this map goes to by default.
pub(super) async fn get_defaults(State(shared): State<Arc<Shared>>, request: Request) -> Response {
    if let Some(done) = shared.started() {
        return done;
    }
    let params = query(request.uri().query());
    let Some(map) = params.get("map").filter(|m| !m.is_empty()) else {
        let texts = Texts::new(&request_lang(shared.fixed.as_deref(), request.headers()));
        return bad(texts.plain("start-error-map-missing"));
    };
    let map = PathBuf::from(map);
    match tokio::task::spawn_blocking(move || {
        browse::default_folder(&browse::default_root(), &map, crate::start::today())
    })
    .await
    {
        Ok(folder) => json(&serde_json::json!({ "folder": shown(&folder) })),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[derive(serde::Deserialize)]
struct CreateRequest {
    map: String,
    #[serde(default)]
    courses: Option<String>,
    folder: String,
    #[serde(default)]
    kind: Option<String>,
}

/// `POST api/start/create` with `{ map, courses?, folder, kind? }`: what `init` does for the same inputs, then
/// the project is the one this server serves.
///
/// 200 `{ project, notes }`; 409 `{ exists }` when the folder holds a project file (nothing is touched);
/// 422 `{ need_kind: true }` when the kind cannot be told; 400 with `init`'s sentence otherwise (nothing is
/// written then).
pub(super) async fn post_create(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let Ok(request) = serde_json::from_slice::<CreateRequest>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let lang = request_lang(shared.fixed.as_deref(), &headers);
    tokio::task::spawn_blocking(move || create(&shared, &Texts::new(&lang), request))
        .await
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn create(shared: &Shared, texts: &Texts, request: CreateRequest) -> Response {
    let absolute = |text: &str| {
        let path = PathBuf::from(text);
        path.is_absolute().then_some(path)
    };
    let (Some(map), Some(folder)) = (absolute(&request.map), absolute(&request.folder)) else {
        return bad(texts.plain("start-error-relative-path"));
    };
    let courses = match request.courses.as_deref().filter(|c| !c.is_empty()) {
        None => None,
        Some(text) => match absolute(text) {
            Some(path) => Some(path),
            None => return bad(texts.plain("start-error-relative-path")),
        },
    };
    let kind = match request.kind.as_deref().filter(|k| !k.is_empty()) {
        None => None,
        Some("sprint") => Some(MapKind::Sprint),
        Some("schoolyard") => Some(MapKind::Schoolyard),
        Some("forest") => Some(MapKind::Forest),
        Some(_) => return bad(texts.plain("start-error-kind")),
    };
    // One lock for the whole call: the check for an existing file, `init`, the slot and the recent list.
    let _turn = shared.start.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(done) = shared.started() {
        return done;
    }
    let existing = folder.join(FILE_NAME);
    if existing.exists() {
        return conflict(&serde_json::json!({ "exists": shown(&existing) }));
    }
    let mut notes = Vec::new();
    let result = ops::init::init(
        &ops::init::InitArgs {
            folder,
            map,
            title: None,
            kind,
            courses,
            sheet_lang: crate::words::sheet_lang(texts),
        },
        &|kind, contour, from_sidecar| {
            crate::commands::init::init_comments(texts, kind, contour, from_sidecar)
        },
        &mut |progress| {
            if matches!(progress, ops::init::InitProgress::SidecarUnusable { .. }) {
                notes.push(crate::commands::init::init_progress_line(texts, &progress));
            }
        },
    );
    match result {
        Ok(result) => {
            if !result.fits() {
                notes.push(texts.get(
                    "init-no-fit",
                    Some(&args!("scale" => result.map_scale.to_string())),
                ));
            }
            let project = result.path.clone();
            shared.start_with(project.clone());
            json(&serde_json::json!({ "project": shown(&project), "notes": notes }))
        }
        Err(OpError::KindUnknown) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            [(header::CONTENT_TYPE, "application/json")],
            r#"{"need_kind":true}"#,
        )
            .into_response(),
        Err(OpError::ProjectExists { path }) => {
            conflict(&serde_json::json!({ "exists": shown(&path) }))
        }
        Err(error) => bad(sentence(texts, error)),
    }
}

#[derive(serde::Deserialize)]
struct OpenRequest {
    project: String,
}

/// `POST api/start/open` with `{ project }` (a `freemapper-print.toml` or its folder): 200 `{ project }` once the
/// file loads and the editor serves it, else 400 with the sentence.
pub(super) async fn post_open(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let Ok(request) = serde_json::from_slice::<OpenRequest>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let lang = request_lang(shared.fixed.as_deref(), &headers);
    tokio::task::spawn_blocking(move || open(&shared, &Texts::new(&lang), &request.project))
        .await
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn open(shared: &Shared, texts: &Texts, project: &str) -> Response {
    let path = PathBuf::from(project);
    if !path.is_absolute() {
        return bad(texts.plain("start-error-relative-path"));
    }
    let file = ops::project_file(&path);
    let _turn = shared.start.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(done) = shared.started() {
        return done;
    }
    if let Err(error) = ops::load_project(&file) {
        return bad(sentence(texts, error));
    }
    shared.start_with(file.clone());
    json(&serde_json::json!({ "project": shown(&file) }))
}
