// SPDX-License-Identifier: AGPL-3.0-or-later

//! The server of the editor: the routes on top of `freemapper_web::serve`.
//!
//! Routes below the token: `GET /` (the page), `GET /assets/*` (the page's own files), `POST /api/done` (ends
//! the server), `GET /api/texts` (the page's words). The suite assets at `/suite/*` come from `freemapper-web`.
//! The start routes `GET api/start/recent`, `GET api/start/browse`, `GET api/start/defaults`,
//! `POST api/start/create` and `POST api/start/open` (see `start_api`) serve the start view until a project is
//! open; after that they answer 409 `{ "started": true }`.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Router;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use freemapper_print::web::{self, LocalServer, ServeOptions, WebError};
use std::path::PathBuf;
use tokio::sync::Notify;

use super::api::{self, ExportJob};
use super::start_api::{self, Shared};
use crate::ops::OpError;
use crate::text::TEXTS;

/// Only the page's own files, plus the suite assets of `freemapper-web`; nothing from the network.
pub(super) const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
connect-src 'self'; base-uri 'none'; form-action 'none'";

/// The page and its own assets, embedded.
#[derive(rust_embed::RustEmbed)]
#[folder = "src/editor/web"]
struct Assets;

fn options(port: u16) -> ServeOptions {
    ServeOptions {
        port,
        strict_post: true,
        ..ServeOptions::new(CSP)
    }
}

async fn index() -> Response {
    web::embedded::<Assets>("index.html")
}

async fn asset(Path(path): Path<String>) -> Response {
    if path == "index.html" {
        // The page has its own route; keep one address for it.
        return StatusCode::NOT_FOUND.into_response();
    }
    web::embedded::<Assets>(&path)
}

/// 200 and the end of the server; the page calls it from `Fertig`.
async fn done(done: Arc<Notify>, job: Arc<ExportJob>, _body: axum::body::Bytes) -> Response {
    // An export in progress stops after the sheet in hand; the server waits for it, so no PDF is left half written.
    job.closing.store(true, std::sync::atomic::Ordering::SeqCst);
    done.notify_one();
    ([(header::CONTENT_TYPE, "application/json")], "{}").into_response()
}

/// Every `editor-*` and `suite-*` message for the page, as `{ lang, texts }`. The language is the one the
/// person set (`--lang`, `FREEMAPPER_LANG`), else the browser's `Accept-Language`, else English (core ADR 0030).
async fn texts(fixed: Option<String>, headers: HeaderMap) -> Response {
    let accept = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok());
    let code = web::texts_language(fixed.as_deref(), accept);
    let lang = TEXTS
        .parse_lang_arg(code)
        .unwrap_or_else(|_| crate::text::Lang::english());
    let texts: BTreeMap<String, String> = TEXTS
        .message_ids("en")
        .into_iter()
        .filter(|id| id.starts_with("editor-") || id.starts_with("suite-"))
        .map(|id| {
            let message = TEXTS.text(&lang, &id, &[]);
            (id, message)
        })
        .collect();
    let body = serde_json::json!({ "lang": lang.code(), "texts": texts }).to_string();
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}

fn routes(
    prefix: &str,
    shutdown: Arc<Notify>,
    fixed: Option<String>,
    shared: Arc<Shared>,
    job: Arc<ExportJob>,
) -> Router {
    Router::new()
        .route(
            &format!("{prefix}/api/start/recent"),
            get(start_api::get_recent),
        )
        .route(
            &format!("{prefix}/api/start/browse"),
            get(start_api::get_browse),
        )
        .route(
            &format!("{prefix}/api/start/defaults"),
            get(start_api::get_defaults),
        )
        .route(
            &format!("{prefix}/api/start/create"),
            post(start_api::post_create),
        )
        .route(
            &format!("{prefix}/api/start/open"),
            post(start_api::post_open),
        )
        .route(&format!("{prefix}/api/project"), get(api::get_project))
        .route(&format!("{prefix}/api/revision"), get(api::get_revision))
        .route(&format!("{prefix}/api/spec"), get(api::get_spec))
        .route(&format!("{prefix}/api/preview"), get(api::get_preview))
        .route(&format!("{prefix}/api/hit"), post(api::post_hit))
        .route(&format!("{prefix}/api/op/{{name}}"), post(api::post_op))
        .route(&format!("{prefix}/api/check"), get(api::get_check))
        .route(&format!("{prefix}/api/export"), post(api::post_export))
        .route(
            &format!("{prefix}/api/export/status"),
            get(api::get_export_status),
        )
        .route(
            &format!("{prefix}/api/export/cancel"),
            post(api::post_export_cancel),
        )
        .route(&format!("{prefix}/api/undo"), post(api::post_undo))
        .route(&format!("{prefix}/api/redo"), post(api::post_redo))
        .with_state(shared)
        .route(&format!("{prefix}/"), get(index))
        .route(
            &format!("{prefix}/api/texts"),
            get(move |headers: HeaderMap| texts(fixed.clone(), headers)),
        )
        .route(&format!("{prefix}/assets/{{*path}}"), get(asset))
        .route(
            &format!("{prefix}/api/done"),
            post(move |body: axum::body::Bytes| {
                done(Arc::clone(&shutdown), Arc::clone(&job), body)
            }),
        )
}

/// Starts the server on `port`.
pub(super) async fn start(
    port: u16,
    shared: Arc<Shared>,
    fixed: Option<String>,
    job: Arc<ExportJob>,
) -> Result<LocalServer, WebError> {
    web::serve(
        move |prefix, shutdown| routes(prefix, shutdown, fixed, shared, job),
        options(port),
    )
    .await
}

/// Starts the server, calls `announce` with its address, and waits until `POST api/done` or Ctrl+C ends it.
/// Without a `project` the server starts in start mode (see `start_api`); `recent_dir` holds `recent.json`.
pub(super) fn serve_until_done(
    port: u16,
    project: Option<PathBuf>,
    fixed: Option<String>,
    recent_dir: Option<PathBuf>,
    announce: impl FnOnce(&str),
) -> Result<(), OpError> {
    let serve_error = |source: std::io::Error| OpError::Serve {
        source: anyhow::Error::new(source),
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(serve_error)?;
    runtime.block_on(async {
        let job = Arc::new(ExportJob::default());
        let shared = Arc::new(Shared::new(
            project,
            fixed.clone(),
            Arc::clone(&job),
            recent_dir,
        ));
        let server = start(port, shared, fixed, Arc::clone(&job))
            .await
            .map_err(|e| OpError::Serve {
                source: anyhow::Error::new(e),
            })?;
        announce(&server.url);
        let stop = server.shutdown();
        let finished = server.finished();
        tokio::pin!(finished);
        let result = tokio::select! {
            result = &mut finished => result,
            _ = tokio::signal::ctrl_c() => {
                job.closing.store(true, std::sync::atomic::Ordering::SeqCst);
                stop.notify_one();
                finished.await
            }
        };
        result.map_err(serve_error)
    })
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use super::super::{EditArgs, run_with};
    use crate::ops::testing::viktoriapark;
    use crate::text::{Lang, Texts};

    /// A writer the test can read while `run_with` still runs.
    #[derive(Clone, Default)]
    struct Shared(Arc<Mutex<Vec<u8>>>);

    impl Write for Shared {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    struct Running {
        out: Shared,
        opened: Arc<AtomicUsize>,
        thread: std::thread::JoinHandle<Result<(), crate::ops::OpError>>,
        /// `127.0.0.1:port`
        host: String,
        /// `/token`
        prefix: String,
    }

    fn start(no_browser: bool) -> Running {
        start_with(no_browser, None)
    }

    fn start_with(no_browser: bool, lang: Option<&str>) -> Running {
        start_on(viktoriapark(), no_browser, lang)
    }

    fn start_on(project: std::path::PathBuf, no_browser: bool, lang: Option<&str>) -> Running {
        let lang = lang.map(str::to_owned);
        let out = Shared::default();
        let opened = Arc::new(AtomicUsize::new(0));
        let (writer, counter) = (out.clone(), Arc::clone(&opened));
        let args = EditArgs {
            project,
            port: 0,
            no_browser,
            lang,
        };
        let thread = std::thread::spawn(move || {
            let texts = Texts::new(&Lang::english());
            let mut writer = writer;
            run_with(&args, &texts, &mut writer, &|_| {
                counter.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
        });
        let begin = Instant::now();
        let url = loop {
            let text = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
            if let Some(start) = text.find("http://127.0.0.1:") {
                let rest = &text[start..];
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                break rest[..end].trim_end_matches('.').to_string();
            }
            assert!(begin.elapsed() < Duration::from_secs(10), "no address");
            std::thread::sleep(Duration::from_millis(20));
        };
        let rest = url.strip_prefix("http://").unwrap();
        let (host, path) = rest.split_once('/').unwrap();
        let prefix = format!("/{}", path.trim_end_matches('/'));
        Running {
            out,
            opened,
            thread,
            host: host.to_string(),
            prefix,
        }
    }

    /// Status line code and the whole answer, from a raw request.
    fn request(
        host: &str,
        request_host: &str,
        method: &str,
        path: &str,
        extra: &str,
    ) -> (u16, String) {
        request_with(host, request_host, method, path, extra, "{}")
    }

    /// One try of a raw request: the status line code and the whole answer.
    fn try_request(
        host: &str,
        request_host: &str,
        method: &str,
        path: &str,
        extra: &str,
        post_body: &str,
    ) -> std::io::Result<(u16, String)> {
        let mut stream = TcpStream::connect(host)?;
        // Long: a request that waits at a gate, or a sheet drawn on a loaded machine, can take its time.
        stream.set_read_timeout(Some(Duration::from_secs(90)))?;
        let body = if method == "POST" { post_body } else { "" };
        // One write: headers and body in one segment, so the server never answers a half-sent request.
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {request_host}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes())?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        let code = answer.split(' ').nth(1).unwrap().parse().unwrap();
        Ok((code, answer))
    }

    /// [`request`] with the body of a POST given. A GET that a loaded machine resets is tried again.
    fn request_with(
        host: &str,
        request_host: &str,
        method: &str,
        path: &str,
        extra: &str,
        post_body: &str,
    ) -> (u16, String) {
        let mut tries = if method == "GET" { 3 } else { 1 };
        loop {
            match try_request(host, request_host, method, path, extra, post_body) {
                Ok(answer) => return answer,
                Err(_) if tries > 1 => tries -= 1,
                Err(error) => panic!("{method} {path}: {error}"),
            }
        }
    }

    fn get(run: &Running, path: &str) -> (u16, String) {
        request(
            &run.host,
            &run.host,
            "GET",
            &format!("{}{path}", run.prefix),
            "",
        )
    }

    fn post_done(run: &Running, extra: &str) -> (u16, String) {
        request(
            &run.host,
            &run.host,
            "POST",
            &format!("{}/api/done", run.prefix),
            extra,
        )
    }

    fn finish(run: Running) {
        let origin = format!(
            "Origin: http://{}\r\nContent-Type: application/json\r\n",
            run.host
        );
        // Only this race is tolerated: the server shuts down as it answers `done`, so the answer can be lost to a
        // reset connection. Then the thread's end is the proof that `done` arrived. Every other request is read
        // in full by its handler and sent in one write, so a reset there is a real failure.
        let path = format!("{}/api/done", run.prefix);
        if let Ok((code, _)) = try_request(&run.host, &run.host, "POST", &path, &origin, "{}") {
            assert_eq!(code, 200);
        }
        // `done` must end the server; a hang here is a failed test, not a stuck run.
        let begin = Instant::now();
        while !run.thread.is_finished() {
            assert!(
                begin.elapsed() < Duration::from_secs(15),
                "the server did not end"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        run.thread.join().unwrap().unwrap();
    }

    #[test]
    fn the_printed_address_has_the_token_and_the_page_loads() {
        let run = start(true);
        let text = String::from_utf8(run.out.0.lock().unwrap().clone()).unwrap();
        let token = run.prefix.trim_start_matches('/');
        assert_eq!(token.len(), 32, "{text}");
        assert!(text.contains(token));
        let (code, answer) = get(&run, "/");
        assert_eq!(code, 200);
        assert!(answer.contains("suite/suite.css"));
        assert!(answer.contains("script-src 'self'"));
        assert!(answer.contains("form-action 'none'"));
        assert_eq!(get(&run, "/suite/suite.css").0, 200);
        assert_eq!(get(&run, "/suite/api.js").0, 200);
        assert_eq!(get(&run, "/assets/app.js").0, 200);
        assert_eq!(get(&run, "/assets/nothing.js").0, 404);
        finish(run);
    }

    #[test]
    fn a_wrong_token_is_404() {
        let run = start(true);
        let (code, _) = request(
            &run.host,
            &run.host,
            "GET",
            "/00000000000000000000000000000000/",
            "",
        );
        assert_eq!(code, 404);
        let (code, _) = request(&run.host, &run.host, "GET", "/", "");
        assert_eq!(code, 404);
        finish(run);
    }

    #[test]
    fn a_wrong_host_is_refused() {
        let run = start(true);
        let (code, _) = request(
            &run.host,
            "evil.example",
            "GET",
            &format!("{}/", run.prefix),
            "",
        );
        assert_eq!(code, 403);
        finish(run);
    }

    #[test]
    fn a_post_without_the_json_content_type_is_refused_and_the_server_goes_on() {
        let run = start(true);
        let origin = format!("Origin: http://{}\r\n", run.host);
        assert_eq!(post_done(&run, &origin).0, 403);
        let plain = format!("{origin}Content-Type: text/plain\r\n");
        assert_eq!(post_done(&run, &plain).0, 403);
        let no_origin = "Content-Type: application/json\r\n";
        assert_eq!(post_done(&run, no_origin).0, 403);
        // Still running.
        assert_eq!(get(&run, "/").0, 200);
        finish(run);
    }

    fn texts_with(run: &Running, accept: Option<&str>) -> serde_json::Value {
        let extra = accept.map_or(String::new(), |a| format!("Accept-Language: {a}\r\n"));
        let (code, answer) = request(
            &run.host,
            &run.host,
            "GET",
            &format!("{}/api/texts", run.prefix),
            &extra,
        );
        assert_eq!(code, 200);
        serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap()
    }

    #[test]
    fn texts_come_as_lang_and_texts_in_the_language_order() {
        // The person's setting wins over the browser.
        let run = start_with(true, Some("de"));
        let answer = texts_with(&run, Some("en-US,en;q=0.9"));
        assert_eq!(answer["lang"], "de");
        assert_eq!(answer["texts"]["editor-menu-file"], "Datei");
        assert_eq!(answer["texts"]["suite-banner-dismiss"], "Schließen");
        finish(run);
        // Nothing set: the browser decides, the highest q-value first, else English.
        let run = start(true);
        assert_eq!(texts_with(&run, Some("de;q=0.5,en;q=0.8"))["lang"], "en");
        assert_eq!(texts_with(&run, Some("fr, de-AT;q=0.7"))["lang"], "de");
        let plain = texts_with(&run, Some("fr"));
        assert_eq!(plain["lang"], "en");
        assert_eq!(plain["texts"]["editor-menu-file"], "File");
        assert_eq!(texts_with(&run, None)["lang"], "en");
        finish(run);
        // A language the program has no texts in counts as unset.
        let run = start_with(true, Some("fr"));
        assert_eq!(texts_with(&run, Some("de"))["lang"], "de");
        finish(run);
    }

    #[test]
    fn the_language_the_person_set_is_the_argument_then_the_environment() {
        use super::super::fixed_language;
        let env = |name: &str| (name == "FREEMAPPER_LANG").then(|| "de".to_owned());
        assert_eq!(fixed_language(Some("en"), &env).as_deref(), Some("en"));
        assert_eq!(fixed_language(None, &env).as_deref(), Some("de"));
        let none = |_: &str| None;
        assert_eq!(fixed_language(None, &none), None);
        // LANG and LC_* do not fix the page's language.
        let locale = |name: &str| (name == "LANG").then(|| "de_DE.UTF-8".to_owned());
        assert_eq!(fixed_language(None, &locale), None);
    }

    #[test]
    fn a_post_without_origin_is_refused_even_with_a_revision() {
        let run = start(true);
        let extra = "Content-Type: application/json\r\nX-Freemapper-Revision: 0123456789abcdef\r\n";
        assert_eq!(post_done(&run, extra).0, 403);
        assert_eq!(get(&run, "/").0, 200);
        finish(run);
    }

    #[test]
    fn done_ends_run() {
        let run = start(true);
        assert!(!run.thread.is_finished());
        finish(run);
    }

    #[test]
    fn no_browser_opens_nothing_and_without_it_the_browser_opens_once() {
        let run = start(true);
        assert_eq!(run.opened.load(Ordering::SeqCst), 0);
        let opened = Arc::clone(&run.opened);
        finish(run);
        assert_eq!(opened.load(Ordering::SeqCst), 0);
        let run = start(false);
        assert_eq!(run.opened.load(Ordering::SeqCst), 1);
        finish(run);
    }

    #[test]
    fn a_missing_project_is_an_error_before_any_server_starts() {
        let args = EditArgs {
            project: "/nonexistent/freemapper-print-project".into(),
            port: 0,
            no_browser: true,
            lang: None,
        };
        let texts = Texts::new(&Lang::english());
        let mut out = Vec::new();
        let result = run_with(&args, &texts, &mut out, &|_| Ok(()));
        assert!(matches!(
            result,
            Err(crate::ops::OpError::LoadProject { .. })
        ));
        assert!(out.is_empty());
    }

    // ---- the read API ----

    use crate::ops::testing::{luebeck, luebeck_copy};

    /// The JSON body of an answer.
    fn body_json(answer: &str) -> serde_json::Value {
        serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap()
    }

    fn post_json(run: &Running, path: &str, body: &str) -> (u16, String) {
        let extra = format!(
            "Origin: http://{}\r\nContent-Type: application/json\r\n",
            run.host
        );
        request_with(
            &run.host,
            &run.host,
            "POST",
            &format!("{}{path}", run.prefix),
            &extra,
            body,
        )
    }

    #[test]
    fn project_has_the_shape_of_the_project_info_and_the_files_revision() {
        let run = start(true);
        let (code, answer) = get(&run, "/api/project");
        assert_eq!(code, 200);
        let mut got = body_json(&answer);
        // The sources signature (length and time of the map and the course file) is checked on its own.
        let sources = got.as_object_mut().unwrap().remove("sources").unwrap();
        assert_eq!(sources.as_str().unwrap().split(',').count(), 2);
        let info = crate::ops::project::info(&crate::ops::project::InfoArgs {
            project: viktoriapark(),
        })
        .unwrap();
        let mut want = serde_json::to_value(&info).unwrap();
        let object = want.as_object_mut().unwrap();
        // The absolute path stays on the server.
        object.remove("path");
        let bytes = std::fs::read(viktoriapark().join("freemapper-print.toml")).unwrap();
        object.insert(
            "revision".into(),
            freemapper_print::web::revision(&bytes).into(),
        );
        object["courses"][0]["key"] = serde_json::json!({ "course": "Training" });
        object.insert("lang".into(), "en".into());
        object.insert("can_undo".into(), false.into());
        object.insert("can_redo".into(), false.into());
        assert_eq!(got, want);
        assert!(!answer.contains(env!("CARGO_MANIFEST_DIR")));
        let (_, revision) = get(&run, "/api/revision");
        assert_eq!(body_json(&revision)["revision"], want["revision"]);
        finish(run);
    }

    #[test]
    fn preview_is_the_renderers_svg_for_the_same_inputs() {
        let run = start(true);
        let (code, answer) = get(&run, "/api/preview?course=Training&rev=1");
        assert_eq!(code, 200);
        let got = body_json(&answer);
        let drawn =
            super::super::preview::draw(&viktoriapark(), Some(&whole("Training")), None).unwrap();
        assert_eq!(got["svg"], drawn.svg().unwrap());
        // The only style attribute the renderer writes is the blend of the overprint, on an element without a
        // class of its own: the page turns exactly that text into a class (`sheet.js`), because its CSP blocks
        // style attributes.
        let svg = got["svg"].as_str().unwrap();
        let blend = " style=\"mix-blend-mode:multiply\"";
        assert!(svg.contains(blend), "the course overprint multiplies");
        assert_eq!(svg.matches(" style=").count(), svg.matches(blend).count());
        for (at, _) in svg.match_indices(blend) {
            let tag = &svg[svg[..at].rfind('<').unwrap()..at];
            assert!(!tag.contains(" class="), "{tag}");
        }
        assert_eq!(
            got["page_mm"],
            serde_json::json!([drawn.page.page_mm.0, drawn.page.page_mm.1])
        );
        assert_eq!(got["course"], "Training");
        assert!(got["notes"].is_array());
        assert!(
            got["elements"]
                .as_array()
                .unwrap()
                .iter()
                .all(|e| e["rect_mm"].as_array().unwrap().len() == 4)
        );
        // An unknown course is refused with a sentence.
        let (code, answer) = get(&run, "/api/preview?course=Nope&rev=2");
        assert_eq!(code, 422);
        assert!(answer.contains("Nope"), "{answer}");
        finish(run);
    }

    #[test]
    fn a_project_without_courses_previews_the_layout() {
        let run = start_on(luebeck(), true, None);
        let (code, answer) = get(&run, "/api/preview");
        assert_eq!(code, 200);
        let got = body_json(&answer);
        assert!(got["course"].is_null());
        assert_eq!(got["layout"], "a4-4000");
        assert_eq!(got["page_mm"], serde_json::json!([297.0, 210.0]));
        let (_, answer) = get(&run, "/api/preview?layout=a3-3000");
        assert_eq!(
            body_json(&answer)["page_mm"],
            serde_json::json!([420.0, 297.0])
        );
        finish(run);
    }

    fn draws_of(project: &std::path::Path) -> usize {
        super::super::api::DRAWS
            .lock()
            .unwrap()
            .get(project)
            .copied()
            .unwrap_or(0)
    }

    #[test]
    fn a_sheet_that_did_not_change_is_drawn_once() {
        let dir = luebeck_copy();
        let run = start_on(dir.path().to_path_buf(), true, None);
        let project = dir.path().join("freemapper-print.toml");
        let first = get(&run, "/api/preview?layout=a4-4000");
        assert_eq!(first.0, 200);
        let drawn = draws_of(&project);
        assert_eq!(drawn, 1);
        assert_eq!(get(&run, "/api/preview?layout=a4-4000").0, 200);
        assert_eq!(draws_of(&project), drawn);
        // Another layout is another sheet.
        assert_eq!(get(&run, "/api/preview?layout=a3-3000").0, 200);
        assert_eq!(draws_of(&project), drawn + 1);
        finish(run);
    }

    #[test]
    fn a_newer_request_supersedes_an_older_one_of_the_same_page() {
        let dir = luebeck_copy();
        let run = start_on(dir.path().to_path_buf(), true, None);
        let project = dir.path().join("freemapper-print.toml");
        // Arrival: the newest number of a page wins, an older one is dropped at once.
        assert_eq!(
            get(&run, "/api/preview?layout=a4-4000&page=p1&rev=5").0,
            200
        );
        let (code, answer) = get(&run, "/api/preview?layout=a4-4000&page=p1&rev=4");
        assert_eq!(code, 409);
        assert_eq!(body_json(&answer)["error"], "superseded");
        // While waiting for its turn: the older request is held before it draws until the newer one is sent.
        let (reached_tx, reached_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        *super::super::api::GATE.lock().unwrap() = Some((project.clone(), reached_tx, release_rx));
        let drawn_before = draws_of(&project);
        let (host, prefix) = (run.host.clone(), run.prefix.clone());
        let older = std::thread::spawn(move || {
            request(
                &host,
                &host,
                "GET",
                &format!("{prefix}/api/preview?layout=a3-3000&page=p1&rev=10"),
                "",
            )
        });
        reached_rx.recv_timeout(Duration::from_secs(30)).unwrap();
        let (code, newer) = get(&run, "/api/preview?layout=a4-4000&page=p1&rev=11");
        assert_eq!(code, 200);
        assert_eq!(
            body_json(&newer)["page_mm"],
            serde_json::json!([297.0, 210.0])
        );
        let drawn_by_newer = draws_of(&project);
        release_tx.send(()).unwrap();
        let (code, answer) = older.join().unwrap();
        assert_eq!(code, 409, "{}", &answer[..answer.len().min(300)]);
        // The older request dropped out before it started: no sheet was drawn for it.
        assert_eq!(draws_of(&project), drawn_by_newer);
        assert!(drawn_by_newer >= drawn_before);
        // The superseded request did not replace the newer sheet in the cache: a click resolves on a4-4000 as before.
        let (code, _) = post_json(
            &run,
            "/api/hit",
            r#"{"layout":"a4-4000","x_mm":-9,"y_mm":-9}"#,
        );
        assert_eq!(code, 200);
        // Without a number nothing is superseded.
        assert_eq!(get(&run, "/api/preview?layout=a4-4000").0, 200);
        assert_eq!(get(&run, "/api/preview?rev=x").0, 400);
        assert_eq!(get(&run, "/api/preview?page=a%20b&rev=1").0, 400);
        finish(run);
    }

    #[test]
    fn two_pages_do_not_outdate_each_other() {
        // A second tab (or a reload) has an id of its own; neither page drops the other's requests, however its
        // numbers compare, and each gets its sheet.
        let run = start_on(luebeck(), true, None);
        assert_eq!(
            get(
                &run,
                "/api/preview?layout=a4-4000&page=tab1&rev=1700000050000"
            )
            .0,
            200
        );
        assert_eq!(
            get(&run, "/api/preview?layout=a3-3000&page=tab2&rev=3").0,
            200
        );
        assert_eq!(
            get(
                &run,
                "/api/preview?layout=a4-4000&page=tab1&rev=1700000050001"
            )
            .0,
            200
        );
        assert_eq!(
            get(&run, "/api/preview?layout=a3-3000&page=tab2&rev=4").0,
            200
        );
        // Within a page an older number is still dropped.
        assert_eq!(
            get(&run, "/api/preview?layout=a4-4000&page=tab2&rev=3").0,
            409
        );
        assert_eq!(
            get(
                &run,
                "/api/preview?layout=a4-4000&page=tab1&rev=1700000000000"
            )
            .0,
            409
        );
        finish(run);
    }

    #[test]
    fn errors_never_carry_an_absolute_path() {
        let dir = luebeck_copy();
        let run = start_on(dir.path().to_path_buf(), true, None);
        std::fs::remove_file(dir.path().join("luebeck.omap")).unwrap();
        for path in ["/api/project", "/api/preview?layout=a4-4000&rev=1"] {
            let (code, answer) = get(&run, path);
            assert_eq!(code, 422, "{path}");
            let body = answer.split("\r\n\r\n").nth(1).unwrap();
            assert!(!body.is_empty());
            assert!(!body.contains('/') && !body.contains(":\\"), "{body}");
        }
        let (code, answer) = post_json(
            &run,
            "/api/hit",
            r#"{"layout":"a4-4000","x_mm":1,"y_mm":1}"#,
        );
        assert_eq!(code, 422);
        assert!(!answer.split("\r\n\r\n").nth(1).unwrap().contains('/'));
        std::fs::remove_file(dir.path().join("freemapper-print.toml")).unwrap();
        for path in ["/api/revision", "/api/project"] {
            let (code, answer) = get(&run, path);
            assert_eq!(code, 422, "{path}");
            let body = answer.split("\r\n\r\n").nth(1).unwrap();
            assert!(!body.contains('/') && !body.contains(":\\"), "{body}");
        }
        finish(run);
    }

    #[test]
    fn a_map_saved_again_changes_the_sources_signature() {
        let dir = luebeck_copy();
        let run = start_on(dir.path().to_path_buf(), true, None);
        let (_, first) = get(&run, "/api/revision");
        let first = body_json(&first);
        let map = std::fs::File::options()
            .write(true)
            .open(dir.path().join("luebeck.omap"))
            .unwrap();
        map.set_modified(std::time::SystemTime::now() + Duration::from_secs(60))
            .unwrap();
        drop(map);
        let (_, second) = get(&run, "/api/revision");
        let second = body_json(&second);
        // The project file is the same, the map is not.
        assert_eq!(first["revision"], second["revision"]);
        assert_ne!(first["sources"], second["sources"]);
        // The sheet is drawn again for the new signature (the cache does not answer for the old one).
        assert_eq!(
            get(&run, "/api/preview?layout=a4-4000&rev=1700000000001").0,
            200
        );
        let (_, project) = get(&run, "/api/project");
        assert_eq!(body_json(&project)["sources"], second["sources"]);
        finish(run);
    }

    #[test]
    fn a_logo_or_team_table_saved_again_changes_the_sources_signature() {
        let dir = luebeck_copy();
        let file = dir.path().join("freemapper-print.toml");
        let text = std::fs::read_to_string(&file).unwrap();
        let logo = "\n[[shared]]\nid = \"club\"\nkind = \"logo\"\nfile = \"club.svg\"\nwidth_mm = 10.0\n\
                    anchor = { to = \"page\", corner = \"bottom_left\", offset_mm = [5.0, 5.0] }\n";
        let text = text.replacen("[sources]\n", "[sources]\nassignments = \"teams.xml\"\n", 1);
        std::fs::write(&file, format!("{text}{logo}")).unwrap();
        let run = start_on(dir.path().to_path_buf(), true, None);
        let sources = || {
            let (_, body) = get(&run, "/api/revision");
            body_json(&body)["sources"].clone()
        };
        let mut seen = vec![sources()];
        for name in ["club.svg", "teams.xml"] {
            std::fs::write(dir.path().join(name), "<svg/>").unwrap();
            let now = sources();
            assert!(!seen.contains(&now), "{name}: {now} in {seen:?}");
            seen.push(now);
        }
        finish(run);
    }

    #[test]
    fn hit_finds_a_number_a_map_object_and_a_mask_through_the_route() {
        use super::super::preview::draw;
        // A number: Training of the Viktoriapark example.
        let run = start(true);
        let drawn = draw(&viktoriapark(), Some(&whole("Training")), None).unwrap();
        let (code, centre) = drawn
            .report
            .numbers
            .iter()
            .find(|(_, c)| drawn.pick(c.0, c.1).is_some_and(|p| p.kind == "number"))
            .map(|(code, c)| (code.clone(), *c))
            .unwrap();
        let body = format!(
            r#"{{"course":"Training","x_mm":{},"y_mm":{}}}"#,
            centre.0, centre.1
        );
        let (status, answer) = post_json(&run, "/api/hit", &body);
        assert_eq!(status, 200);
        let pick = body_json(&answer);
        assert_eq!(
            (pick["kind"].as_str(), pick["id"].as_str()),
            (Some("number"), Some(code.as_str()))
        );
        finish(run);
        // A map object and a mask: Fenster of the window example.
        let project = std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/examples/luebeck-training-window"
        ));
        let run = start_on(project.clone(), true, None);
        let drawn = draw(&project, Some(&whole("Fenster")), None).unwrap();
        let frame = drawn.page.clip;
        let mut wanted = std::collections::BTreeMap::new();
        for i in 0..80 {
            for j in 0..50 {
                let x = frame.min.0 + (frame.max.0 - frame.min.0) * f64::from(i) / 80.0;
                let y = frame.min.1 + (frame.max.1 - frame.min.1) * f64::from(j) / 50.0;
                if let Some(p) = drawn.pick(x, y) {
                    wanted.entry(p.kind).or_insert((x, y, p.id));
                }
            }
        }
        for kind in ["map_object", "mask"] {
            let (x, y, id) = wanted.get(kind).unwrap_or_else(|| panic!("no {kind}"));
            let body = format!(r#"{{"course":"Fenster","x_mm":{x},"y_mm":{y}}}"#);
            let (status, answer) = post_json(&run, "/api/hit", &body);
            assert_eq!(status, 200);
            let pick = body_json(&answer);
            assert_eq!(
                (pick["kind"].as_str(), pick["id"].as_str()),
                (Some(kind), Some(id.as_str()))
            );
        }
        finish(run);
    }

    #[test]
    fn hit_names_what_lies_at_a_point_and_needs_origin_and_json() {
        let run = start_on(luebeck(), true, None);
        let (_, answer) = get(&run, "/api/preview?layout=a4-4000");
        let got = body_json(&answer);
        let title = got["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == "title")
            .unwrap();
        let r: Vec<f64> = title["rect_mm"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let body = format!(
            r#"{{"layout":"a4-4000","x_mm":{},"y_mm":{}}}"#,
            (r[0] + r[2]) / 2.0,
            (r[1] + r[3]) / 2.0
        );
        let (code, answer) = post_json(&run, "/api/hit", &body);
        assert_eq!(code, 200);
        let pick = body_json(&answer);
        assert_eq!(
            (pick["kind"].as_str(), pick["id"].as_str()),
            (Some("element"), Some("title"))
        );
        let (code, answer) = post_json(
            &run,
            "/api/hit",
            r#"{"layout":"a4-4000","x_mm":-9,"y_mm":-9}"#,
        );
        assert_eq!(code, 200);
        assert!(body_json(&answer)["kind"].is_null());
        // An empty layout is none, and a layout the project lacks is refused.
        for (layout, status) in [("", 200), ("no-such-layout", 422)] {
            let body = format!(r#"{{"layout":"{layout}","x_mm":-9,"y_mm":-9}}"#);
            assert_eq!(post_json(&run, "/api/hit", &body).0, status, "{layout}");
        }
        assert_eq!(post_json(&run, "/api/hit", "not json").0, 400);
        let no_origin = request_with(
            &run.host,
            &run.host,
            "POST",
            &format!("{}/api/hit", run.prefix),
            "Content-Type: application/json\r\n",
            &body,
        );
        assert_eq!(no_origin.0, 403);
        finish(run);
    }

    /// The project file's revision as the server reports it now.
    fn revision_of(run: &Running) -> String {
        let (_, answer) = get(run, "/api/revision");
        body_json(&answer)["revision"].as_str().unwrap().to_owned()
    }

    /// `POST` with the revision header (`None`: without it).
    fn write(run: &Running, path: &str, revision: Option<&str>, body: &str) -> (u16, String) {
        let header = revision
            .map(|r| format!("X-Freemapper-Revision: {r}\r\n"))
            .unwrap_or_default();
        let extra = format!(
            "Origin: http://{}\r\nContent-Type: application/json\r\n{header}",
            run.host
        );
        request_with(
            &run.host,
            &run.host,
            "POST",
            &format!("{}{path}", run.prefix),
            &extra,
            body,
        )
    }

    fn sources_of(run: &Running) -> String {
        let (_, answer) = get(run, "/api/revision");
        body_json(&answer)["sources"].as_str().unwrap().to_owned()
    }

    /// `body` with the signature of the map and course file as they are now, for the ops that need it and unless the
    /// body has one: what the page sends for a sheet drawn a moment ago.
    fn signed(run: &Running, name: &str, body: &str) -> String {
        let mut value: serde_json::Value = serde_json::from_str(body).unwrap();
        let moves = value.get("dx_mm").is_some();
        if (matches!(name, "numbers_accept" | "mask_window") || moves && name != "move_element")
            && value.get("sources").is_none()
        {
            value["sources"] = sources_of(run).into();
        }
        value.to_string()
    }

    /// A write that must succeed; the new revision.
    fn op(run: &Running, name: &str, body: &str) -> String {
        let body = &signed(run, name, body);
        let revision = revision_of(run);
        let (code, answer) = write(run, &format!("/api/op/{name}"), Some(&revision), body);
        assert_eq!(code, 200, "{answer}");
        body_json(&answer)["revision"].as_str().unwrap().to_owned()
    }

    fn undo_or_redo(run: &Running, what: &str, revision: &str) -> (u16, String) {
        write(run, &format!("/api/{what}"), Some(revision), "{}")
    }

    #[test]
    fn the_frames_op_adds_the_missing_layouts_and_undo_takes_them_back() {
        let dir = tempfile::tempdir().unwrap();
        let (folder, _) = crate::ops::testing::paper_frames_project(dir.path());
        let file = folder.join(freemapper_print::project::FILE_NAME);
        crate::ops::testing::remove_layout(&file, "frame-a5-landscape");
        let before = std::fs::read_to_string(&file).unwrap();
        let run = start_on(folder, true, None);
        let revision = revision_of(&run);
        let (code, answer) = write(&run, "/api/op/add_frame_layouts", Some(&revision), "{}");
        assert_eq!(code, 200, "{answer}");
        let result = body_json(&answer)["result"].clone();
        assert_eq!(result["found"], 2);
        assert_eq!(result["added"][0]["id"], "frame-a5-landscape");
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("frame-a5-landscape")
        );
        let revision = body_json(&answer)["revision"].as_str().unwrap().to_owned();
        let (code, _) = undo_or_redo(&run, "undo", &revision);
        assert_eq!(code, 200);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
        let (code, _) = write(
            &run,
            "/api/op/add_frame_layouts",
            Some(&revision_of(&run)),
            "{\"x\":1}",
        );
        assert_eq!(code, 400, "unknown arguments are a form error");
        finish(run);
    }

    #[test]
    fn an_edit_is_undone_to_the_exact_bytes_and_redone() {
        let dir = crate::ops::testing::luebeck_copy();
        let file = dir.path().join("freemapper-print.toml");
        let original = std::fs::read(&file).unwrap();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let revision = op(&run, "set_layout", r#"{"id":"a4-4000","margin_mm":11.0}"#);
        let edited = std::fs::read(&file).unwrap();
        assert_ne!(edited, original);
        // Comments survive the edit.
        let text = String::from_utf8(edited.clone()).unwrap();
        assert!(text.contains("margin_mm = 11"), "{text}");
        assert_eq!(
            text.lines().filter(|l| l.starts_with('#')).count(),
            String::from_utf8(original.clone())
                .unwrap()
                .lines()
                .filter(|l| l.starts_with('#'))
                .count()
        );
        let (code, answer) = undo_or_redo(&run, "undo", &revision);
        assert_eq!(code, 200, "{answer}");
        let flags = body_json(&answer);
        assert_eq!(
            (flags["can_undo"].as_bool(), flags["can_redo"].as_bool()),
            (Some(false), Some(true))
        );
        assert_eq!(std::fs::read(&file).unwrap(), original);
        let reverted = flags["revision"].as_str().unwrap().to_owned();
        let (code, answer) = undo_or_redo(&run, "redo", &reverted);
        assert_eq!(code, 200, "{answer}");
        assert_eq!(std::fs::read(&file).unwrap(), edited);
        // Nothing left to redo.
        let again = body_json(&answer)["revision"].as_str().unwrap().to_owned();
        assert_eq!(undo_or_redo(&run, "redo", &again).0, 422);
        finish(run);
    }

    #[test]
    fn a_new_edit_clears_redo() {
        let dir = crate::ops::testing::luebeck_copy();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let revision = op(&run, "set_layout", r#"{"id":"a4-4000","margin_mm":11.0}"#);
        let (_, answer) = undo_or_redo(&run, "undo", &revision);
        assert_eq!(body_json(&answer)["can_redo"], true);
        op(&run, "set_layout", r#"{"id":"a4-4000","margin_mm":12.0}"#);
        let (_, answer) = get(&run, "/api/revision");
        let flags = body_json(&answer);
        assert_eq!(
            (flags["can_undo"].as_bool(), flags["can_redo"].as_bool()),
            (Some(true), Some(false))
        );
        finish(run);
    }

    #[test]
    fn a_stale_revision_is_409_and_leaves_the_file_alone() {
        let dir = crate::ops::testing::luebeck_copy();
        let file = dir.path().join("freemapper-print.toml");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let old = revision_of(&run);
        op(&run, "set_layout", r#"{"id":"a4-4000","margin_mm":11.0}"#);
        let bytes = std::fs::read(&file).unwrap();
        let (code, answer) = write(
            &run,
            "/api/op/set_layout",
            Some(&old),
            r#"{"id":"a4-4000","margin_mm":13.0}"#,
        );
        assert_eq!(code, 409);
        let body = body_json(&answer);
        assert_eq!(body["revision"], revision_of(&run));
        assert!(body["error"].as_str().unwrap().contains("changed"));
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        // Undo with the old revision is stale too.
        assert_eq!(undo_or_redo(&run, "undo", &old).0, 409);
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        finish(run);
    }

    #[test]
    fn writes_need_the_header_a_known_op_and_a_fitting_form() {
        let dir = crate::ops::testing::luebeck_copy();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let revision = revision_of(&run);
        assert_eq!(
            write(&run, "/api/op/set_layout", None, r#"{"id":"a4-4000"}"#).0,
            400
        );
        assert_eq!(write(&run, "/api/undo", None, "{}").0, 400);
        assert_eq!(write(&run, "/api/op/nope", Some(&revision), "{}").0, 404);
        assert_eq!(
            write(
                &run,
                "/api/op/set_layout",
                Some(&revision),
                r#"{"id":"a4-4000","bogus":1}"#
            )
            .0,
            400
        );
        assert_eq!(
            write(&run, "/api/op/set_layout", Some(&revision), "nonsense").0,
            400
        );
        // A refused change: 422 with a sentence, file unchanged.
        let (code, answer) = write(
            &run,
            "/api/op/set_layout",
            Some(&revision),
            r#"{"id":"a4-4000","page_mm":[5,700]}"#,
        );
        assert_eq!(code, 422, "{answer}");
        assert_eq!(revision_of(&run), revision);
        let (code, answer) = write(
            &run,
            "/api/op/set_element",
            Some(&revision),
            r#"{"layout":"a4-4000","id":"x","kind":"logo","anchor":{"to":"page","corner":"top_left"},"file":"/etc/passwd"}"#,
        );
        assert_eq!(code, 422, "{answer}");
        assert!(!answer.contains("/etc/"), "{answer}");
        finish(run);
    }

    #[test]
    fn undo_refuses_when_the_file_changed_outside() {
        let dir = crate::ops::testing::luebeck_copy();
        let file = dir.path().join("freemapper-print.toml");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let revision = op(&run, "set_layout", r#"{"id":"a4-4000","margin_mm":11.0}"#);
        let mut text = std::fs::read_to_string(&file).unwrap();
        text.push_str("\n# edited elsewhere\n");
        std::fs::write(&file, &text).unwrap();
        let (code, answer) = undo_or_redo(&run, "undo", &revision);
        assert_eq!(code, 422);
        assert!(answer.contains("outside the editor"), "{answer}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        finish(run);
    }

    #[test]
    fn a_layout_form_sets_and_clears_the_free_page() {
        let dir = crate::ops::testing::luebeck_copy();
        let file = dir.path().join("freemapper-print.toml");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        op(
            &run,
            "set_layout",
            r#"{"id":"a4-4000","page_mm":[500.0,700.0]}"#,
        );
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("page_mm = [500.0, 700.0]")
        );
        op(&run, "set_layout", r#"{"id":"a4-4000","page_mm":null}"#);
        assert!(!std::fs::read_to_string(&file).unwrap().contains("page_mm"));
        // Paper, orientation, scale, margin, border, north lines by their form values.
        op(
            &run,
            "set_layout",
            r#"{"id":"a4-4000","paper":"A3","orientation":"landscape","print_scale":5000,"margin_mm":9.0,"border_mm":0.3,"north_lines":"never"}"#,
        );
        let text = std::fs::read_to_string(&file).unwrap();
        for needle in ["\"A3\"", "landscape", "print_scale = 5000", "never"] {
            assert!(text.contains(needle), "{needle}: {text}");
        }
        finish(run);
    }

    #[test]
    fn a_layout_form_sets_and_clears_the_training_view() {
        let dir = crate::ops::testing::luebeck_copy();
        let file = dir.path().join("freemapper-print.toml");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        op(
            &run,
            "set_layout",
            r#"{"id":"a4-4000","view":["no-paths","no:101"]}"#,
        );
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains(r#"view = ["no-paths", "no:101"]"#), "{text}");
        // A word the view grammar does not know is refused and leaves the file alone.
        let revision = revision_of(&run);
        let (code, answer) = write(
            &run,
            "/api/op/set_layout",
            Some(&revision),
            r#"{"id":"a4-4000","view":["bogus"]}"#,
        );
        assert_ne!(code, 200, "{answer}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        op(&run, "set_layout", r#"{"id":"a4-4000","view":[]}"#);
        assert!(!std::fs::read_to_string(&file).unwrap().contains("view"));
        finish(run);
    }

    #[test]
    fn moving_an_element_shifts_its_offset_for_every_corner_and_both_anchors() {
        use freemapper_print::project::{Anchor, AnchorTarget, Corner};
        let dir = crate::ops::testing::luebeck_copy();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let corners = [
            ("top_left", Corner::TopLeft),
            ("top_right", Corner::TopRight),
            ("bottom_left", Corner::BottomLeft),
            ("bottom_right", Corner::BottomRight),
        ];
        let rect = |id: &str| -> Vec<f64> {
            let (_, answer) = get(&run, "/api/preview?layout=a4-4000");
            body_json(&answer)["elements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["id"] == id)
                .unwrap_or_else(|| panic!("no {id}"))["rect_mm"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect()
        };
        for to in ["page", "map_frame"] {
            for (name, corner) in corners {
                let id = format!("m-{to}-{name}");
                op(
                    &run,
                    "set_element",
                    &format!(
                        r#"{{"layout":"a4-4000","id":"{id}","kind":"text","lines":["x"],"anchor":{{"to":"{to}","corner":"{name}","offset_mm":[20.0,30.0]}}}}"#
                    ),
                );
                let before = rect(&id);
                op(
                    &run,
                    "move_element",
                    &format!(r#"{{"layout":"a4-4000","id":"{id}","dx_mm":3.0,"dy_mm":2.0}}"#),
                );
                // The page's shift is the sheet's shift, whichever corner the element hangs from.
                let after = rect(&id);
                for i in 0..4 {
                    let want = if i % 2 == 0 { 3.0 } else { 2.0 };
                    assert!(
                        (after[i] - before[i] - want).abs() < 1e-6,
                        "{id}: {before:?} {after:?}"
                    );
                }
                let loaded =
                    crate::ops::load_project(&dir.path().join("freemapper-print.toml")).unwrap();
                let layout = loaded
                    .project
                    .layouts
                    .iter()
                    .find(|l| l.id == "a4-4000")
                    .unwrap();
                let anchor: Anchor = layout.elements.iter().find(|e| e.id == id).unwrap().anchor;
                let right = matches!(corner, Corner::TopRight | Corner::BottomRight);
                let bottom = matches!(corner, Corner::BottomLeft | Corner::BottomRight);
                assert_eq!(
                    anchor.to,
                    if to == "page" {
                        AnchorTarget::Page
                    } else {
                        AnchorTarget::MapFrame
                    }
                );
                assert_eq!(
                    anchor.offset_mm,
                    [
                        if right { 17.0 } else { 23.0 },
                        if bottom { 28.0 } else { 32.0 }
                    ],
                    "{id}"
                );
            }
        }
        // A shared element moves as a shared one; an unknown id is refused.
        let revision = revision_of(&run);
        let (code, _) = write(
            &run,
            "/api/op/move_element",
            Some(&revision),
            r#"{"layout":"a4-4000","id":"nothing","dx_mm":1,"dy_mm":1}"#,
        );
        assert_eq!(code, 422);
        finish(run);
    }

    #[test]
    fn an_edit_after_an_outside_change_keeps_that_change_through_both_undos() {
        let dir = crate::ops::testing::luebeck_copy();
        let file = dir.path().join("freemapper-print.toml");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        op(&run, "set_layout", r#"{"id":"a4-4000","margin_mm":11.0}"#);
        let mut outside = std::fs::read_to_string(&file).unwrap();
        outside.push_str("\n# outside change\n");
        std::fs::write(&file, &outside).unwrap();
        // The page reloads (reads the new revision) and edits again.
        op(&run, "set_layout", r#"{"id":"a4-4000","margin_mm":12.0}"#);
        let codes: Vec<u16> = (0..2)
            .map(|_| undo_or_redo(&run, "undo", &revision_of(&run)).0)
            .collect();
        // The second undo has nothing left: the older snapshot is gone, not written over the change.
        assert_eq!(codes, vec![200, 422]);
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("# outside change")
        );
        finish(run);
    }

    #[test]
    fn logo_paths_outside_the_project_folder_are_refused() {
        let dir = crate::ops::testing::luebeck_copy();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let revision = revision_of(&run);
        for file in ["../x.png", "a/../../x.png", "/abs/x.png"] {
            let body = format!(
                r#"{{"layout":"a4-4000","id":"l","kind":"logo","anchor":{{"to":"page","corner":"top_left"}},"file":{},"width_mm":20}}"#,
                serde_json::json!(file)
            );
            let (code, answer) = write(&run, "/api/op/set_element", Some(&revision), &body);
            assert_eq!(code, 422, "{file}: {answer}");
        }
        assert_eq!(revision_of(&run), revision);
        finish(run);
    }

    #[test]
    fn undo_after_the_project_file_vanished_is_refused_and_nothing_is_recreated() {
        let dir = crate::ops::testing::luebeck_copy();
        let file = dir.path().join("freemapper-print.toml");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let revision = op(&run, "set_layout", r#"{"id":"a4-4000","margin_mm":11.0}"#);
        std::fs::remove_file(&file).unwrap();
        let (code, answer) = undo_or_redo(&run, "undo", &revision);
        assert_eq!(code, 422, "{answer}");
        assert!(!answer.contains(dir.path().to_str().unwrap()), "{answer}");
        assert!(!file.exists());
        finish(run);
    }

    #[test]
    fn two_writes_with_one_revision_give_one_200_and_one_409() {
        let dir = crate::ops::testing::luebeck_copy();
        let run = Arc::new(start_on(dir.path().to_path_buf(), true, Some("en")));
        let revision = revision_of(&run);
        let threads: Vec<_> = [11.0, 12.0]
            .into_iter()
            .map(|margin| {
                let (run, revision) = (Arc::clone(&run), revision.clone());
                std::thread::spawn(move || {
                    write(
                        &run,
                        "/api/op/set_layout",
                        Some(&revision),
                        &format!(r#"{{"id":"a4-4000","margin_mm":{margin}}}"#),
                    )
                    .0
                })
            })
            .collect();
        let mut codes: Vec<u16> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        codes.sort_unstable();
        assert_eq!(codes, vec![200, 409]);
        finish(Arc::try_unwrap(run).ok().unwrap());
    }

    #[test]
    fn a_project_without_courses_takes_edits_and_undo() {
        let dir = crate::ops::testing::luebeck_copy();
        let file = dir.path().join("freemapper-print.toml");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            !text.contains("courses ="),
            "the Luebeck layouts example has no course file"
        );
        let original = std::fs::read(&file).unwrap();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let revision = op(&run, "set_layout", r#"{"id":"a4-4000","margin_mm":11.0}"#);
        assert_eq!(undo_or_redo(&run, "undo", &revision).0, 200);
        assert_eq!(std::fs::read(&file).unwrap(), original);
        finish(run);
    }

    /// The project file of a folder, as text.
    fn project_text(dir: &std::path::Path) -> String {
        std::fs::read_to_string(dir.join("freemapper-print.toml")).unwrap()
    }

    fn english() -> Texts {
        Texts::new(&Lang::english())
    }

    /// The error sentence of a refused write (422).
    fn refused_with(run: &Running, name: &str, body: &str) -> String {
        let body = &signed(run, name, body);
        let revision = revision_of(run);
        let (code, answer) = write(run, &format!("/api/op/{name}"), Some(&revision), body);
        assert_eq!(code, 422, "{answer}");
        answer.split("\r\n\r\n").nth(1).unwrap().to_owned()
    }

    /// The Viktoriapark example with the number of control 34 put on its leg for the whole layout: a conflict
    /// with a proposal on the sheet of Training.
    fn conflicted_copy() -> tempfile::TempDir {
        let dir = crate::ops::testing::viktoriapark_copy();
        crate::ops::numbers::accept(&crate::ops::numbers::AcceptArgs {
            project: dir.path().to_path_buf(),
            course: "Training".into(),
            control: "34".into(),
            scope: crate::ops::numbers::AcceptScope::Layout,
            position: Some((0.0, 1.0)),
        })
        .unwrap();
        dir
    }

    #[test]
    fn a_window_mask_is_what_the_op_writes_and_an_id_is_never_replaced() {
        let by_page = crate::ops::testing::viktoriapark_copy();
        let by_op = crate::ops::testing::viktoriapark_copy();
        let run = start_on(by_page.path().to_path_buf(), true, Some("en"));
        let body = r#"{"course":"Training","controls":"34,35","radius":12.5,"radius_for":["35=20"],"gap":4,"no_start":true,"id":"w1","assign":true}"#;
        op(&run, "mask_window", body);
        crate::ops::masks::window(
            &crate::ops::masks::WindowArgs {
                project: by_op.path().to_path_buf(),
                course: "Training".into(),
                controls: Some("34,35".into()),
                radius_mm: Some(12.5),
                radius_for: vec!["35=20".into()],
                gap_mm: Some(4.0),
                no_start: true,
                no_finish: false,
                id: Some("w1".into()),
                assign: true,
            },
            &|r| crate::commands::masks::window_comment(&english(), r),
        )
        .unwrap();
        let text = project_text(by_page.path());
        assert_eq!(text, project_text(by_op.path()));
        assert!(text.contains("id = \"w1\""), "{text}");
        assert!(text.contains("at least 4 mm apart"), "{text}");
        // The same id again is refused with the sentence of the op, and the file stays as it is.
        let sentence = refused_with(&run, "mask_window", r#"{"course":"Training","id":"w1"}"#);
        assert!(sentence.contains("\"w1\" already"), "{sentence}");
        assert_eq!(project_text(by_page.path()), text);
        // Unknown keys and a missing course are a form error.
        let revision = revision_of(&run);
        let bad = write(
            &run,
            "/api/op/mask_window",
            Some(&revision),
            r#"{"controls":"1"}"#,
        );
        assert_eq!(bad.0, 400);
        finish(run);
    }

    #[test]
    fn a_corridor_from_a_typed_line_is_what_the_op_writes() {
        let by_page = crate::ops::testing::viktoriapark_copy();
        let by_op = crate::ops::testing::viktoriapark_copy();
        let run = start_on(by_page.path().to_path_buf(), true, Some("en"));
        let points = "10,-20;40,-25;70,-20";
        op(
            &run,
            "mask_corridor",
            &format!(r#"{{"points":"{points}","width":9,"course":"Training","assign":true}}"#),
        );
        crate::ops::masks::corridor(
            &crate::ops::masks::CorridorArgs {
                project: by_op.path().to_path_buf(),
                points: points.into(),
                width_mm: Some(9.0),
                id: None,
                assign: true,
                course: Some("Training".into()),
            },
            &|r| crate::commands::masks::corridor_comment(&english(), r),
        )
        .unwrap();
        assert_eq!(project_text(by_page.path()), project_text(by_op.path()));
        // The line needs two sources at most: text or a drawing, and assign needs a course.
        let revision = revision_of(&run);
        let both = write(
            &run,
            "/api/op/mask_corridor",
            Some(&revision),
            r#"{"points":"1,1;2,2","page_points_mm":[[1,1],[2,2]]}"#,
        );
        assert_eq!(both.0, 400);
        let sentence = refused_with(
            &run,
            "mask_corridor",
            r#"{"points":"1,1;2,2","assign":true}"#,
        );
        assert!(sentence.contains("assign needs a course"), "{sentence}");
        finish(run);
    }

    #[test]
    fn a_drawn_corridor_lies_where_the_pointer_was() {
        use super::super::preview::draw;
        let dir = crate::ops::testing::viktoriapark_copy();
        // The page point of the control "34" turns into the map point the window around it is centred on.
        let drawn = draw(dir.path(), Some(&whole("Training")), None).unwrap();
        let at = drawn
            .report
            .numbers
            .iter()
            .position(|(code, _)| code == "34")
            .unwrap();
        let centre = drawn.report.number_anchors[at].centre;
        let loaded = crate::ops::load_project(dir.path()).unwrap();
        let map = crate::ops::read_map(&loaded.map_path()).unwrap();
        let courses = crate::ops::read_courses(&loaded, &map).unwrap().unwrap();
        let course = &courses.event.courses[0];
        let (_, windows) = freemapper_print::mask_build::windows(
            "t",
            course,
            &courses.event,
            &freemapper_print::mask_build::WindowOptions {
                selection: freemapper_print::mask_build::Selection::Codes(vec!["34".into()]),
                start: false,
                finish: false,
                radius_mm: 10.0,
                per_control: Default::default(),
                gap_mm: freemapper_print::mask_build::DEFAULT_GAP_MM,
                map_mm_per_print_mm: 1.0,
            },
            None,
        )
        .unwrap();
        let wanted = windows[0].centre;
        let got = drawn.map_mm(centre.0, centre.1);
        assert!(
            (got[0] - wanted[0]).abs() < 0.01 && (got[1] - wanted[1]).abs() < 0.01,
            "{got:?} against {wanted:?}"
        );
        // Through the route: a corridor drawn on the sheet is the op with those map points.
        let by_op = crate::ops::testing::viktoriapark_copy();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let drawn_points = [[centre.0, centre.1], [centre.0 + 20.0, centre.1 - 5.0]];
        let body = format!(
            r#"{{"page_points_mm":[[{},{}],[{},{}]],"course":"Training","width":8,
                "drawn_on":{{"course":"Training","layout":"{}","sources":"{}"}}}}"#,
            drawn_points[0][0],
            drawn_points[0][1],
            drawn_points[1][0],
            drawn_points[1][1],
            drawn.sheet.layout,
            sources_of(&run)
        );
        op(&run, "mask_corridor", &body);
        let map_points: Vec<String> = drawn_points
            .iter()
            .map(|p| {
                let [x, y] = drawn.map_mm(p[0], p[1]);
                format!("{x},{y}")
            })
            .collect();
        crate::ops::masks::corridor(
            &crate::ops::masks::CorridorArgs {
                project: by_op.path().to_path_buf(),
                points: map_points.join(";"),
                width_mm: Some(8.0),
                id: None,
                assign: false,
                course: Some("Training".into()),
            },
            &|r| crate::commands::masks::corridor_comment(&english(), r),
        )
        .unwrap();
        assert_eq!(project_text(dir.path()), project_text(by_op.path()));
        finish(run);
    }

    /// A control whose number is in conflict on the sheet of Training, and the preview's list of such conflicts.
    #[test]
    fn the_preview_lists_the_numbers_in_conflict_and_their_centres() {
        let dir = conflicted_copy();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let (code, answer) = get(&run, "/api/preview?course=Training");
        assert_eq!(code, 200);
        let preview = body_json(&answer);
        assert!(
            preview["numbers"].as_array().unwrap().len() > 3,
            "{preview}"
        );
        let conflicts = preview["conflicts"].as_array().unwrap();
        assert!(
            !conflicts.is_empty(),
            "the example has a number in conflict"
        );
        let first = &conflicts[0];
        assert_eq!(first["course"], "Training");
        assert!(
            first["message"]
                .as_str()
                .unwrap()
                .contains(first["control"].as_str().unwrap())
        );
        finish(run);
    }

    /// The key of the sheet of a course that prints whole.
    fn whole(course: &str) -> crate::ops::SheetKey {
        crate::ops::SheetKey {
            course: course.to_owned(),
            code: None,
            part: None,
            twin: 0,
        }
    }

    /// The preview's description of the sheet of `course`.
    fn description_of(run: &Running, course: &str) -> serde_json::Value {
        let (code, answer) = get(run, &format!("/api/preview?course={course}"));
        assert_eq!(code, 200, "{answer}");
        body_json(&answer)["description"].clone()
    }

    fn rect_of(description: &serde_json::Value) -> Vec<f64> {
        description["rect_mm"]
            .as_array()
            .unwrap_or_else(|| panic!("no box: {description}"))
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect()
    }

    fn assert_shifted(before: &[f64], after: &[f64], dx: f64, dy: f64) {
        for i in 0..4 {
            let want = if i % 2 == 0 { dx } else { dy };
            assert!(
                (after[i] - before[i] - want).abs() < 2e-3,
                "{before:?} {after:?} by {dx}, {dy}"
            );
        }
    }

    fn rows(dir: &std::path::Path) -> Vec<freemapper_print::project::DescriptionPlacement> {
        freemapper_print::project::load(&dir.join("freemapper-print.toml"))
            .unwrap()
            .project
            .description_placements
    }

    fn element_anchor(dir: &std::path::Path, layout: &str) -> freemapper_print::project::Anchor {
        freemapper_print::project::load(&dir.join("freemapper-print.toml"))
            .unwrap()
            .project
            .layouts
            .iter()
            .find(|l| l.id == layout)
            .unwrap()
            .elements
            .iter()
            .find(|e| e.id == "descriptions")
            .unwrap()
            .anchor
    }

    #[test]
    fn moving_the_description_on_a_course_sheet_writes_only_that_courses_row() {
        use freemapper_print::project::{AnchorTarget, DescriptionAt};
        let dir = crate::ops::testing::luebeck_courses_copy();
        let file = dir.path().join("freemapper-print.toml");
        let original = std::fs::read(&file).unwrap();
        let elements = (
            element_anchor(dir.path(), "a4-4000"),
            element_anchor(dir.path(), "a3-3000"),
        );
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        // Without a row the layout's element puts the box; the preview says so.
        let a = description_of(&run, "A");
        assert!(a["row"].is_null() && a["fallback"] == false, "{a}");
        assert_eq!(
            (&a["id"], &a["layout"], &a["own_layout"]),
            (
                &serde_json::json!("descriptions"),
                &serde_json::json!("a4-4000"),
                &serde_json::json!(true)
            )
        );
        assert!(a["min_cell_mm"].as_f64().unwrap() >= 4.0);
        let (a0, b0) = (rect_of(&a), rect_of(&description_of(&run, "B")));
        op(
            &run,
            "set_description_placement",
            r#"{"course":"A","dx_mm":-3.0,"dy_mm":2.5}"#,
        );
        let first = std::fs::read(&file).unwrap();
        let a1 = rect_of(&description_of(&run, "A"));
        assert_shifted(&a0, &a1, -3.0, 2.5);
        let written = rows(dir.path());
        assert_eq!(written.len(), 1, "{written:?}");
        assert_eq!(written[0].course, "A");
        let DescriptionAt::Fixed(anchor) = written[0].at else {
            panic!("{written:?}")
        };
        assert_eq!(anchor.to, AnchorTarget::Page);
        // The layout's element and the other course stay as they were.
        assert_eq!(
            (
                element_anchor(dir.path(), "a4-4000"),
                element_anchor(dir.path(), "a3-3000")
            ),
            elements
        );
        assert_eq!(rect_of(&description_of(&run, "B")), b0);
        // A second move (an arrow key) is a second step for undo.
        op(
            &run,
            "set_description_placement",
            r#"{"course":"A","dx_mm":0.5,"dy_mm":0.0}"#,
        );
        assert_shifted(&a1, &rect_of(&description_of(&run, "A")), 0.5, 0.0);
        let (code, _) = undo_or_redo(&run, "undo", &revision_of(&run));
        assert_eq!(code, 200);
        assert_eq!(std::fs::read(&file).unwrap(), first);
        let (code, _) = undo_or_redo(&run, "undo", &revision_of(&run));
        assert_eq!(code, 200);
        assert_eq!(std::fs::read(&file).unwrap(), original);
        finish(run);
    }

    #[test]
    fn moving_an_automatic_description_keeps_its_cell_size() {
        let dir = crate::ops::testing::luebeck_courses_copy();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        op(
            &run,
            "set_description_placement",
            r#"{"course":"B","at":"auto"}"#,
        );
        let auto = description_of(&run, "B");
        assert_eq!(auto["row"]["at"], "auto", "{auto}");
        assert_eq!(
            auto["fallback"], false,
            "the example has a free spot: {auto}"
        );
        let cell = auto["cell_mm"].as_f64().unwrap();
        op(
            &run,
            "set_description_placement",
            r#"{"course":"B","dx_mm":1.0,"dy_mm":-1.5}"#,
        );
        let fixed = description_of(&run, "B");
        assert!(fixed["row"]["at"].is_object(), "{fixed}");
        assert_shifted(&rect_of(&auto), &rect_of(&fixed), 1.0, -1.5);
        assert_eq!(rows(dir.path())[0].cell_mm, Some(cell));
        finish(run);
    }

    #[test]
    fn moving_an_automatic_box_under_the_minimum_writes_no_cell_size() {
        // The element asks for 4.5 mm cells, the project for at least 5: the automatic prints 4.5 mm, and the move
        // pins it without a `cell_mm` (a row's own size under the minimum would not load). The box keeps its size.
        let dir = crate::ops::testing::luebeck_courses_copy();
        let file = dir.path().join("freemapper-print.toml");
        let text = std::fs::read_to_string(&file).unwrap();
        // Course B prints on a4-4000, whose element has `cell_mm = 5.0`.
        assert!(text.contains("cell_mm = 5.0\n") && text.contains("[print]\n"));
        let text = text
            .replacen("cell_mm = 5.0\n", "cell_mm = 4.5\n", 1)
            .replacen("[print]\n", "[print]\nmin_cell_mm = 5.0\n", 1);
        std::fs::write(&file, text).unwrap();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        op(
            &run,
            "set_description_placement",
            r#"{"course":"B","at":"auto"}"#,
        );
        let auto = description_of(&run, "B");
        assert_eq!(auto["cell_mm"], 4.5, "{auto}");
        assert_eq!(auto["fallback"], false, "{auto}");
        op(
            &run,
            "set_description_placement",
            r#"{"course":"B","dx_mm":1.0,"dy_mm":-1.5}"#,
        );
        let fixed = description_of(&run, "B");
        assert!(fixed["row"]["at"].is_object(), "{fixed}");
        assert_eq!(fixed["cell_mm"], 4.5, "{fixed}");
        assert_shifted(&rect_of(&auto), &rect_of(&fixed), 1.0, -1.5);
        assert_eq!(rows(dir.path())[0].cell_mm, None);
        finish(run);
    }

    #[test]
    fn the_description_form_sets_position_fallback_and_cell_size() {
        use freemapper_print::project::{Corner, DescriptionAt, DescriptionFallback};
        let dir = crate::ops::testing::luebeck_courses_copy();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        op(
            &run,
            "set_description_placement",
            r#"{"course":"C","at":{"to":"page","corner":"bottom_left","offset_mm":[12.0,14.0]}}"#,
        );
        op(
            &run,
            "set_description_placement",
            r#"{"course":"C","fallback":"back","cell_mm":5.5}"#,
        );
        let row = rows(dir.path()).remove(0);
        let DescriptionAt::Fixed(anchor) = row.at else {
            panic!("{row:?}")
        };
        assert_eq!(
            (anchor.corner, anchor.offset_mm),
            (Corner::BottomLeft, [12.0, 14.0])
        );
        assert_eq!(
            (row.fallback, row.cell_mm),
            (DescriptionFallback::Back, Some(5.5))
        );
        // Back to automatic keeps the rest of the row.
        op(
            &run,
            "set_description_placement",
            r#"{"course":"C","at":"auto"}"#,
        );
        let row = rows(dir.path()).remove(0);
        assert_eq!(
            (row.at, row.fallback, row.cell_mm),
            (DescriptionAt::Auto, DescriptionFallback::Back, Some(5.5))
        );
        let c = description_of(&run, "C");
        assert!(c["notes"].is_array(), "{c}");
        // A move past the page edge stops at the edge.
        op(
            &run,
            "set_description_placement",
            r#"{"course":"C","dx_mm":-5000.0,"dy_mm":-5000.0}"#,
        );
        let corner = rect_of(&description_of(&run, "C"));
        assert!(
            corner[0].abs() < 2e-3 && corner[1].abs() < 2e-3,
            "{corner:?}"
        );
        // A layout sheet has no description of a course.
        let (_, answer) = get(&run, "/api/preview?layout=a4-4000");
        assert!(body_json(&answer)["description"].is_null());
        finish(run);
    }

    #[test]
    fn the_description_op_refuses_an_unknown_course_and_a_form_that_does_not_fit() {
        let dir = crate::ops::testing::luebeck_courses_copy();
        let file = dir.path().join("freemapper-print.toml");
        let before = std::fs::read(&file).unwrap();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let revision = revision_of(&run);
        for body in [
            r#"{"course":"Nope","dx_mm":1.0,"dy_mm":1.0}"#,
            r#"{"course":"Nope","at":"auto"}"#,
            r#"{"course":"A","cell_mm":3.0}"#,
        ] {
            let (code, answer) = write(
                &run,
                "/api/op/set_description_placement",
                Some(&revision),
                &signed(&run, "set_description_placement", body),
            );
            assert_eq!(code, 422, "{body}: {answer}");
        }
        for body in [
            r#"{"course":"A","dx_mm":1.0}"#,
            r#"{"course":"A","dx_mm":1.0,"dy_mm":1.0,"at":"auto"}"#,
            r#"{"course":"A","dx_mm":1e5,"dy_mm":1.0}"#,
            r#"{"course":"A","at":"middle"}"#,
            r#"{"course":"A","bogus":1}"#,
            r#"{"course":"A"}"#,
        ] {
            let (code, answer) = write(
                &run,
                "/api/op/set_description_placement",
                Some(&revision),
                &signed(&run, "set_description_placement", body),
            );
            assert_eq!(code, 400, "{body}: {answer}");
        }
        assert_eq!(std::fs::read(&file).unwrap(), before);
        finish(run);
    }

    /// The Viktoriapark example without its `control_descriptions` element.
    fn viktoriapark_without_box() -> tempfile::TempDir {
        let dir = crate::ops::testing::viktoriapark_copy();
        let file = dir.path().join("freemapper-print.toml");
        let text = std::fs::read_to_string(&file).unwrap();
        let cut = text.find("[[layouts.elements]]").unwrap();
        let end = cut + text[cut..].find("[[assignments]]").unwrap();
        std::fs::write(&file, format!("{}{}", &text[..cut], &text[end..])).unwrap();
        dir
    }

    #[test]
    fn a_box_a_row_places_without_an_element_can_be_picked_and_moved() {
        let dir = viktoriapark_without_box();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        op(
            &run,
            "set_description_placement",
            r#"{"course":"Training","at":{"to":"page","corner":"top_left","offset_mm":[20.0,20.0]}}"#,
        );
        let (_, answer) = get(&run, "/api/preview?course=Training");
        let preview = body_json(&answer);
        let description = &preview["description"];
        assert_eq!(description["id"], "descriptions", "{description}");
        // The box is listed as a description box, not as a nameless element.
        let listed = preview["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == "descriptions")
            .expect("the box is on the sheet")
            .clone();
        assert_eq!(listed["kind"], "control_descriptions");
        let before = rect_of(description);
        let (x, y) = ((before[0] + before[2]) / 2.0, (before[1] + before[3]) / 2.0);
        let (code, answer) = post_json(
            &run,
            "/api/hit",
            &format!(r#"{{"course":"Training","x_mm":{x},"y_mm":{y}}}"#),
        );
        assert_eq!(code, 200, "{answer}");
        let hit = body_json(&answer);
        assert_eq!(
            (&hit["kind"], &hit["id"]),
            (
                &serde_json::json!("element"),
                &serde_json::json!("descriptions")
            )
        );
        op(
            &run,
            "set_description_placement",
            r#"{"course":"Training","layout":"a4-4000","dx_mm":5.0,"dy_mm":0.5}"#,
        );
        assert_shifted(
            &before,
            &rect_of(&description_of(&run, "Training")),
            5.0,
            0.5,
        );
        finish(run);
    }

    #[test]
    fn the_description_moves_only_on_the_courses_own_layout() {
        let dir = crate::ops::testing::luebeck_courses_copy();
        let file = dir.path().join("freemapper-print.toml");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        // Course A shown on the other layout: the preview says so and a move is refused.
        let (_, answer) = get(&run, "/api/preview?course=A&layout=a3-3000");
        let other = &body_json(&answer)["description"];
        assert_eq!(
            (&other["own_layout"], &other["layout"]),
            (&serde_json::json!(false), &serde_json::json!("a4-4000"))
        );
        let before = std::fs::read(&file).unwrap();
        let answer = refused_with(
            &run,
            "set_description_placement",
            r#"{"course":"A","layout":"a3-3000","dx_mm":1.0,"dy_mm":1.0}"#,
        );
        assert!(answer.contains("own layout"), "{answer}");
        assert_eq!(std::fs::read(&file).unwrap(), before);
        // On its own layout, named or not, the move is made.
        op(
            &run,
            "set_description_placement",
            r#"{"course":"A","layout":"a4-4000","dx_mm":1.0,"dy_mm":1.0}"#,
        );
        assert_eq!(rows(dir.path()).len(), 1);
        finish(run);
    }

    #[test]
    fn a_move_on_a_sheet_without_a_description_box_is_refused() {
        // Without a `control_descriptions` element and without a row the course sheet has no box to move.
        let dir = viktoriapark_without_box();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        assert!(description_of(&run, "Training")["rect_mm"].is_null());
        let answer = refused_with(
            &run,
            "set_description_placement",
            r#"{"course":"Training","dx_mm":1.0,"dy_mm":1.0}"#,
        );
        assert!(answer.contains("Training"), "{answer}");
        finish(run);
    }

    /// The anchor of control 34 on the sheet of Training in the Viktoriapark example.
    fn anchor_of_34(dir: &std::path::Path) -> freemapper_print::numbers::NumberAnchor {
        let drawn = super::super::preview::draw(dir, Some(&whole("Training")), None).unwrap();
        let at = drawn
            .report
            .numbers
            .iter()
            .position(|(code, _)| code == "34")
            .unwrap();
        drawn.report.number_anchors[at]
    }

    fn numbers_body(scope: &str, x: f64, y: f64) -> String {
        // The drop puts the centre of the number's box on the pointer; where the person grabbed the number does
        // not matter.
        format!(
            r#"{{"course":"Training","control":"34","scope":"{scope}","to_page_mm":[{x},{y}]}}"#
        )
    }

    fn stored_numbers(dir: &std::path::Path) -> Vec<freemapper_print::project::NumberCorrection> {
        freemapper_print::project::load(&dir.join("freemapper-print.toml"))
            .unwrap()
            .project
            .numbers
    }

    #[test]
    fn a_number_dropped_due_east_stores_direction_0_and_the_gap_for_the_sheet() {
        let dir = crate::ops::testing::viktoriapark_copy();
        let a = anchor_of_34(dir.path());
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        // A clearance of 1.0 mm to the circle line, in print mm (the symbol factor `unit` turns it into page mm).
        let (x, y) = (a.centre.0 + a.outer_r + a.unit + a.size.0 / 2.0, a.centre.1);
        let body = numbers_body("sheet", x, y);
        let revision = op(&run, "numbers_accept", &body);
        let stored = stored_numbers(dir.path());
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].control, "34");
        assert_eq!(stored[0].course.as_deref(), Some("Training"));
        assert_eq!((stored[0].direction, stored[0].gap_mm), (0.0, Some(1.0)));
        // A second correction for the same control and sheet is refused with the op's sentence.
        let sentence = refused_with(&run, "numbers_accept", &body);
        assert!(
            sentence.contains("a correction for control 34"),
            "{sentence}"
        );
        // Undo takes it back.
        assert_eq!(undo_or_redo(&run, "undo", &revision).0, 200);
        assert!(!project_text(dir.path()).contains("[[numbers]]"));
        finish(run);
    }

    #[test]
    fn a_number_dropped_due_north_stores_direction_90_for_the_layout() {
        let dir = crate::ops::testing::viktoriapark_copy();
        let a = anchor_of_34(dir.path());
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        // North is up on the page (y down) and 90 degrees, counter-clockwise from east.
        let (x, y) = (
            a.centre.0,
            a.centre.1 - (a.outer_r + 2.0 * a.unit + a.size.1 / 2.0),
        );
        op(&run, "numbers_accept", &numbers_body("layout_wide", x, y));
        let stored = stored_numbers(dir.path());
        assert!(stored[0].course.is_none() && stored[0].layout.is_some());
        assert_eq!((stored[0].direction, stored[0].gap_mm), (90.0, Some(2.0)));
        finish(run);
    }

    #[test]
    fn the_proposal_of_check_is_accepted_with_one_call() {
        let by_page = conflicted_copy();
        let by_op = conflicted_copy();
        let run = start_on(by_page.path().to_path_buf(), true, Some("en"));
        let (_, answer) = get(&run, "/api/preview?course=Training");
        let conflicts = body_json(&answer)["conflicts"].clone();
        let conflict = conflicts
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["searched"] == true)
            .expect("a conflict with a proposal");
        let control = conflict["control"].as_str().unwrap().to_owned();
        let revision = revision_of(&run);
        let (code, answer) = write(
            &run,
            "/api/op/numbers_accept",
            Some(&revision),
            &signed(
                &run,
                "numbers_accept",
                &format!(r#"{{"course":"Training","control":"{control}","scope":"sheet"}}"#),
            ),
        );
        assert_eq!(code, 200, "{answer}");
        assert_eq!(body_json(&answer)["result"]["proposed"], true);
        crate::ops::numbers::accept(&crate::ops::numbers::AcceptArgs {
            project: by_op.path().to_path_buf(),
            course: "Training".into(),
            control,
            scope: crate::ops::numbers::AcceptScope::Sheet,
            position: None,
        })
        .unwrap();
        assert_eq!(project_text(by_page.path()), project_text(by_op.path()));
        finish(run);
    }

    #[test]
    fn absurd_values_are_refused_and_the_file_stays() {
        let dir = crate::ops::testing::viktoriapark_copy();
        let a = anchor_of_34(dir.path());
        let before = project_text(dir.path());
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        for (name, body) in [
            // A drawn line far beyond any map.
            (
                "mask_corridor",
                format!(
                    r#"{{"page_points_mm":[[1e308,1e308],[-1e308,5]],"course":"Training",
                    "drawn_on":{{"course":"Training","sources":"{}"}}}}"#,
                    sources_of(&run)
                ),
            ),
            (
                "mask_window",
                r#"{"course":"Training","radius":0}"#.to_owned(),
            ),
            (
                "mask_window",
                r#"{"course":"Training","radius":101}"#.to_owned(),
            ),
            // A gap out of range, and one that leaves 45 and 58 too close.
            (
                "mask_window",
                r#"{"course":"Training","gap":0.5}"#.to_owned(),
            ),
            (
                "mask_window",
                r#"{"course":"Training","gap":12}"#.to_owned(),
            ),
            // Dropped on its own circle: the gap would be zero or negative.
            (
                "numbers_accept",
                numbers_body("sheet", a.centre.0, a.centre.1),
            ),
        ] {
            refused_with(&run, name, &body);
            assert_eq!(project_text(dir.path()), before, "{name}");
        }
        finish(run);
    }

    #[test]
    fn a_number_drop_on_a_sheet_without_that_number_is_refused() {
        let dir = crate::ops::testing::viktoriapark_copy();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let sentence = refused_with(
            &run,
            "numbers_accept",
            r#"{"course":"Training","control":"99","scope":"sheet","to_page_mm":[50,50]}"#,
        );
        assert!(sentence.contains("99"), "{sentence}");
        // A direction without a gap does not fit the op's form.
        let revision = revision_of(&run);
        let bad = write(
            &run,
            "/api/op/numbers_accept",
            Some(&revision),
            r#"{"course":"Training","control":"34","scope":"sheet","direction":10}"#,
        );
        assert_eq!(bad.0, 400);
        finish(run);
    }

    // ---- parts of a course and the key of a sheet ----

    /// The rows after layout `a4` of a parts project: its description element, then `rows`.
    fn with_box(rows: &str) -> String {
        format!(
            "[[layouts.elements]]\nid = \"descriptions\"\nkind = \"control_descriptions\"\n\
             anchor = {{ to = \"map_frame\", corner = \"top_right\", offset_mm = [2.0, 2.0] }}\n{rows}"
        )
    }

    /// A project with `luebeck-parts.ppen`, a description element and `rows`.
    fn parts_project(rows: &str) -> tempfile::TempDir {
        crate::ops::testing::variations_copy("luebeck-parts.ppen", false, &with_box(rows))
    }

    /// Two courses with forks, `Gabel` and one named like its variation A, which both print variation A.
    fn forks_with_one_name() -> tempfile::TempDir {
        use crate::ops::testing::{variations_copy, variations_row};
        let rows = [
            variations_row("Gabel", &["A"]),
            variations_row("Gabel A", &["CAB"]),
        ];
        let dir = variations_copy("luebeck-variations.ppen", false, &with_box(&rows.concat()));
        rename_course(dir.path(), "Schleife", "Gabel A");
        dir
    }

    fn rename_course(dir: &std::path::Path, from: &str, to: &str) {
        let file = dir.join("courses.ppen");
        let text = std::fs::read_to_string(&file).unwrap();
        let name = |n: &str| format!("<name>{n}</name>");
        assert!(text.contains(&name(from)));
        std::fs::write(&file, text.replace(&name(from), &name(to))).unwrap();
    }

    fn project_of(dir: &std::path::Path) -> freemapper_print::project::Project {
        freemapper_print::project::load(&dir.join("freemapper-print.toml"))
            .unwrap()
            .project
    }

    /// The courses `api/project` lists, by name and key.
    fn listed(run: &Running) -> Vec<(String, serde_json::Value)> {
        let (code, answer) = get(run, "/api/project");
        assert_eq!(code, 200, "{answer}");
        let body = body_json(&answer);
        let courses = body["courses"].as_array().unwrap().iter();
        courses
            .map(|c| (c["name"].as_str().unwrap().to_owned(), c["key"].clone()))
            .collect()
    }

    fn preview_of(run: &Running, query: &str) -> serde_json::Value {
        let (code, answer) = get(run, &format!("/api/preview?{query}"));
        assert_eq!(code, 200, "{query}: {answer}");
        body_json(&answer)
    }

    #[test]
    fn the_parts_are_listed_like_courses_each_with_a_key_of_its_own() {
        use serde_json::json;
        let rows = crate::ops::testing::variations_row("Gabel", &["A"]);
        let dir = parts_project(&rows);
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let listed = listed(&run);
        let names: Vec<_> = listed.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names[..4], ["Wechsel-1", "Wechsel-2", "Wende-1", "Wende-2"]);
        assert_eq!(listed[3].1, json!({ "course": "Wende", "part": 2 }));
        // Part 2 of `Wechsel` and the course `Wechsel-2` share a name, not a key.
        assert_eq!(listed[1].1, json!({ "course": "Wechsel", "part": 2 }));
        let last = listed.last().unwrap();
        assert_eq!(last.0, "Wechsel-2");
        assert_eq!(last.1, json!({ "course": "Wechsel-2" }));
        let fork = listed.iter().find(|(name, _)| name == "Gabel A-2").unwrap();
        assert_eq!(fork.1, json!({ "course": "Gabel", "code": "A", "part": 2 }));
        finish(run);
    }

    #[test]
    fn the_preview_shows_the_sheet_of_its_key_whatever_else_has_the_name() {
        use serde_json::json;
        let dir = parts_project("");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let part = preview_of(&run, "course=Wechsel&part=2");
        let real = preview_of(&run, "course=Wechsel-2");
        assert_eq!(
            (&part["course"], &real["course"]),
            (&json!("Wechsel-2"), &json!("Wechsel-2"))
        );
        assert_eq!(part["sheet"], json!({ "course": "Wechsel", "part": 2 }));
        assert_eq!(real["sheet"], json!({ "course": "Wechsel-2" }));
        assert_ne!(part["svg"], real["svg"]);
        // A click is resolved on the same sheet: a number of the part is no number of the course.
        let hit = |key: &str, at: &serde_json::Value| {
            let body = format!(r#"{{{key},"x_mm":{},"y_mm":{}}}"#, at[0], at[1]);
            let (code, answer) = post_json(&run, "/api/hit", &body);
            assert_eq!(code, 200, "{answer}");
            body_json(&answer)
        };
        let numbers = part["numbers"].as_array().unwrap();
        assert!(numbers.iter().any(|n| {
            let part = hit(r#""course":"Wechsel","part":2"#, &n["centre_mm"]);
            part == json!({ "kind": "number", "id": n["control"] })
                && part != hit(r#""course":"Wechsel-2""#, &n["centre_mm"])
        }));
        finish(run);

        let dir = forks_with_one_name();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let shown = preview_of(&run, "course=Gabel&code=A");
        assert_eq!(shown["course"], "Gabel A");
        assert_eq!(shown["sheet"], json!({ "course": "Gabel", "code": "A" }));
        let other = preview_of(&run, "course=Gabel+A&code=CAB");
        assert_eq!(other["course"], "Gabel A CAB");
        finish(run);
    }

    #[test]
    fn a_key_without_a_sheet_is_refused_and_writes_nothing() {
        let dir = parts_project("");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let file = dir.path().join("freemapper-print.toml");
        let before = std::fs::read(&file).unwrap();
        // A course in parts has no sheet of its own; the others name nothing at all.
        for query in [
            "course=Wende",
            "course=Wende-2",
            "course=Wende&part=3",
            "course=Wende&part=0",
            "course=Wende&part=2&code=A",
            "course=Wende&part=2&twin=1",
            "course=Gabel&code=Z",
        ] {
            let (code, answer) = get(&run, &format!("/api/preview?{query}"));
            assert_eq!(code, 422, "{query}: {answer}");
        }
        for query in [
            "part=2",
            "code=A",
            "course=Wende&part=x",
            "course=Wende&part=-1",
        ] {
            let (code, answer) = get(&run, &format!("/api/preview?{query}"));
            assert_eq!(code, 400, "{query}: {answer}");
        }
        let out = tempfile::tempdir().unwrap();
        for sheet in [r#"{"course":"Wende"}"#, r#"{"course":"Wende","part":9}"#] {
            let body = export_body(out.path(), &format!(r#","sheets":[{sheet}]"#));
            let (code, answer) = post_json(&run, "/api/export", &body);
            assert_eq!(code, 422, "{answer}");
        }
        for rest in [
            r#","sheets":[{"part":1}]"#,
            r#","sheets":["Wende-1"]"#,
            r#","sheets":[{"course":"Wende","part":1,"name":"x"}]"#,
            r#","courses":["Wende-1"]"#,
        ] {
            let (code, answer) = post_json(&run, "/api/export", &export_body(out.path(), rest));
            assert_eq!(code, 400, "{rest}: {answer}");
        }
        assert!(pdfs(out.path()).is_empty());
        for (name, rest) in [
            ("assign_mask", ""),
            ("set_description_placement", r#","at":"auto""#),
            ("set_description_placement", r#","dx_mm":1,"dy_mm":1"#),
            ("mask_window", r#","assign":true"#),
            ("mask_corridor", r#","points":"0,0;5,5","assign":true"#),
            (
                "numbers_accept",
                r#","control":"31","scope":"sheet","direction":0,"gap":1"#,
            ),
        ] {
            let said = refused_with(
                &run,
                name,
                &format!(r#"{{"course":"Wende","part":3{rest}}}"#),
            );
            assert!(said.contains("Wende-3"), "{name}: {said}");
            let revision = revision_of(&run);
            for key in [
                r#""part":1"#,
                r#""course":"Wende","part":"1""#,
                r#""course":7"#,
            ] {
                let body = format!("{{{key}{rest}}}");
                let path = format!("/api/op/{name}");
                let (code, answer) = write(&run, &path, Some(&revision), &body);
                assert_eq!(code, 400, "{name} {body}: {answer}");
            }
        }
        assert_eq!(std::fs::read(&file).unwrap(), before);
        // The course file changes under the page: `Wende` has another name, `Wechsel-2` prints no more.
        preview_of(&run, "course=Wende&part=2");
        rename_course(dir.path(), "Wende", "Andere");
        let said = refused_with(&run, "assign_mask", r#"{"course":"Wende","part":2}"#);
        assert!(said.contains("Wende-2"), "{said}");
        assert_eq!(get(&run, "/api/preview?course=Wende&part=2").0, 422);
        assert_eq!(std::fs::read(&file).unwrap(), before);
        finish(run);
    }

    #[test]
    fn two_courses_of_one_name_have_keys_that_differ() {
        use serde_json::json;
        let dir = parts_project("");
        rename_course(dir.path(), "Dreifach", "Wende");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let listed = listed(&run);
        for (at, (_, key)) in listed.iter().enumerate() {
            assert!(!listed[..at].iter().any(|(_, k)| k == key), "{key}");
        }
        assert_eq!(
            listed[4].1,
            json!({ "course": "Wende", "part": 1, "twin": 1 })
        );
        let first = preview_of(&run, "course=Wende&part=1");
        let second = preview_of(&run, "course=Wende&part=1&twin=1");
        assert_ne!(first["svg"], second["svg"]);
        finish(run);
    }

    #[test]
    fn moving_the_description_of_a_part_writes_its_row_alone_and_undo_restores_the_file() {
        use freemapper_print::project::{DescriptionAt, DescriptionFallback};
        let course_row =
            "[[description_placements]]\ncourse = \"Wende\"\nat = \"auto\"\nfallback = \"omit\"\n";
        for rows_before in ["", course_row] {
            let dir = parts_project(rows_before);
            let file = dir.path().join("freemapper-print.toml");
            let original = std::fs::read(&file).unwrap();
            let run = start_on(dir.path().to_path_buf(), true, Some("en"));
            let front = preview_of(&run, "course=Wende&part=1");
            let back = preview_of(&run, "course=Wende&part=2");
            let inherited = !rows_before.is_empty();
            assert_eq!(back["description"]["row_of_course"], inherited, "{back}");
            op(
                &run,
                "set_description_placement",
                r#"{"course":"Wende","part":2,"dx_mm":-3.0,"dy_mm":2.5}"#,
            );
            let moved = std::fs::read(&file).unwrap();
            let written = rows(dir.path());
            assert_eq!(written.len(), usize::from(inherited) + 1);
            let own = written.last().unwrap();
            assert_eq!((own.course.as_str(), own.part), ("Wende", Some(2)));
            assert!(matches!(own.at, DescriptionAt::Fixed(_)));
            if inherited {
                // The row of the course stays, and the new one starts from it.
                assert_eq!(
                    (written[0].part, written[0].at),
                    (None, DescriptionAt::Auto)
                );
                assert_eq!(own.fallback, DescriptionFallback::Omit);
            }
            let now = preview_of(&run, "course=Wende&part=2");
            assert_eq!(now["description"]["row_of_course"], false);
            assert_shifted(
                &rect_of(&back["description"]),
                &rect_of(&now["description"]),
                -3.0,
                2.5,
            );
            assert_eq!(preview_of(&run, "course=Wende&part=1")["svg"], front["svg"]);
            assert_eq!(undo_or_redo(&run, "undo", &revision_of(&run)).0, 200);
            assert_eq!(std::fs::read(&file).unwrap(), original);
            assert_eq!(undo_or_redo(&run, "redo", &revision_of(&run)).0, 200);
            assert_eq!(std::fs::read(&file).unwrap(), moved);
            finish(run);
        }
    }

    #[test]
    fn a_part_named_like_a_course_is_edited_through_its_key() {
        let dir = parts_project("");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let real = preview_of(&run, "course=Wechsel-2");
        let part = preview_of(&run, "course=Wechsel&part=2");
        let control = part["numbers"][0]["control"].as_str().unwrap().to_owned();
        let centre = &part["numbers"][0]["centre_mm"];
        op(
            &run,
            "set_description_placement",
            r#"{"course":"Wechsel","part":2,"dx_mm":-1.0,"dy_mm":1.0}"#,
        );
        op(
            &run,
            "numbers_accept",
            &format!(
                r#"{{"course":"Wechsel","part":2,"control":"{control}","scope":"sheet","to_page_mm":{centre}}}"#
            ),
        );
        op(
            &run,
            "mask_window",
            r#"{"course":"Wechsel","part":2,"id":"w","radius":8,"assign":true}"#,
        );
        let project = project_of(dir.path());
        let placed = &project.description_placements;
        assert_eq!(
            (placed[0].course.as_str(), placed[0].part),
            ("Wechsel", Some(2))
        );
        let number = &project.numbers[0];
        assert_eq!(
            (number.course.as_deref(), number.part),
            (Some("Wechsel"), Some(2))
        );
        let row = &project.assignments[0];
        assert_eq!(
            (row.course.as_str(), row.part, row.mask.as_deref()),
            ("Wechsel", Some(2), Some("w"))
        );
        assert_eq!(
            (
                placed.len(),
                project.numbers.len(),
                project.assignments.len()
            ),
            (1, 1, 1)
        );
        assert_eq!(preview_of(&run, "course=Wechsel-2")["svg"], real["svg"]);
        assert_ne!(
            preview_of(&run, "course=Wechsel&part=2")["svg"],
            part["svg"]
        );
        finish(run);
    }

    #[test]
    fn the_mask_of_a_part_is_written_to_its_own_row() {
        let mask = "[[masks]]\nid = \"m\"\npolygons = [[[[0.0, 0.0], [5.0, 0.0], [5.0, 5.0]]]]\n";
        let row = "[[assignments]]\ncourse = \"Wende\"\nlayout = \"a4\"\nmask = \"m\"\n";
        let dir = parts_project(&format!("{mask}{row}"));
        let file = dir.path().join("freemapper-print.toml");
        let original = std::fs::read(&file).unwrap();
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let part = |number: u32| {
            let project = project_of(dir.path());
            let key = freemapper_print::project::RowKey {
                course: "Wende",
                part: Some(number),
            };
            let own = project
                .own_assignment(key)
                .map(|a| (a.mask.clone(), a.no_mask));
            (own, project.mask_id(key).map(str::to_owned))
        };
        let m = Some("m".to_owned());
        assert_eq!(part(2), (None, m.clone()));
        op(&run, "assign_mask", r#"{"course":"Wende","part":2}"#);
        assert_eq!(part(2), (Some((None, true)), None));
        assert_eq!(part(1), (None, m.clone()));
        op(
            &run,
            "assign_mask",
            r#"{"course":"Wende","part":2,"mask":"m"}"#,
        );
        assert_eq!(part(2), (Some((m.clone(), false)), m.clone()));
        assert!(!std::fs::read_to_string(&file).unwrap().contains("no_mask"));
        // A corridor for part 1, whose mask is the one of the course until now.
        op(
            &run,
            "mask_corridor",
            r#"{"course":"Wende","part":1,"id":"c","points":"0,0;20,20","assign":true}"#,
        );
        let c = Some("c".to_owned());
        assert_eq!(part(1), (Some((c.clone(), false)), c));
        let project = project_of(dir.path());
        assert_eq!(
            (
                project.assignments[0].part,
                project.assignments[0].mask.clone()
            ),
            (None, m)
        );
        for _ in 0..3 {
            assert_eq!(undo_or_redo(&run, "undo", &revision_of(&run)).0, 200);
        }
        assert_eq!(std::fs::read(&file).unwrap(), original);
        finish(run);
    }

    #[test]
    fn an_export_of_a_sheet_writes_the_sheet_of_its_key() {
        use crate::ops::export::{ExportArgs, export};
        let exported = |dir: &std::path::Path, sheet: &str| {
            let out = tempfile::tempdir().unwrap();
            let run = start_on(dir.to_path_buf(), true, Some("en"));
            let body = export_body(out.path(), &format!(r#","sheets":[{sheet}]"#));
            let (code, answer) = post_json(&run, "/api/export", &body);
            assert_eq!(code, 200, "{answer}");
            finish(run);
            let names = pdfs(out.path());
            assert_eq!(names.len(), 1, "{names:?}");
            (
                names[0].clone(),
                std::fs::read(out.path().join(&names[0])).unwrap(),
            )
        };
        // Variation A of `Gabel` beside a course with forks named `Gabel A`.
        let dir = forks_with_one_name();
        let out = tempfile::tempdir().unwrap();
        let args = ExportArgs {
            project: dir.path().to_path_buf(),
            courses: vec!["Gabel".into()],
            variants: vec!["A".into()],
            out_dir: Some(out.path().to_path_buf()),
            ..Default::default()
        };
        export(&args, &mut |_| std::ops::ControlFlow::Continue(())).unwrap();
        let want = std::fs::read(out.path().join("Gabel A.pdf")).unwrap();
        let (name, pdf) = exported(dir.path(), r#"{"course":"Gabel","code":"A"}"#);
        assert_eq!(name, "Gabel A.pdf");
        assert!(pdf == want, "another sheet was exported");
        // Part 2 of `Wechsel` beside the course `Wechsel-2`.
        let dir = parts_project("");
        let part = exported(dir.path(), r#"{"course":"Wechsel","part":2}"#);
        let real = exported(dir.path(), r#"{"course":"Wechsel-2"}"#);
        assert_ne!(part.0, real.0);
        assert!(part.1 != real.1);
        // One side of a map flip alone.
        let side = exported(dir.path(), r#"{"course":"Wende","part":2}"#);
        assert_eq!(side.0, "Wende-2.pdf");
        assert_eq!(crate::ops::testing::page_count(&side.1), 1);
    }

    #[test]
    fn both_sides_of_a_map_flip_show_the_page_that_export_prints() {
        // On its own, part 1 (west of the map) would turn to landscape.
        let rows = "[[layouts]]\nid = \"west\"\nmap_frame = { centre_map_mm = [-200.0, 0.0] }\n\
                    [[layouts]]\nid = \"north\"\nmap_frame = { centre_map_mm = [0.0, 200.0] }\n\
                    [[assignments]]\ncourse = \"Wende\"\npart = 1\nlayout = \"west\"\n\
                    [[assignments]]\ncourse = \"Wende\"\npart = 2\nlayout = \"north\"\n";
        let dir = parts_project(rows);
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let portrait = serde_json::json!([210.0, 297.0]);
        for query in [
            "part=1",
            "part=2",
            "part=1&layout=west",
            "part=2&layout=north",
        ] {
            let shown = preview_of(&run, &format!("course=Wende&{query}"));
            assert_eq!(shown["page_mm"], portrait, "{query}");
        }
        finish(run);
    }

    /// A project whose course `Wende` prints its side 1 on the layout `west` and its side 2 on `north`; `scaled` is a
    /// layout of another print scale, for part 1 of `Wechsel`.
    fn sides_on_two_layouts() -> tempfile::TempDir {
        parts_project(
            "[[layouts]]\nid = \"west\"\nmap_frame = { centre_map_mm = [-200.0, 0.0] }\n\
             [[layouts]]\nid = \"north\"\nmap_frame = { centre_map_mm = [0.0, 200.0] }\n\
             [[layouts]]\nid = \"scaled\"\nprint_scale = 2000\n\
             [[assignments]]\ncourse = \"Wende\"\npart = 1\nlayout = \"west\"\n\
             [[assignments]]\ncourse = \"Wende\"\npart = 2\nlayout = \"north\"\n\
             [[assignments]]\ncourse = \"Wechsel\"\npart = 1\nlayout = \"scaled\"\n",
        )
    }

    #[test]
    fn a_corridor_lies_where_it_was_drawn_whichever_course_it_is_for() {
        let dir = sides_on_two_layouts();
        let key = crate::ops::SheetKey {
            part: Some(1),
            ..whole("Wende")
        };
        let side = super::super::preview::draw(dir.path(), Some(&key), Some("west")).unwrap();
        let plain = super::super::preview::draw(dir.path(), None, Some("west")).unwrap();
        // The other side turns the page, so the same page point is another map point than on the layout alone.
        assert_ne!(side.map_mm(100.0, 100.0), plain.map_mm(100.0, 100.0));
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let sources = sources_of(&run);
        // The width is print mm of the sheet that prints with the mask: 1:2000 for part 1 of `Wechsel`.
        for (n, (target, scale)) in [
            (r#""course":"Wende","part":1,"#, 4000),
            (r#""course":"Wende","part":2,"#, 4000),
            (r#""course":"Wechsel","part":1,"#, 2000),
            (r#""course":"Wechsel-2","#, 4000),
        ]
        .into_iter()
        .enumerate()
        {
            for (on, sheet, drawn) in [
                ("side", r#""course":"Wende","part":1,"#, &side),
                ("plain", "", &plain),
            ] {
                let body = format!(
                    r#"{{{target}"id":"{on}{n}","width":8,"page_points_mm":[[100,100],[120,100]],
                    "drawn_on":{{{sheet}"layout":"west","sources":"{sources}"}}}}"#
                );
                let revision = revision_of(&run);
                let (code, answer) = write(&run, "/api/op/mask_corridor", Some(&revision), &body);
                assert_eq!(code, 200, "{body}: {answer}");
                let result = body_json(&answer)["result"].clone();
                let want = [drawn.map_mm(100.0, 100.0), drawn.map_mm(120.0, 100.0)];
                assert_eq!(result["points"], serde_json::json!(want), "{body}");
                assert_eq!(result["print_scale"], scale, "{body}");
            }
        }
        // A drawn line names the sheet it was drawn on, with its layout or course; a typed one has none.
        let revision = revision_of(&run);
        let on = format!(r#""layout":"west","sources":"{sources}""#);
        for body in [
            r#"{"page_points_mm":[[1,1],[2,2]]}"#.to_owned(),
            r#"{"page_points_mm":[[1,1],[2,2]],"layout":"west"}"#.to_owned(),
            r#"{"page_points_mm":[[1,1],[2,2]],"drawn_on":{"layout":"west"}}"#.to_owned(),
            format!(r#"{{"page_points_mm":[[1,1],[2,2]],"drawn_on":{{"sources":"{sources}"}}}}"#),
            format!(r#"{{"page_points_mm":[[1,1],[2,2]],"drawn_on":{{"part":1,{on}}}}}"#),
            format!(r#"{{"page_points_mm":[[1,1],[2,2]],"drawn_on":{{"file":"x",{on}}}}}"#),
            format!(r#"{{"points":"1,1;2,2","drawn_on":{{{on}}}}}"#),
        ] {
            let (code, answer) = write(&run, "/api/op/mask_corridor", Some(&revision), &body);
            assert_eq!(code, 400, "{body}: {answer}");
        }
        let body = format!(
            r#"{{"page_points_mm":[[1,1],[2,2]],"drawn_on":{{"course":"Wende","part":3,{on}}}}}"#
        );
        let said = refused_with(&run, "mask_corridor", &body);
        assert!(said.contains("Wende-3"), "{said}");
        finish(run);
    }

    #[test]
    fn an_edit_made_on_a_sheet_of_an_older_course_file_is_refused() {
        let dir = parts_project("");
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let shown = preview_of(&run, "course=Wende&part=1");
        let sources = shown["sources"].as_str().expect("the preview is signed");
        assert_eq!(sources, sources_of(&run));
        let control = shown["numbers"][0]["control"].as_str().unwrap();
        let centre = &shown["numbers"][0]["centre_mm"];
        // Another course named `Wende` now comes first and takes the key of the sheet on screen.
        rename_course(dir.path(), "Wechsel", "Wende");
        let file = dir.path().join("freemapper-print.toml");
        let before = std::fs::read(&file).unwrap();
        let sheet = r#""course":"Wende","part":1"#;
        let number = format!(r#"{sheet},"control":"{control}","scope":"sheet""#);
        for (name, fields) in [
            (
                "numbers_accept",
                format!(r#"{number},"to_page_mm":{centre},"#),
            ),
            (
                "numbers_accept",
                format!(r#"{number},"direction":0,"gap":1,"#),
            ),
            ("numbers_accept", format!("{number},")),
            (
                "set_description_placement",
                format!(r#"{sheet},"dx_mm":-1,"dy_mm":1,"#),
            ),
            ("mask_window", format!("{sheet},")),
            (
                "mask_corridor",
                format!(
                    r#""page_points_mm":[[90,90],[120,90]],
                    "drawn_on":{{{sheet},"layout":"a4","sources":"{sources}"}},"#
                ),
            ),
        ] {
            let path = format!("/api/op/{name}");
            let revision = revision_of(&run);
            let signature = match name {
                "mask_corridor" => r#""id":"c""#.to_owned(),
                _ => format!(r#""sources":"{sources}""#),
            };
            let body = format!("{{{fields}{signature}}}");
            let (code, answer) = write(&run, &path, Some(&revision), &body);
            assert_eq!(code, 409, "{body}: {answer}");
            let answer = body_json(&answer);
            assert_eq!(answer["sources"], sources_of(&run));
            assert!(
                answer["error"]
                    .as_str()
                    .unwrap()
                    .contains("another file of the project changed"),
                "{answer}"
            );
            assert_eq!(std::fs::read(&file).unwrap(), before, "{name}");
            // Without the signature the form does not fit.
            if name != "mask_corridor" {
                let body = format!("{{{}}}", fields.trim_end_matches(','));
                let (code, answer) = write(&run, &path, Some(&revision), &body);
                assert_eq!(code, 400, "{body}: {answer}");
            }
        }
        // The sheet drawn again carries the new signature, and the edit goes through.
        let now = preview_of(&run, "course=Wende&part=1&twin=1");
        assert_ne!(now["sources"], sources);
        let body = format!(
            r#"{{{sheet},"twin":1,"dx_mm":-1,"dy_mm":1,"sources":{}}}"#,
            now["sources"]
        );
        op(&run, "set_description_placement", &body);
        finish(run);
    }

    #[test]
    fn a_note_about_one_part_shows_with_its_preview_alone() {
        let mask = "[[masks]]\nid = \"m\"\n\
                    polygons = [[[[-900.0, -900.0], [900.0, -900.0], [900.0, 900.0], [-900.0, 900.0]]]]\n";
        let row = "[[assignments]]\ncourse = \"Wende\"\npart = 2\nlayout = \"a4\"\nmask = \"m\"\n";
        let dir = parts_project(&format!("{mask}{row}"));
        let run = start_on(dir.path().to_path_buf(), true, Some("en"));
        let of_mask = |query: &str| -> Vec<(String, serde_json::Value)> {
            let shown = preview_of(&run, query);
            let notes = shown["notes"].as_array().unwrap().iter();
            notes
                .map(|n| (n["kind"].as_str().unwrap().to_owned(), n["course"].clone()))
                .filter(|(kind, _)| kind.contains("mask"))
                .collect()
        };
        let part = of_mask("course=Wende&part=2");
        assert!(!part.is_empty(), "no note about the mask of part 2");
        assert!(
            part.iter().all(|(_, course)| course == "Wende-2"),
            "{part:?}"
        );
        for other in [
            "course=Wende&part=1",
            "course=Wechsel&part=2",
            "course=Wechsel-2",
        ] {
            assert_eq!(of_mask(other), [], "{other}");
        }
        finish(run);
    }

    // ---- export, check and closing ----

    fn pdfs(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn export_body(dir: &std::path::Path, rest: &str) -> String {
        format!(
            r#"{{"out_dir":{}{rest}}}"#,
            serde_json::to_string(&dir.display().to_string()).unwrap()
        )
    }

    #[test]
    fn an_export_through_the_page_equals_ops_export() {
        let project = crate::ops::testing::viktoriapark_copy();
        let (by_ops, by_page) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let expected = crate::ops::export::export(
            &crate::ops::export::ExportArgs {
                project: project.path().to_path_buf(),
                out_dir: Some(by_ops.path().to_path_buf()),
                ..Default::default()
            },
            &mut |_| std::ops::ControlFlow::Continue(()),
        )
        .unwrap();
        let run = start_on(project.path().to_path_buf(), true, Some("en"));
        let (code, answer) = post_json(&run, "/api/export", &export_body(by_page.path(), ""));
        assert_eq!(code, 200, "{answer}");
        let body = body_json(&answer);
        assert_eq!(body["stopped"], false);
        assert_eq!(body["files"][0]["path"], "Training.pdf");
        assert_eq!(body["files"][0]["bytes"], expected.files[0].bytes.unwrap());
        assert!(
            body["reminder"].as_str().unwrap().contains("100 %"),
            "{body}"
        );
        assert!(body["notes"][0]["severity"].is_string(), "{body}");
        assert_eq!(pdfs(by_ops.path()), pdfs(by_page.path()));
        let wrote = std::fs::read(by_page.path().join("Training.pdf")).unwrap();
        let reference = std::fs::read(by_ops.path().join("Training.pdf")).unwrap();
        assert!(wrote == reference, "the PDF differs from ops::export's");
        // The single file and a layout go through the same op.
        let single = tempfile::tempdir().unwrap();
        // The folder comes back as the person typed it, with its trailing slash.
        let typed = format!("{}/", single.path().display());
        let (code, answer) = post_json(
            &run,
            "/api/export",
            &export_body(std::path::Path::new(&typed), r#","single_file":true"#),
        );
        assert_eq!(code, 200, "{answer}");
        assert_eq!(body_json(&answer)["out_dir"], typed.as_str());
        assert_eq!(body_json(&answer)["files"][0]["pages"], 1);
        assert_eq!(pdfs(single.path()).len(), 1);
        let layout = tempfile::tempdir().unwrap();
        let form = export_body(layout.path(), r#","layouts":["a4-4000"]"#);
        let (code, answer) = post_json(&run, "/api/export", &form);
        assert_eq!(code, 200, "{answer}");
        assert_eq!(pdfs(layout.path()), ["a4-4000.pdf"]);
        finish(run);
    }

    #[test]
    fn an_export_refuses_a_missing_or_relative_folder_and_writes_nothing() {
        let run = start_on(viktoriapark(), true, Some("en"));
        let gone = std::env::temp_dir().join("freemapper-print-no-such-folder-9");
        let (code, answer) = post_json(&run, "/api/export", &export_body(&gone, ""));
        assert_eq!(code, 422, "{answer}");
        let body = answer.split("\r\n\r\n").nth(1).unwrap();
        assert!(
            body.contains("for the PDFs does not exist; create it first"),
            "{body}"
        );
        assert!(!gone.exists());
        for (dir, words) in [
            ("relative/out", "is not a full path"),
            ("", "Type the folder first"),
        ] {
            let (code, answer) =
                post_json(&run, "/api/export", &format!(r#"{{"out_dir":"{dir}"}}"#));
            assert_eq!(code, 422, "{answer}");
            let text = answer.split("\r\n\r\n").nth(1).unwrap();
            assert!(text.contains(words), "{text}");
            assert!(!text.contains("agent"), "{text}");
        }
        // Layouts do not go with courses; a form that does not fit is 400; a GET is no export.
        let here = tempfile::tempdir().unwrap();
        for more in [
            r#""single_file":true"#,
            r#""sheets":[{"course":"Training"}]"#,
        ] {
            let form = format!(r#","layouts":["a4-4000"],{more}"#);
            let (code, answer) = post_json(&run, "/api/export", &export_body(here.path(), &form));
            assert_eq!(code, 422);
            assert!(answer.contains("without courses"), "{answer}");
        }
        assert_eq!(post_json(&run, "/api/export", "[]").0, 400);
        assert!(pdfs(here.path()).is_empty());
        // A write needs Origin like every other POST.
        let (code, _) = request_with(
            &run.host,
            &run.host,
            "POST",
            &format!("{}/api/export", run.prefix),
            "Content-Type: application/json\r\n",
            &export_body(here.path(), ""),
        );
        assert_eq!(code, 403);
        assert!(pdfs(here.path()).is_empty());
        finish(run);
    }

    #[test]
    fn a_cancelled_export_stops_after_the_sheet_in_hand() {
        let project = luebeck_copy();
        let out = tempfile::tempdir().unwrap();
        let run = start_on(project.path().to_path_buf(), true, Some("en"));
        let (reached_tx, reached_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let file = project.path().join("freemapper-print.toml");
        super::super::api::EXPORT_GATE
            .lock()
            .unwrap()
            .push((file, reached_tx, release_rx));
        let (host, prefix) = (run.host.clone(), run.prefix.clone());
        let body = export_body(out.path(), "");
        let export = std::thread::spawn(move || {
            let extra = format!("Origin: http://{host}\r\nContent-Type: application/json\r\n");
            request_with(
                &host,
                &host,
                "POST",
                &format!("{prefix}/api/export"),
                &extra,
                &body,
            )
        });
        // The first sheet is drawn and written; the export waits before it looks at the cancel flag.
        reached_rx.recv_timeout(Duration::from_secs(60)).unwrap();
        let status = body_json(&get(&run, "/api/export/status").1);
        assert_eq!(status["running"], true);
        assert_eq!(status["pages"], 1);
        // One export at a time.
        let (code, answer) = post_json(&run, "/api/export", &export_body(out.path(), ""));
        assert_eq!(code, 422, "{answer}");
        let (code, answer) = post_json(&run, "/api/export/cancel", "{}");
        assert_eq!(code, 200);
        assert_eq!(body_json(&answer)["running"], true);
        release_tx.send(()).unwrap();
        let (code, answer) = export.join().unwrap();
        assert_eq!(code, 200, "{answer}");
        let body = body_json(&answer);
        assert_eq!(body["stopped"], true, "{body}");
        assert_eq!(body["count"], 1);
        assert_eq!(pdfs(out.path()).len(), 1, "{:?}", pdfs(out.path()));
        let status = body_json(&get(&run, "/api/export/status").1);
        assert_eq!(status["running"], false);
        // Nothing runs now: cancelling does nothing, and the next export is not stopped by the old flag.
        let (_, answer) = post_json(&run, "/api/export/cancel", "{}");
        assert_eq!(body_json(&answer)["running"], false);
        let again = tempfile::tempdir().unwrap();
        let (code, answer) = post_json(&run, "/api/export", &export_body(again.path(), ""));
        assert_eq!(code, 200, "{answer}");
        assert!(pdfs(again.path()).len() > 1);
        finish(run);
    }

    #[test]
    fn check_and_preview_of_an_ocd_project_carry_the_import_notes() {
        use freemapper_print::scale::MapKind;
        let dir = tempfile::tempdir().unwrap();
        let folder = crate::ops::testing::ocd_project(dir.path(), "shapes", MapKind::Sprint);
        let run = start_on(folder, true, Some("en"));
        let (code, answer) = get(&run, "/api/check");
        assert_eq!(code, 200, "{answer}");
        let check = body_json(&answer);
        let kinds: Vec<&str> = check["map_file"]
            .as_array()
            .expect("map_file in the check")
            .iter()
            .map(|n| n["kind"].as_str().unwrap())
            .collect();
        assert!(kinds.contains(&"ocd_symbol_unmapped"), "{kinds:?}");
        assert_eq!(check["needs_attention"], true);
        // The preview of every sheet lists them, first.
        let (code, answer) = get(&run, "/api/preview");
        assert_eq!(code, 200, "{answer}");
        let notes = body_json(&answer)["notes"].clone();
        assert!(
            notes
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n["kind"] == "ocd_symbol_unmapped"
                    && n["message"].as_str().unwrap().contains("704.001")),
            "{notes}"
        );
        finish(run);
    }

    #[test]
    fn check_of_a_forest_ocd_project_carries_the_forest_warning() {
        use freemapper_print::scale::MapKind;
        let dir = tempfile::tempdir().unwrap();
        let folder = crate::ops::testing::ocd_project(dir.path(), "sprint", MapKind::Forest);
        let run = start_on(folder, true, Some("en"));
        let (code, answer) = get(&run, "/api/check");
        assert_eq!(code, 200, "{answer}");
        let check = body_json(&answer);
        let has = |notes: &serde_json::Value| {
            notes
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n["kind"] == "ocd_forest_symbols" && n["severity"] == "warning")
        };
        assert!(has(&check["map_file"]), "{check}");
        assert_eq!(check["needs_attention"], true);
        // The preview of a forest sheet at 1:4000 is refused by the renderer; the splice of the notes is the one the
        // sprint test covers.
        finish(run);
    }

    #[test]
    fn check_returns_the_notes_with_severity_and_needs_attention() {
        let run = start_on(viktoriapark(), true, Some("en"));
        let (code, answer) = get(&run, "/api/check");
        assert_eq!(code, 200, "{answer}");
        let check = body_json(&answer);
        assert_eq!(check["needs_attention"], false);
        assert_eq!(check["courses"][0]["course"], "Training");
        let note = &check["courses"][0]["notes"][0];
        assert_eq!(note["severity"], "info");
        assert!(note["message"].is_string());
        assert!(!answer.contains(&viktoriapark().display().to_string()));
        finish(run);
        // A sheet that needs a look sets the flag.
        let project = luebeck_copy();
        let text = std::fs::read_to_string(project.path().join("freemapper-print.toml")).unwrap();
        std::fs::write(
            project.path().join("freemapper-print.toml"),
            text.replace("print_scale = 4000", "print_scale = 20000"),
        )
        .unwrap();
        let run = start_on(project.path().to_path_buf(), true, Some("en"));
        let (code, answer) = get(&run, "/api/check");
        assert_eq!(code, 200, "{answer}");
        let check = body_json(&answer);
        let severities: Vec<&str> = check["layouts"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["notes"].as_array().unwrap())
            .map(|n| n["severity"].as_str().unwrap())
            .collect();
        assert!(!severities.is_empty());
        assert_eq!(
            check["needs_attention"],
            severities.iter().any(|s| *s != "info")
        );
        finish(run);
    }

    #[test]
    fn ending_prints_the_project_file_the_person_gave() {
        let project = viktoriapark();
        let run = start_on(project.clone(), true, Some("en"));
        let out = run.out.clone();
        finish(run);
        let text = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
        let last = text.lines().last().unwrap();
        assert!(last.contains("The editor has ended"), "{text}");
        assert!(last.contains("freemapper-print.toml"), "{text}");
    }

    #[test]
    fn done_during_an_export_stops_it_after_the_sheet_in_hand_and_ends_the_server() {
        let project = luebeck_copy();
        let out = tempfile::tempdir().unwrap();
        let run = start_on(project.path().to_path_buf(), true, Some("en"));
        let (reached_tx, reached_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let file = project.path().join("freemapper-print.toml");
        super::super::api::EXPORT_GATE
            .lock()
            .unwrap()
            .push((file, reached_tx, release_rx));
        let (host, prefix) = (run.host.clone(), run.prefix.clone());
        let body = export_body(out.path(), "");
        let export = std::thread::spawn(move || {
            let extra = format!("Origin: http://{host}\r\nContent-Type: application/json\r\n");
            try_request(
                &host,
                &host,
                "POST",
                &format!("{prefix}/api/export"),
                &extra,
                &body,
            )
        });
        reached_rx.recv_timeout(Duration::from_secs(60)).unwrap();
        // `Fertig` while the first sheet is in hand. The answer may be lost to the shutdown.
        let extra = format!(
            "Origin: http://{}\r\nContent-Type: application/json\r\n",
            run.host
        );
        let path = format!("{}/api/done", run.prefix);
        if let Ok((code, _)) = try_request(&run.host, &run.host, "POST", &path, &extra, "{}") {
            assert_eq!(code, 200);
        }
        release_tx.send(()).unwrap();
        // The export ends after that sheet; its answer, if the connection still stands, says so.
        if let Ok((code, answer)) = export.join().unwrap() {
            assert_eq!(code, 200, "{answer}");
            assert_eq!(body_json(&answer)["stopped"], true, "{answer}");
        }
        let begin = Instant::now();
        while !run.thread.is_finished() {
            assert!(
                begin.elapsed() < Duration::from_secs(30),
                "the server did not end"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        run.thread.join().unwrap().unwrap();
        // Exactly one sheet, and it is a whole PDF.
        let names = pdfs(out.path());
        assert_eq!(names.len(), 1, "{names:?}");
        let bytes = std::fs::read(out.path().join(&names[0])).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(
            String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(64)..]).contains("%%EOF")
        );
    }

    // ---- the start mode ----

    /// A server without a project; `recent` is the folder of its `recent.json`.
    fn start_mode(recent: &std::path::Path) -> Running {
        start_mode_lang(recent, "en")
    }

    /// [`start_mode`] with the language the person fixed.
    fn start_mode_lang(recent: &std::path::Path, lang: &str) -> Running {
        let lang = lang.to_owned();
        let out = Shared::default();
        let writer = out.clone();
        let recent = recent.to_path_buf();
        let thread = std::thread::spawn(move || {
            let texts = Texts::new(&Lang::english());
            let mut writer = writer;
            super::super::run_start_with(&texts, Some(lang), Some(recent), &mut writer, &|_| Ok(()))
        });
        let begin = Instant::now();
        let url = loop {
            let text = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
            if let Some(start) = text.find("http://127.0.0.1:") {
                let rest = &text[start..];
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                break rest[..end].trim_end_matches('.').to_string();
            }
            assert!(begin.elapsed() < Duration::from_secs(10), "no address");
            std::thread::sleep(Duration::from_millis(20));
        };
        let rest = url.strip_prefix("http://").unwrap();
        let (host, path) = rest.split_once('/').unwrap();
        Running {
            out,
            opened: Arc::new(AtomicUsize::new(0)),
            thread,
            host: host.to_string(),
            prefix: format!("/{}", path.trim_end_matches('/')),
        }
    }

    fn json_text(value: &serde_json::Value) -> String {
        value.to_string()
    }

    fn create_body(
        map: &std::path::Path,
        courses: Option<&std::path::Path>,
        folder: &std::path::Path,
        kind: Option<&str>,
    ) -> String {
        json_text(&serde_json::json!({
            "map": map.to_str().unwrap(),
            "courses": courses.map(|c| c.to_str().unwrap()),
            "folder": folder.to_str().unwrap(),
            "kind": kind,
        }))
    }

    #[test]
    fn the_console_line_carries_the_address() {
        let recent = tempfile::tempdir().unwrap();
        let run = start_mode(recent.path());
        let text = String::from_utf8(run.out.0.lock().unwrap().clone()).unwrap();
        assert!(text.contains("The start page is opening in your browser at http://127.0.0.1:"));
        assert!(text.contains(run.prefix.trim_start_matches('/')));
        finish(run);
    }

    #[test]
    fn the_editor_routes_answer_409_before_a_project() {
        let recent = tempfile::tempdir().unwrap();
        let run = start_mode(recent.path());
        for path in [
            "/api/project",
            "/api/revision",
            "/api/check",
            "/api/export/status",
        ] {
            let (code, answer) = get(&run, path);
            assert_eq!(code, 409, "{path}");
            assert_eq!(body_json(&answer), serde_json::json!({ "start": true }));
        }
        let (code, answer) = post_json(&run, "/api/undo", "{}");
        assert_eq!(code, 409);
        assert_eq!(body_json(&answer), serde_json::json!({ "start": true }));
        // The page and the start routes work without a project.
        assert_eq!(get(&run, "/").0, 200);
        assert_eq!(get(&run, "/api/start/recent").0, 200);
        finish(run);
    }

    #[test]
    fn create_makes_the_same_file_as_init() {
        let recent = tempfile::tempdir().unwrap();
        let src = crate::ops::testing::viktoriapark_copy();
        let (map, courses) = (
            src.path().join("berlin-viktoriapark.omap"),
            src.path().join("training.ppen"),
        );
        let parent = tempfile::tempdir().unwrap();
        let (by_page, by_init) = (parent.path().join("a"), parent.path().join("b"));
        let run = start_mode(recent.path());
        let (code, answer) = post_json(
            &run,
            "/api/start/create",
            &create_body(&map, Some(&courses), &by_page, None),
        );
        assert_eq!(code, 200, "{answer}");
        let got = body_json(&answer);
        assert_eq!(
            got["project"].as_str().unwrap(),
            by_page.join("freemapper-print.toml").to_str().unwrap()
        );
        assert!(got["notes"].is_array());
        let texts = Texts::new(&Lang::english());
        crate::ops::init::init(
            &crate::ops::init::InitArgs {
                folder: by_init.clone(),
                map,
                title: None,
                kind: None,
                courses: Some(courses),
                sheet_lang: crate::words::sheet_lang(&texts),
            },
            &|kind, contour, sidecar| {
                crate::commands::init::init_comments(&texts, kind, contour, sidecar)
            },
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(
            std::fs::read(by_page.join("freemapper-print.toml")).unwrap(),
            std::fs::read(by_init.join("freemapper-print.toml")).unwrap()
        );
        // The slot is filled: the editor answers, and the project is on the recent list.
        assert_eq!(get(&run, "/api/project").0, 200);
        let list = crate::start::recent::Recent::load(recent.path());
        assert_eq!(list, [by_page.join("freemapper-print.toml")]);
        finish(run);
    }

    #[test]
    fn create_refuses_an_existing_project_file() {
        let recent = tempfile::tempdir().unwrap();
        let src = crate::ops::testing::viktoriapark_copy();
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("freemapper-print.toml");
        std::fs::write(&file, "keep").unwrap();
        let run = start_mode(recent.path());
        let (code, answer) = post_json(
            &run,
            "/api/start/create",
            &create_body(
                &src.path().join("berlin-viktoriapark.omap"),
                None,
                folder.path(),
                None,
            ),
        );
        assert_eq!(code, 409, "{answer}");
        assert_eq!(body_json(&answer)["exists"], file.to_str().unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "keep");
        // Nothing was started: the editor routes still wait for a project.
        assert_eq!(get(&run, "/api/project").0, 409);
        finish(run);
    }

    /// A copy of the Viktoriapark map the kind cannot be told for: no `freemapper.toml`, another scale.
    fn uninferable_map(dir: &std::path::Path) -> std::path::PathBuf {
        let src = crate::ops::testing::viktoriapark_copy();
        let text = std::fs::read_to_string(src.path().join("berlin-viktoriapark.omap")).unwrap();
        let map = dir.join("odd.omap");
        std::fs::write(
            &map,
            text.replace(
                "<georeferencing scale=\"4000\"",
                "<georeferencing scale=\"25000\"",
            ),
        )
        .unwrap();
        map
    }

    #[test]
    fn create_asks_for_the_kind_when_it_cannot_tell() {
        let recent = tempfile::tempdir().unwrap();
        let maps = tempfile::tempdir().unwrap();
        let map = uninferable_map(maps.path());
        let folder = maps.path().join("event");
        let run = start_mode(recent.path());
        let (code, answer) = post_json(
            &run,
            "/api/start/create",
            &create_body(&map, None, &folder, None),
        );
        assert_eq!(code, 422, "{answer}");
        assert_eq!(body_json(&answer), serde_json::json!({ "need_kind": true }));
        assert!(!folder.exists());
        let (code, answer) = post_json(
            &run,
            "/api/start/create",
            &create_body(&map, None, &folder, Some("forest")),
        );
        assert_eq!(code, 200, "{answer}");
        assert!(folder.join("freemapper-print.toml").is_file());
        finish(run);
    }

    #[test]
    fn a_failed_create_writes_nothing() {
        let recent = tempfile::tempdir().unwrap();
        let src = crate::ops::testing::viktoriapark_copy();
        let broken = src.path().join("broken.ppen");
        std::fs::write(&broken, "this is no course file").unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("event");
        let run = start_mode(recent.path());
        let (code, answer) = post_json(
            &run,
            "/api/start/create",
            &create_body(
                &src.path().join("berlin-viktoriapark.omap"),
                Some(&broken),
                &folder,
                None,
            ),
        );
        assert_eq!(code, 400, "{answer}");
        let sentence = answer.split("\r\n\r\n").nth(1).unwrap();
        assert!(!sentence.is_empty());
        assert!(!folder.exists(), "the folder was created");
        assert!(!recent.path().join("recent.json").exists());
        assert_eq!(get(&run, "/api/project").0, 409);
        // A relative path is refused with a sentence, too.
        let (code, _) = post_json(
            &run,
            "/api/start/create",
            r#"{"map":"map.omap","folder":"event"}"#,
        );
        assert_eq!(code, 400);
        finish(run);
    }

    #[test]
    fn a_second_create_for_the_same_folder_is_refused() {
        let recent = tempfile::tempdir().unwrap();
        let src = crate::ops::testing::viktoriapark_copy();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("event");
        let body = create_body(
            &src.path().join("berlin-viktoriapark.omap"),
            None,
            &folder,
            None,
        );
        let run = start_mode(recent.path());
        assert_eq!(post_json(&run, "/api/start/create", &body).0, 200);
        let written = std::fs::read(folder.join("freemapper-print.toml")).unwrap();
        let (code, answer) = post_json(&run, "/api/start/create", &body);
        assert_eq!(code, 409, "{answer}");
        assert_eq!(
            std::fs::read(folder.join("freemapper-print.toml")).unwrap(),
            written
        );
        finish(run);
    }

    #[test]
    fn two_creates_at_once_for_one_folder_make_one_project() {
        let recent = tempfile::tempdir().unwrap();
        let src = crate::ops::testing::viktoriapark_copy();
        let parent = tempfile::tempdir().unwrap();
        let body = create_body(
            &src.path().join("berlin-viktoriapark.omap"),
            None,
            &parent.path().join("event"),
            None,
        );
        let run = Arc::new(start_mode(recent.path()));
        let calls: Vec<_> = (0..2)
            .map(|_| {
                let (run, body) = (Arc::clone(&run), body.clone());
                std::thread::spawn(move || post_json(&run, "/api/start/create", &body).0)
            })
            .collect();
        let mut codes: Vec<u16> = calls.into_iter().map(|c| c.join().unwrap()).collect();
        codes.sort_unstable();
        assert_eq!(codes, [200, 409]);
        finish(Arc::try_unwrap(run).ok().unwrap());
    }

    #[test]
    fn open_sets_the_slot_and_the_editor_routes_answer() {
        let recent = tempfile::tempdir().unwrap();
        let project = crate::ops::testing::viktoriapark_copy();
        let run = start_mode(recent.path());
        // The folder is as good as the file.
        let (code, answer) = post_json(
            &run,
            "/api/start/open",
            &json_text(&serde_json::json!({ "project": project.path().to_str().unwrap() })),
        );
        assert_eq!(code, 200, "{answer}");
        assert_eq!(
            body_json(&answer)["project"],
            project
                .path()
                .join("freemapper-print.toml")
                .to_str()
                .unwrap()
        );
        let (code, answer) = get(&run, "/api/project");
        assert_eq!(code, 200);
        assert!(body_json(&answer)["revision"].is_string());
        let list = std::fs::read_to_string(recent.path().join("recent.json")).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&list).unwrap()["projects"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        // One start serves one project, and every start route says so.
        for path in [
            "/api/start/recent",
            "/api/start/browse?kinds=folder",
            "/api/start/defaults?map=%2Ftmp%2Fa.omap",
        ] {
            let (code, answer) = get(&run, path);
            assert_eq!(code, 409, "{path}");
            assert_eq!(body_json(&answer), serde_json::json!({ "started": true }));
        }
        let (code, _) = post_json(
            &run,
            "/api/start/open",
            &json_text(&serde_json::json!({ "project": project.path().to_str().unwrap() })),
        );
        assert_eq!(code, 409);
        finish(run);
    }

    #[test]
    fn open_refuses_a_file_that_does_not_load() {
        let recent = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("freemapper-print.toml");
        std::fs::write(&file, "this = [is not a project").unwrap();
        let run = start_mode(recent.path());
        for project in [
            file.to_str().unwrap(),
            dir.path().join("gone").to_str().unwrap(),
        ] {
            let (code, answer) = post_json(
                &run,
                "/api/start/open",
                &json_text(&serde_json::json!({ "project": project })),
            );
            assert_eq!(code, 400, "{answer}");
        }
        assert_eq!(get(&run, "/api/project").0, 409);
        assert!(!recent.path().join("recent.json").exists());
        finish(run);
    }

    #[test]
    fn recent_lists_only_projects_that_still_exist() {
        let recent = tempfile::tempdir().unwrap();
        let keep = crate::ops::testing::viktoriapark_copy();
        let gone = tempfile::tempdir().unwrap();
        let gone_file = gone.path().join("freemapper-print.toml");
        let keep_file = keep.path().join("freemapper-print.toml");
        std::fs::write(
            recent.path().join("recent.json"),
            json_text(&serde_json::json!({
                "projects": [gone_file.to_str().unwrap(), keep_file.to_str().unwrap()]
            })),
        )
        .unwrap();
        let run = start_mode(recent.path());
        let (_, answer) = get(&run, "/api/start/recent");
        let list = body_json(&answer);
        assert_eq!(list["projects"].as_array().unwrap().len(), 1);
        assert_eq!(list["projects"][0]["path"], keep_file.to_str().unwrap());
        assert_eq!(
            list["projects"][0]["folder"],
            keep.path().file_name().unwrap().to_str().unwrap()
        );
        finish(run);
    }

    #[test]
    fn browse_and_defaults_answer() {
        let recent = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.omap"), "").unwrap();
        let run = start_mode(recent.path());
        let query = format!(
            "/api/start/browse?kinds=omap&dir={}",
            dir.path().to_str().unwrap().replace('/', "%2F")
        );
        let (code, answer) = get(&run, &query);
        assert_eq!(code, 200, "{answer}");
        assert_eq!(body_json(&answer)["files"][0]["name"], "a.omap");
        assert_eq!(
            get(&run, "/api/start/browse?kinds=omap&dir=relative").0,
            400
        );
        assert_eq!(get(&run, "/api/start/browse?kinds=what").0, 400);
        let (code, answer) = get(&run, "/api/start/browse?kinds=folder");
        assert_eq!(code, 200, "{answer}");
        assert!(body_json(&answer)["places"].is_array());
        let (code, answer) = get(&run, "/api/start/defaults?map=%2Ftmp%2Fkarte.omap");
        assert_eq!(code, 200, "{answer}");
        let folder = body_json(&answer)["folder"].as_str().unwrap().to_owned();
        assert!(folder.contains("karte-"), "{folder}");
        assert_eq!(get(&run, "/api/start/defaults").0, 400);
        finish(run);
    }

    #[test]
    fn a_server_started_with_a_project_leaves_the_start_routes_idle() {
        let run = start(true);
        let existing = viktoriapark();
        let body = create_body(
            &existing.join("berlin-viktoriapark.omap"),
            None,
            &existing,
            None,
        );
        for path in [
            "/api/start/recent",
            "/api/start/browse?kinds=folder",
            "/api/start/defaults?map=%2Ftmp%2Fa.omap",
        ] {
            let (code, answer) = get(&run, path);
            assert_eq!(code, 409, "{path}");
            assert_eq!(body_json(&answer), serde_json::json!({ "started": true }));
        }
        // "started" is checked before "exists": the folder holds a project, yet the answer is "started".
        for (path, body) in [
            ("/api/start/create", body),
            (
                "/api/start/open",
                json_text(&serde_json::json!({ "project": existing.to_str().unwrap() })),
            ),
        ] {
            let (code, answer) = post_json(&run, path, &body);
            assert_eq!(code, 409, "{path}");
            assert_eq!(body_json(&answer), serde_json::json!({ "started": true }));
        }
        finish(run);
    }

    #[test]
    fn the_start_routes_refuse_in_the_language_of_the_page() {
        let recent = tempfile::tempdir().unwrap();
        for (lang, relative, kinds, map) in [
            (
                "en",
                "The folder path must be absolute.",
                "The kind of files to list must be omap, courses or folder.",
                "Name the map.",
            ),
            (
                "de",
                "Der Ordnerpfad muss absolut sein.",
                "Die Art der Dateien muss omap, courses oder folder sein.",
                "Geben Sie die Karte an.",
            ),
        ] {
            let run = start_mode_lang(recent.path(), lang);
            let text = |path: &str| {
                let (code, answer) = get(&run, path);
                assert_eq!(code, 400, "{path}");
                answer.split("\r\n\r\n").nth(1).unwrap().to_owned()
            };
            assert_eq!(text("/api/start/browse?kinds=omap&dir=relative"), relative);
            assert_eq!(text("/api/start/browse?kinds=what"), kinds);
            assert_eq!(text("/api/start/defaults"), map);
            let (_, answer) = get(&run, "/api/start/browse?kinds=folder");
            let places = body_json(&answer)["places"].clone();
            if let Some(first) = places.as_array().and_then(|p| p.first()) {
                let name = first["name"].as_str().unwrap();
                let expected: &[&str] = if lang == "de" {
                    &["Dokumente", "Persönlicher Ordner"]
                } else {
                    &["Documents", "Home"]
                };
                assert!(expected.contains(&name), "{lang}: {name}");
            }
            finish(run);
        }
    }

    #[test]
    fn done_ends_the_server_in_start_mode() {
        let recent = tempfile::tempdir().unwrap();
        finish(start_mode(recent.path()));
    }

    #[test]
    fn a_post_without_the_origin_is_refused() {
        let recent = tempfile::tempdir().unwrap();
        let src = crate::ops::testing::viktoriapark_copy();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("event");
        let run = start_mode(recent.path());
        for path in ["/api/start/create", "/api/start/open"] {
            let (code, _) = request_with(
                &run.host,
                &run.host,
                "POST",
                &format!("{}{path}", run.prefix),
                "Content-Type: application/json\r\n",
                &create_body(
                    &src.path().join("berlin-viktoriapark.omap"),
                    None,
                    &folder,
                    None,
                ),
            );
            assert_eq!(code, 403, "{path}");
        }
        assert!(!folder.exists());
        finish(run);
    }
}
