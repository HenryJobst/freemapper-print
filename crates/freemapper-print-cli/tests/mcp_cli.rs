// SPDX-License-Identifier: AGPL-3.0-or-later

//! `freemapper-print mcp` spoken to over stdio, as an agent would: stdout carries JSON-RPC and nothing else.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[cfg(all(feature = "test-stub", debug_assertions))]
mod support;

const VIKTORIAPARK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/examples/berlin-viktoriapark-training"
);

#[test]
fn stdout_carries_only_json_rpc_and_eof_ends_the_server() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_freemapper-print"))
        .args(["mcp", "--lang", "en"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start the server");
    let messages = [
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" }
            }
        }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
        json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "check_project", "arguments": { "project": VIKTORIAPARK } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "project_info", "arguments": { "project": "relative/path" } }
        }),
    ];
    let mut stdin = child.stdin.take().unwrap();
    for message in &messages {
        writeln!(stdin, "{message}").unwrap();
    }
    stdin.flush().unwrap();
    // Wait for every answer, then close stdin: the server must end by itself.
    let stdout = BufReader::new(child.stdout.take().unwrap());
    let (lines, received) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in stdout.lines() {
            if lines.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let mut out = Vec::new();
    let mut answered = 0;
    while answered < 4 {
        let line = received
            .recv_timeout(Duration::from_secs(120))
            .expect("an answer within two minutes");
        if line.contains("\"id\"") {
            answered += 1;
        }
        out.push(line);
    }
    drop(stdin);
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "the server did not end after EOF"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    reader.join().unwrap();
    out.extend(received.try_iter());
    let out = out.join("\n");
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    assert!(status.success(), "{status}: {err}");
    let mut answered = Vec::new();
    for line in out.lines() {
        let message: Value = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("not JSON on stdout ({e}): {line:?}"));
        assert_eq!(message["jsonrpc"], "2.0", "{line}");
        if let Some(id) = message["id"].as_u64() {
            answered.push(id);
        }
    }
    answered.sort();
    assert_eq!(answered, [1, 2, 3, 4], "{out}\n{err}");
    let answer = |id: u64| -> Value {
        out.lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .find(|m| m["id"] == id)
            .unwrap()
    };
    assert_eq!(
        answer(1)["result"]["serverInfo"]["name"],
        "freemapper-print"
    );
    assert_eq!(answer(2)["result"]["tools"].as_array().unwrap().len(), 18);
    let check = &answer(3)["result"];
    assert_ne!(check["isError"], true, "{check}");
    let text = check["content"][0]["text"].as_str().unwrap();
    let result: Value = serde_json::from_str(text).unwrap();
    assert_eq!(result["courses"][0]["course"], "Training");
    let refused = &answer(4)["result"];
    assert_eq!(refused["isError"], true, "{refused}");
    assert!(
        refused["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("relative path"),
        "{refused}"
    );
}

#[test]
fn mcp_help_follows_the_language() {
    let run = |lang: &str| {
        let o = Command::new(env!("CARGO_BIN_EXE_freemapper-print"))
            .args(["mcp", "--help", "--lang", lang])
            .output()
            .unwrap();
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let en = run("en");
    assert!(
        en.contains("over MCP") && en.contains("must be absolute"),
        "{en}"
    );
    let de = run("de");
    assert!(
        de.contains("über MCP") && de.contains("müssen absolut sein"),
        "{de}"
    );
}

const LUEBECK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/examples/luebeck-competition-courses"
);

/// A server on stdio with the answers on stdout read line by line on a thread.
struct Server {
    child: std::process::Child,
    stdin: Option<std::process::ChildStdin>,
    lines: std::sync::mpsc::Receiver<String>,
    /// Everything the server wrote on stderr, collected on a thread so the pipe never fills up.
    #[cfg_attr(not(all(feature = "test-stub", debug_assertions)), allow(dead_code))]
    stderr: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    #[cfg_attr(not(all(feature = "test-stub", debug_assertions)), allow(dead_code))]
    stderr_thread: Option<std::thread::JoinHandle<()>>,
    /// The id of the next request made by [`Server::call_all`].
    next: u64,
}

impl Server {
    fn start(env: &[(&str, &str)]) -> Server {
        let mut command = Command::new(env!("CARGO_BIN_EXE_freemapper-print"));
        command
            .env_remove("FREEMAPPER_PRINT_UPDATE")
            .env_remove("FREEMAPPER_PRINT_UPDATE_TEST_BASE");
        for (key, value) in env {
            command.env(key, value);
        }
        Server::start_command(command)
    }

    /// `command` with `mcp --lang en` added, without `CI` and the update switches of the environment.
    fn start_command(mut command: Command) -> Server {
        command
            .args(["mcp", "--lang", "en"])
            .env_remove("CI")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // A program copied a moment ago can be "busy" on Linux while a parallel test forks and the child still
        // holds the copy's write handle; that ends within milliseconds, so wait and try again.
        let mut tries = 0;
        let mut child = loop {
            match command.spawn() {
                Err(e) if e.raw_os_error() == Some(26) && tries < 100 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(20));
                }
                other => break other.expect("start the server"),
            }
        };
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let (send, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in stdout.lines() {
                if send.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        let mut stderr_pipe = child.stderr.take().unwrap();
        let stderr = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let collected = std::sync::Arc::clone(&stderr);
        let stderr_thread = std::thread::spawn(move || {
            let mut buffer = [0_u8; 4096];
            while let Ok(read) = stderr_pipe.read(&mut buffer) {
                if read == 0 {
                    break;
                }
                collected.lock().unwrap().extend_from_slice(&buffer[..read]);
            }
        });
        let mut server = Server {
            stdin: child.stdin.take(),
            child,
            lines,
            stderr,
            stderr_thread: Some(stderr_thread),
            next: 100,
        };
        server.send(json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" }
            }
        }));
        server.answer(1);
        server.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        server
    }

    fn send(&mut self, message: Value) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    fn answer(&mut self, id: u64) -> Value {
        loop {
            let line = self
                .lines
                .recv_timeout(Duration::from_secs(120))
                .expect("an answer within two minutes");
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == id {
                return message;
            }
        }
    }

    /// Calls a tool and returns whether it failed and the texts of its content blocks.
    fn call_all(&mut self, name: &str, arguments: Value) -> (bool, Vec<String>) {
        self.next += 1;
        let id = self.next;
        self.send(json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        }));
        let answer = self.answer(id);
        let result = &answer["result"];
        let texts = result["content"]
            .as_array()
            .unwrap_or_else(|| panic!("no content: {answer}"))
            .iter()
            .map(|block| block["text"].as_str().unwrap().to_string())
            .collect();
        (result["isError"] == true, texts)
    }

    #[cfg(all(feature = "test-stub", debug_assertions))]
    /// Closes stdin, waits for the end of the server and returns its stderr and the stdout lines not read yet.
    fn close(mut self) -> (String, Vec<String>) {
        drop(self.stdin.take());
        let deadline = Instant::now() + Duration::from_secs(30);
        while self.child.try_wait().unwrap().is_none() {
            assert!(
                Instant::now() < deadline,
                "the server did not end after EOF"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        self.stderr_thread.take().unwrap().join().unwrap();
        let stderr = String::from_utf8_lossy(&self.stderr.lock().unwrap()).into_owned();
        let rest: Vec<String> = self.lines.try_iter().collect();
        (stderr, rest)
    }

    fn call_export(&mut self, id: u64, arguments: Value) {
        self.send(json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": "export_project", "arguments": arguments }
        }));
    }
}

/// The names in `dir`, sorted.
fn names_in(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The hostile case of ADR 0040: 1000 courses of 200 controls each on a copy of the Lübeck map, all on one A3
/// layout (the same file as the unit tests in `src/mcp.rs` build).
fn hostile_project() -> tempfile::TempDir {
    let from = std::path::Path::new(LUEBECK);
    let dir = tempfile::tempdir().unwrap();
    for name in ["luebeck.omap", "freemapper.toml"] {
        std::fs::copy(from.join(name), dir.path().join(name)).unwrap();
    }
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<CourseData \
         xmlns=\"http://www.orienteering.org/datastandard/3.0\" iofVersion=\"3.0\">\n\
         <RaceCourseData><Map><Scale>4000</Scale></Map>\n\
         <Control type=\"Start\"><Id>S1</Id><MapPosition x=\"-100\" y=\"0\" unit=\"mm\"/></Control>\n",
    );
    for i in 0..200 {
        let (x, y) = (-95 + (i % 20) * 10, -70 + (i / 20) * 15);
        xml += &format!(
            "<Control type=\"Control\"><Id>{}</Id><MapPosition x=\"{x}\" y=\"{y}\" unit=\"mm\"/></Control>\n",
            100 + i
        );
    }
    xml += "<Control type=\"Finish\"><Id>F1</Id><MapPosition x=\"100\" y=\"0\" unit=\"mm\"/></Control>\n";
    for c in 0..1000_u64 {
        xml += &format!(
            "<Course><Name>K{}</Name><CourseControl type=\"Start\"><Control>S1</Control></CourseControl>",
            c + 1
        );
        let mut order: Vec<usize> = (0..200).collect();
        let mut seed = c * 7919 + 1;
        for i in (1..200).rev() {
            seed = (seed * 1_103_515_245 + 12_345) % (1 << 31);
            order.swap(i, seed as usize % (i + 1));
        }
        for k in order {
            xml += &format!(
                "<CourseControl type=\"Control\"><Control>{}</Control></CourseControl>",
                100 + k
            );
        }
        xml += "<CourseControl type=\"Finish\"><Control>F1</Control></CourseControl></Course>\n";
    }
    xml += "</RaceCourseData></CourseData>\n";
    std::fs::write(dir.path().join("hostile.xml"), xml).unwrap();
    std::fs::write(
        dir.path().join("freemapper-print.toml"),
        "format = 1\n\n[event]\ntitle = \"Hostile\"\nlang = \"en\"\n\n[sources]\n\
         map = \"luebeck.omap\"\ncourses = \"hostile.xml\"\n\n[map]\nkind = \"sprint\"\n\n\
         [[layouts]]\nid = \"a3\"\npaper = \"A3\"\nmap_frame = { crop = true }\n",
    )
    .unwrap();
    dir
}

#[test]
fn closing_stdin_during_a_long_export_ends_the_server_after_the_sheet_in_hand() {
    let dir = hostile_project();
    let out = tempfile::tempdir().unwrap();
    let mut server = Server::start(&[]);
    server.call_export(2, json!({ "project": dir.path(), "out_dir": out.path() }));
    let deadline = Instant::now() + Duration::from_secs(300);
    while !names_in(out.path()).iter().any(|n| n.ends_with(".pdf")) {
        assert!(Instant::now() < deadline, "no PDF after 300 s");
        std::thread::sleep(Duration::from_millis(20));
    }
    // The client goes away in the middle of the export.
    drop(server.stdin.take());
    let closed = Instant::now();
    let status = loop {
        if let Some(status) = server.child.try_wait().unwrap() {
            break status;
        }
        assert!(
            closed.elapsed() < Duration::from_secs(60),
            "the server still runs 60 s after EOF"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!("the server ended {:?} after EOF", closed.elapsed());
    assert!(status.success(), "{status}");
    // The export stopped long before the 1000th course, and every file it left is a whole PDF.
    let names = names_in(out.path());
    assert!((1..1000).contains(&names.len()), "{}", names.len());
    for name in &names {
        assert!(name.ends_with(".pdf"), "{name}");
        let pdf = std::fs::read(out.path().join(name)).unwrap();
        assert!(
            pdf.starts_with(b"%PDF") && pdf.trim_ascii_end().ends_with(b"%%EOF"),
            "{name}"
        );
    }
}

#[test]
fn a_full_disk_comes_back_as_a_tool_error_and_leaves_no_file() {
    let project = tempfile::tempdir().unwrap();
    for name in [
        "freemapper-print.toml",
        "berlin-viktoriapark.omap",
        "freemapper.toml",
        "training.ppen",
    ] {
        std::fs::copy(
            std::path::Path::new(VIKTORIAPARK).join(name),
            project.path().join(name),
        )
        .unwrap();
    }
    let out = tempfile::tempdir().unwrap();
    let mut server = Server::start(&[(freemapper_print::output::FAKE_FREE_SPACE_ENV, "1000")]);
    server.call_export(
        2,
        json!({ "project": project.path(), "out_dir": out.path() }),
    );
    let answer = server.answer(2);
    let result = &answer["result"];
    assert_eq!(result["isError"], true, "{answer}");
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("not enough disk space") && text.contains("Training.pdf"),
        "{text}"
    );
    assert!(names_in(out.path()).is_empty(), "no PDF, no .part");
}

fn tools_of(server: &mut Server) -> Vec<Value> {
    server.send(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }));
    server.answer(2)["result"]["tools"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn tools_list_has_the_two_update_tools() {
    let mut server = Server::start(&[]);
    let tools = tools_of(&mut server);
    let tool = |name: &str| {
        tools
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("no tool {name}"))
    };
    let check = tool("check_update");
    assert!(
        check["inputSchema"]["properties"]["lang"].is_object(),
        "{check}"
    );
    assert!(
        check["inputSchema"]["properties"]["confirm"].is_null(),
        "{check}"
    );
    let install = tool("install_update");
    assert_eq!(
        install["inputSchema"]["properties"]["confirm"]["type"], "boolean",
        "{install}"
    );
    assert!(
        install["inputSchema"]["properties"]["lang"].is_object(),
        "{install}"
    );
    assert!(
        install["inputSchema"]["required"]
            .as_array()
            .is_none_or(|r| r.is_empty()),
        "confirm is optional: {install}"
    );
    // The tools reject fields they do not know.
    let (error, texts) = server.call_all("check_update", json!({ "confirm": true }));
    assert!(error, "{texts:?}");
}

/// A source build says how to update, in both tools, as `{"message"}` and not as an error.
#[test]
fn mcp_update_tools_in_a_source_build_say_how_to_update() {
    let mut server = Server::start(&[]);
    for (tool, arguments) in [
        ("check_update", json!({})),
        ("install_update", json!({})),
        ("install_update", json!({ "confirm": true })),
    ] {
        let (error, texts) = server.call_all(tool, arguments);
        assert!(!error, "{tool}: {texts:?}");
        assert_eq!(texts.len(), 1, "{texts:?}");
        let result: Value = serde_json::from_str(&texts[0]).unwrap();
        assert_eq!(result.as_object().unwrap().len(), 1, "{result}");
        let message = result["message"].as_str().unwrap();
        assert!(message.contains("built from source"), "{message}");
        assert!(
            message.contains("https://github.com/HenryJobst/freemapper-print/releases/latest")
                && message.contains("git pull and cargo build --release --locked"),
            "{message}"
        );
    }
    let (error, texts) = server.call_all("check_update", json!({ "lang": "de" }));
    assert!(!error, "{texts:?}");
    assert!(texts[0].contains("aus dem Quellcode gebaut"), "{texts:?}");
}

#[cfg(all(feature = "test-stub", debug_assertions))]
mod update {
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use freemapper_update::{CheckRecord, RecordResult, load_record, save_record};
    use serde_json::{Value, json};

    use super::support::{MANIFEST_PATH, UpdateStub, copied_program};
    use super::{Server, VIKTORIAPARK};

    const NOTES: &str = "https://github.com/HenryJobst/freemapper-print/releases/tag/v99.0.0";

    /// `program` as a server talking to `stub`, with settings, record and home inside `dir`, so no test touches
    /// a shared folder or the home of the person running it.
    fn checking(program: &Path, stub: &UpdateStub, dir: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .env_remove("FREEMAPPER_PRINT_UPDATE")
            .env("HOME", dir.join("home"))
            .env("USERPROFILE", dir.join("home"))
            .env("FREEMAPPER_PRINT_CONFIG_DIR", dir.join("config"))
            .env("FREEMAPPER_PRINT_CACHE_DIR", dir.join("cache"))
            .env("FREEMAPPER_PRINT_UPDATE_TEST_BASE", &stub.base);
        command
    }

    fn program() -> &'static Path {
        Path::new(env!("CARGO_BIN_EXE_freemapper-print"))
    }

    fn note() -> String {
        format!(
            "Note for the person: freemapper-print 99.0.0 is available (this is {}). Ask them before calling install_update.",
            env!("CARGO_PKG_VERSION")
        )
    }

    fn wait_for_record(cache: &Path) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while load_record(&cache.join("update-check.json")).is_none() {
            assert!(Instant::now() < deadline, "no check record");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A record of a check made now that found release 99.0.0: a server started with it knows the note at once.
    fn record_99(cache: &Path) {
        std::fs::create_dir_all(cache).unwrap();
        let record = CheckRecord {
            at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64,
            by: env!("CARGO_PKG_VERSION").parse().unwrap(),
            result: RecordResult::Available {
                version: "99.0.0".parse().unwrap(),
                notes: NOTES.into(),
            },
        };
        save_record(&cache.join("update-check.json"), &record).unwrap();
    }

    /// A tool that answers without the network.
    fn cheap_call(server: &mut Server) -> (bool, Vec<String>) {
        server.call_all("project_info", json!({ "project": VIKTORIAPARK }))
    }

    fn json_of(text: &str) -> Value {
        serde_json::from_str(text).unwrap_or_else(|e| panic!("not JSON ({e}): {text}"))
    }

    #[test]
    fn check_update_reports_available_with_stub() {
        let dir = tempfile::tempdir().unwrap();
        let stub = UpdateStub::with_fixture();
        let mut command = checking(program(), &stub, dir.path());
        // Mode `off`: the server does not check by itself, so only the tool asks.
        command.env("FREEMAPPER_PRINT_UPDATE", "off");
        let mut server = Server::start_command(command);
        let (error, texts) = server.call_all("check_update", json!({}));
        assert!(!error, "{texts:?}");
        assert_eq!(texts.len(), 1, "{texts:?}");
        let result = json_of(&texts[0]);
        let current = env!("CARGO_PKG_VERSION");
        assert_eq!(result["current"], current);
        let available = &result["available"];
        assert_eq!(available["version"], "99.0.0", "{result}");
        assert_eq!(available["released"], "2026-11-20", "{result}");
        assert_eq!(available["notes"], NOTES, "{result}");
        assert!(available["size_bytes"].as_u64().unwrap() > 0, "{result}");
        assert_eq!(available["manual"], false, "{result}");
        let message = result["message"].as_str().unwrap();
        assert!(
            message.contains(&format!(
                "freemapper-print 99.0.0 is available (you have {current})"
            )),
            "{message}"
        );
        assert_eq!(
            stub.paths(),
            [
                MANIFEST_PATH.to_string(),
                format!("{MANIFEST_PATH}.minisig")
            ]
        );
        // The tool checks; it neither records nor installs.
        assert!(!dir.path().join("cache/update-check.json").exists());
        assert!(!stub.asked_for_an_asset());
    }

    #[test]
    fn check_update_answers_in_the_language_of_the_call() {
        let dir = tempfile::tempdir().unwrap();
        let stub = UpdateStub::with_fixture();
        let mut command = checking(program(), &stub, dir.path());
        command.env("FREEMAPPER_PRINT_UPDATE", "off");
        let mut server = Server::start_command(command);
        let (_, texts) = server.call_all("check_update", json!({ "lang": "de" }));
        let result = json_of(&texts[0]);
        assert!(
            result["message"]
                .as_str()
                .unwrap()
                .contains("ist verfügbar"),
            "{result}"
        );
    }

    #[test]
    fn install_update_needs_confirm_true() {
        let dir = tempfile::tempdir().unwrap();
        let stub = UpdateStub::with_fixture();
        let mut command = checking(program(), &stub, dir.path());
        command.env("FREEMAPPER_PRINT_UPDATE", "off");
        let mut server = Server::start_command(command);
        for arguments in [json!({}), json!({ "confirm": false })] {
            let (error, texts) = server.call_all("install_update", arguments.clone());
            assert!(error, "{arguments}: {texts:?}");
            assert_eq!(
                texts,
                [
                    "Nothing was installed. Ask the person first, then call install_update with confirm: true once they agree."
                ],
                "{arguments}"
            );
        }
        assert!(stub.paths().is_empty(), "{:?}", stub.paths());
    }

    #[test]
    fn first_tool_result_carries_the_note_once() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache");
        let stub = UpdateStub::with_fixture();
        let mut server = Server::start_command(checking(program(), &stub, dir.path()));
        wait_for_record(&cache);
        // The tool's own result first, then the note, and only on the first result that follows the news.
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let (error, texts) = cheap_call(&mut server);
            assert!(!error, "{texts:?}");
            assert!(texts[0].contains("\"title\""), "{texts:?}");
            if texts.len() == 2 {
                assert_eq!(texts[1], note());
                break;
            }
            assert!(Instant::now() < deadline, "no note");
            std::thread::sleep(Duration::from_millis(20));
        }
        for _ in 0..2 {
            let (_, texts) = cheap_call(&mut server);
            assert_eq!(texts.len(), 1, "{texts:?}");
        }
        let (stderr, rest) = server.close();
        assert_eq!((stderr.as_str(), rest.len()), ("", 0), "{rest:?}");
        assert_eq!(stub.paths().len(), 2);

        // A server started later the same day does not ask again; the record tells it, at once.
        let mut server = Server::start_command(checking(program(), &stub, dir.path()));
        let (_, texts) = cheap_call(&mut server);
        assert_eq!(texts.get(1), Some(&note()), "{texts:?}");
        let (_, texts) = cheap_call(&mut server);
        assert_eq!(texts.len(), 1, "{texts:?}");
        assert_eq!(stub.paths().len(), 2);

        // check_update gives the news itself; no note follows it.
        let mut server = Server::start_command(checking(program(), &stub, dir.path()));
        let (error, texts) = server.call_all("check_update", json!({}));
        assert!(!error, "{texts:?}");
        assert_eq!(texts.len(), 1, "{texts:?}");
        let (_, texts) = cheap_call(&mut server);
        assert_eq!(texts.len(), 1, "{texts:?}");
    }

    /// An update tool that fails gives no news, so the note stays for the next result.
    #[test]
    fn a_failed_update_tool_keeps_the_note() {
        let dir = tempfile::tempdir().unwrap();
        record_99(&dir.path().join("cache"));
        let stub = UpdateStub::with_fixture();
        let mut server = Server::start_command(checking(program(), &stub, dir.path()));
        let (error, texts) = server.call_all("install_update", json!({}));
        assert!(error, "{texts:?}");
        assert_eq!(texts.len(), 1, "{texts:?}");
        let (_, texts) = cheap_call(&mut server);
        assert_eq!(texts.get(1), Some(&note()), "{texts:?}");
        assert!(stub.paths().is_empty(), "{:?}", stub.paths());
    }

    /// The server asks and notes, but never installs, also in mode `install`.
    #[test]
    fn mcp_never_installs_in_install_mode() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache");
        let folder = dir.path().join("bin");
        std::fs::create_dir(&folder).unwrap();
        let copy = copied_program(&folder);
        let stub = UpdateStub::with_fixture();
        let mut command = checking(&copy, &stub, dir.path());
        command.env("FREEMAPPER_PRINT_UPDATE", "install");
        let mut server = Server::start_command(command);
        wait_for_record(&cache);
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let (_, texts) = cheap_call(&mut server);
            if texts.len() == 2 {
                assert_eq!(texts[1], note());
                break;
            }
            assert!(Instant::now() < deadline, "no note");
            std::thread::sleep(Duration::from_millis(20));
        }
        let (stderr, rest) = server.close();
        assert_eq!((stderr.as_str(), rest.len()), ("", 0), "{rest:?}");
        assert!(!stub.asked_for_an_asset(), "{:?}", stub.paths());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    }

    /// With an update known the server's stdout is still only JSON-RPC, and nothing goes to stderr.
    #[test]
    fn stdout_stays_json_rpc_with_an_update_known() {
        let dir = tempfile::tempdir().unwrap();
        record_99(&dir.path().join("cache"));
        let stub = UpdateStub::with_fixture();
        let mut command = checking(program(), &stub, dir.path());
        command.env("FREEMAPPER_PRINT_UPDATE", "install");
        let mut server = Server::start_command(command);
        let (_, texts) = cheap_call(&mut server);
        assert_eq!(texts.get(1), Some(&note()), "{texts:?}");
        let (stderr, rest) = server.close();
        assert_eq!(stderr, "");
        for line in rest {
            let message = json_of(&line);
            assert_eq!(message["jsonrpc"], "2.0", "{line}");
        }
        assert!(stub.paths().is_empty(), "{:?}", stub.paths());
    }

    /// A release that the self-update cannot install gets a note that says so, with the link.
    #[test]
    fn a_release_that_needs_a_manual_install_gets_its_own_note() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache");
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/update");
        let stub = UpdateStub::serving(
            std::fs::read(fixtures.join("manifest-99-manual.json")).unwrap(),
            std::fs::read(fixtures.join("manifest-99-manual.json.minisig")).unwrap(),
            Vec::new(),
        );
        let mut server = Server::start_command(checking(program(), &stub, dir.path()));
        wait_for_record(&cache);
        let deadline = Instant::now() + Duration::from_secs(20);
        let note = loop {
            let (_, texts) = cheap_call(&mut server);
            if let Some(note) = texts.get(1) {
                break note.clone();
            }
            assert!(Instant::now() < deadline, "no note");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!(
            note.starts_with("Note for the person: freemapper-print 99.0.0 is available")
                && note.contains("install_update cannot install it"),
            "{note}"
        );
        let (_, texts) = server.call_all("check_update", json!({}));
        let result = json_of(&texts[0]);
        assert_eq!(result["available"]["manual"], true, "{result}");
        assert!(result["available"]["released"].is_null(), "{result}");
        assert!(result["available"]["size_bytes"].is_null(), "{result}");
    }

    /// The whole install over a copy of the program, through the tool.
    #[test]
    #[cfg(unix)]
    fn install_update_with_confirm_installs_and_asks_for_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("bin");
        let work = dir.path().join("work");
        std::fs::create_dir(&folder).unwrap();
        std::fs::create_dir(&work).unwrap();
        let program = copied_program(&folder);
        let Some(stub) = super::support::installable_release(&work) else {
            eprintln!(
                "SKIPPED install_update_with_confirm_installs_and_asks_for_a_restart: no minisign"
            );
            return;
        };
        let mut command = checking(&program, &stub, dir.path());
        command.env("FREEMAPPER_PRINT_UPDATE", "off");
        let mut server = Server::start_command(command);
        let (error, texts) = server.call_all("install_update", json!({ "confirm": true }));
        assert!(!error, "{texts:?}");
        assert_eq!(texts.len(), 1, "{texts:?}");
        let result = json_of(&texts[0]);
        let current = env!("CARGO_PKG_VERSION");
        assert_eq!(result["from"], current, "{result}");
        assert_eq!(result["installed"], "99.0.0", "{result}");
        assert_eq!(result["notes"], NOTES, "{result}");
        let message = result["message"].as_str().unwrap();
        assert!(
            message.contains(&format!(
                "freemapper-print updated from {current} to 99.0.0"
            )),
            "{message}"
        );
        assert!(
            message.ends_with(
                "Restart the freemapper-print MCP server now; it still runs the old version."
            ),
            "{message}"
        );
        let output = Command::new(&program).arg("--version").output().unwrap();
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            "freemapper-print 99.0.0"
        );
        let (stderr, rest) = server.close();
        assert_eq!(stderr, "");
        assert!(rest.is_empty(), "{rest:?}");
    }
}

// ---- descriptions and the MCP tools: the same input gives the same answer ----

/// A copy of the Viktoriapark example in a temporary folder.
fn viktoriapark_copy() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in [
        "freemapper-print.toml",
        "berlin-viktoriapark.omap",
        "freemapper.toml",
        "training.ppen",
    ] {
        std::fs::copy(
            std::path::Path::new(VIKTORIAPARK).join(name),
            dir.path().join(name),
        )
        .unwrap();
    }
    dir
}

/// `freemapper-print descriptions …` in English: the exit code, stdout and stderr.
fn descriptions_cli(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_freemapper-print"))
        .env("FREEMAPPER_LANG", "en")
        .env("FREEMAPPER_PRINT_UPDATE", "off")
        .env("LANG", "C")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .arg("descriptions")
        .args(args)
        .output()
        .expect("run binary");
    (
        o.status.code().unwrap(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// The lines `descriptions list` prints, put together from the result of `list_descriptions`: each course's line,
/// then the messages of its notes.
fn list_lines(result: &Value) -> String {
    let mut out = String::new();
    for (i, course) in result["courses"].as_array().unwrap().iter().enumerate() {
        out += result["messages"][i].as_str().unwrap();
        out += "\n";
        for note in course["notes"].as_array().unwrap() {
            out += note["message"].as_str().unwrap();
            out += "\n";
        }
    }
    out
}

#[test]
fn descriptions_and_the_mcp_tools_give_the_same_answers() {
    // The CLI works on one copy, the server on another; the texts differ only in the folder.
    let (cli_dir, mcp_dir) = (viktoriapark_copy(), viktoriapark_copy());
    let (c, m) = (
        cli_dir.path().to_str().unwrap(),
        mcp_dir.path().to_str().unwrap(),
    );
    let file = |dir: &tempfile::TempDir| {
        std::fs::read_to_string(dir.path().join("freemapper-print.toml")).unwrap()
    };
    let mut server = Server::start(&[]);
    let mut call = |name: &str, mut args: Value| {
        args["project"] = json!(m);
        let (error, texts) = server.call_all(name, args);
        // On Windows the folder is escaped in the JSON the tool returns (`\\` for `\`).
        let escaped = |s: &str| s.replace('\\', "\\\\");
        (
            error,
            texts[0].replace(&escaped(m), &escaped(c)).replace(m, c),
        )
    };
    // The same message, with "Run check" for the tool's "Call check_project".
    let tool_words = |s: &str| s.replace("Call check_project", "Run check");
    let list = |call: &mut dyn FnMut(&str, Value) -> (bool, String)| {
        let (code, out, err) = descriptions_cli(&["list", c]);
        assert_eq!(code, 0, "{err}");
        let (error, text) = call("list_descriptions", json!({}));
        assert!(!error, "{text}");
        let result: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(out, list_lines(&result));
        result
    };

    // Without a row: the layout decides, in both.
    let result = list(&mut call);
    assert!(result["courses"][0]["row"].is_null(), "{result}");

    // Wrong input: exit 2 on the command line, a tool error over MCP, and the file stays.
    let refusals: [(&[&str], Value, Option<&str>); 5] = [
        (
            &["set", c, "--course", "Nope"],
            json!({ "course": "Nope" }),
            None,
        ),
        (
            &["set", c, "--course", "Training", "--cell-mm", "11"],
            json!({ "course": "Training", "cell_mm": 11 }),
            Some("4 to 10"),
        ),
        (
            &["set", c, "--course", "Training", "--at", "middle:1,1"],
            json!({ "course": "Training", "at": "middle:1,1" }),
            Some("\"middle:1,1\""),
        ),
        (
            &["accept", c, "--course", "Training"],
            json!({ "course": "Training", "accept": true }),
            Some("no placement row for course \"Training\""),
        ),
        (
            &["accept", c, "--course", "Training", "--dry-run"],
            json!({ "course": "Training", "accept": true, "dry_run": true }),
            Some("no placement row for course \"Training\""),
        ),
    ];
    for (cli_args, mcp_args, part) in refusals {
        let (code, _, err) = descriptions_cli(cli_args);
        let (error, text) = call("set_description_placement", mcp_args.clone());
        assert_eq!(code, 2, "{cli_args:?}: {err}");
        assert!(error, "{mcp_args}: {text}");
        match part {
            // The tool's wording names its fields; both name the same thing.
            Some(part) => assert!(err.contains(part) && text.contains(part), "{err} / {text}"),
            None => assert_eq!(err.trim_end().trim_start_matches("Error: "), text, "{err}"),
        }
    }
    assert_eq!(file(&cli_dir), file(&mcp_dir));

    // A dry run: the same message and row, and nothing written.
    let before = file(&cli_dir);
    let (code, _, err) = descriptions_cli(&[
        "set",
        c,
        "--course",
        "Training",
        "--at",
        "top-right:5,5:frame",
        "--fallback",
        "omit",
        "--cell-mm",
        "5",
        "--dry-run",
    ]);
    assert_eq!(code, 0, "{err}");
    let (error, text) = call(
        "set_description_placement",
        json!({ "course": "Training", "at": "top-right:5,5:frame", "fallback": "omit",
                "cell_mm": 5, "dry_run": true }),
    );
    assert!(!error, "{text}");
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(err.trim_end(), result["messages"][0]);
    assert_eq!(result["change"], "added");
    assert_eq!(
        result["row"]["at"],
        json!({ "to": "map_frame", "corner": "top_right", "offset_mm": [5.0, 5.0] })
    );
    assert_eq!((file(&cli_dir), file(&mcp_dir)), (before.clone(), before));

    // A row written: the same file, the same message.
    let (code, _, err) = descriptions_cli(&[
        "set",
        c,
        "--course",
        "Training",
        "--at",
        "auto",
        "--fallback",
        "back",
    ]);
    assert_eq!(code, 0, "{err}");
    let (error, text) = call(
        "set_description_placement",
        json!({ "course": "Training", "at": "auto", "fallback": "back" }),
    );
    assert!(!error, "{text}");
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        err.trim_end(),
        tool_words(result["messages"][0].as_str().unwrap())
    );
    assert_eq!(file(&cli_dir), file(&mcp_dir));

    // The automatic spot: the same list, and the same box as check_project reports.
    let result = list(&mut call);
    let placed = &result["courses"][0]["placed"];
    assert_eq!(placed["auto"], true, "{result}");
    let (_, text) = call("check_project", json!({}));
    let check: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(&check["courses"][0]["description"], placed);

    // Accept as a dry run, then for real.
    let before = file(&cli_dir);
    let (code, _, err) = descriptions_cli(&["accept", c, "--course", "Training", "--dry-run"]);
    assert_eq!(code, 0, "{err}");
    let (error, text) = call(
        "set_description_placement",
        json!({ "course": "Training", "accept": true, "dry_run": true }),
    );
    assert!(!error, "{text}");
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(err.trim_end(), result["messages"][0]);
    assert_eq!((file(&cli_dir), file(&mcp_dir)), (before.clone(), before));
    let (code, _, err) = descriptions_cli(&["accept", c, "--course", "Training"]);
    assert_eq!(code, 0, "{err}");
    let (error, text) = call(
        "set_description_placement",
        json!({ "course": "Training", "accept": true }),
    );
    assert!(!error, "{text}");
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        err.trim_end(),
        tool_words(result["messages"][0].as_str().unwrap())
    );
    assert_eq!(file(&cli_dir), file(&mcp_dir));
    list(&mut call);
    // Nothing more to accept: exit 2 and a tool error, in the same words.
    let (code, _, err) = descriptions_cli(&["accept", c, "--course", "Training"]);
    let (error, text) = call(
        "set_description_placement",
        json!({ "course": "Training", "accept": true }),
    );
    assert_eq!(code, 2, "{err}");
    assert!(error && text.contains("fixed already"), "{text}");
    assert_eq!(err.trim_end().trim_start_matches("Error: "), text);

    // The anchor object of the tool and the --at text write the same row.
    let (code, _, err) =
        descriptions_cli(&["set", c, "--course", "Training", "--at", "bottom_left:3,4"]);
    assert_eq!(code, 0, "{err}");
    let (error, text) = call(
        "set_description_placement",
        json!({ "course": "Training",
                "at": { "to": "page", "corner": "bottom_left", "offset_mm": [3, 4] } }),
    );
    assert!(!error, "{text}");
    assert_eq!(file(&cli_dir), file(&mcp_dir));
    list(&mut call);
}

// ---- update_project and `init --update`: the same input gives the same answer ----

/// `freemapper-print <args>` in English: the exit code, stdout and stderr.
fn cli(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_freemapper-print"))
        .env("FREEMAPPER_LANG", "en")
        .env("FREEMAPPER_PRINT_UPDATE", "off")
        .env("LANG", "C")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .args(args)
        .output()
        .expect("run binary");
    (
        o.status.code().unwrap(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// A copy of the project `tests/fixtures/projects/update-luebeck` in a temporary folder, with the Luebeck map and
/// its Purple Pen file next to it. The layout `a4-5000` and the assignment of "Lang" are missing, so an update has
/// something to add. `with_courses` false leaves `[sources] courses` out.
fn update_project_copy(with_courses: bool) -> tempfile::TempDir {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(
        root.join("../../tests/fixtures/maps/luebeck.omap"),
        dir.path().join("luebeck.omap"),
    )
    .unwrap();
    std::fs::copy(
        root.join("../freemapper-print/tests/fixtures/courses/luebeck-sheets.ppen"),
        dir.path().join("luebeck.ppen"),
    )
    .unwrap();
    let text = std::fs::read_to_string(
        root.join("../../tests/fixtures/projects/update-luebeck/freemapper-print.toml"),
    )
    .unwrap();
    let text = if with_courses {
        text
    } else {
        let line = "courses = \"luebeck.ppen\"\n";
        assert!(text.contains(line));
        text.replace(line, "")
    };
    std::fs::write(dir.path().join("freemapper-print.toml"), text).unwrap();
    dir
}

/// The tool's wording for the command line's, in the lines both print.
fn tool_words(text: &str) -> String {
    text.replace(" check reports", " check_project reports")
}

/// Both the command line and the tool update a copy of the project; each step compares what they print and write.
struct UpdatePair {
    cli_dir: tempfile::TempDir,
    mcp_dir: tempfile::TempDir,
    server: Server,
}

impl UpdatePair {
    fn new(with_courses: bool) -> UpdatePair {
        UpdatePair {
            cli_dir: update_project_copy(with_courses),
            mcp_dir: update_project_copy(with_courses),
            server: Server::start(&[]),
        }
    }

    fn file(dir: &tempfile::TempDir) -> String {
        std::fs::read_to_string(dir.path().join("freemapper-print.toml")).unwrap()
    }

    fn files(&self) -> (String, String) {
        (Self::file(&self.cli_dir), Self::file(&self.mcp_dir))
    }

    /// `init --update` and `update_project` on the two copies: the exit code and stderr of the command, its
    /// stdout lines, and the tool's error flag and text (the folder of the command's copy for its own).
    fn run(
        &mut self,
        courses: Option<&str>,
        dry_run: bool,
    ) -> (i32, String, Vec<String>, bool, String) {
        let c = self.cli_dir.path().to_str().unwrap().to_string();
        let m = self.mcp_dir.path().to_str().unwrap().to_string();
        let mut args = vec!["init", &c, "--update"];
        let given = courses.map(|name| {
            (
                self.cli_dir.path().join(name).to_str().unwrap().to_string(),
                self.mcp_dir.path().join(name).to_str().unwrap().to_string(),
            )
        });
        if let Some((cli_path, _)) = &given {
            args.extend(["--courses", cli_path]);
        }
        if dry_run {
            args.push("--dry-run");
        }
        let (code, out, err) = cli(&args);
        let mut arguments = json!({ "project": m, "dry_run": dry_run });
        if let Some((_, mcp_path)) = &given {
            arguments["courses"] = json!(mcp_path);
        }
        let (error, texts) = self.server.call_all("update_project", arguments);
        let escaped = |s: &str| s.replace('\\', "\\\\");
        let text = texts[0].replace(&escaped(&m), &escaped(&c)).replace(&m, &c);
        let lines = out.lines().map(String::from).collect();
        (code, err, lines, error, text)
    }
}

/// The `messages` of a tool result.
fn messages_of(result: &Value) -> Vec<String> {
    result["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn update_project_matches_command_line() {
    let mut pair = UpdatePair::new(true);
    let before = pair.files().0;

    // A dry run: the progress line of stderr first, then the lines of stdout, and nothing written.
    let (code, err, lines, error, text) = pair.run(None, true);
    assert_eq!(code, 0, "{err}");
    assert!(!error, "{text}");
    let result: Value = serde_json::from_str(&text).unwrap();
    let progress: Vec<&str> = err.lines().filter(|l| l.contains("luebeck.ppen")).collect();
    assert_eq!(progress.len(), 1, "{err}");
    let expected: Vec<String> = progress
        .iter()
        .map(|l| l.to_string())
        .chain(lines.iter().map(|l| tool_words(l)))
        .collect();
    assert_eq!(expected, messages_of(&result), "{result}");
    assert_eq!(result["written"], false);
    assert_eq!(result["layouts_added"][0]["id"], "a4-5000");
    assert_eq!(
        result["assignments_added"],
        json!([{"course": "Lang", "layout": "a4-5000"}])
    );
    assert_eq!(result["present"], 2);
    assert_eq!(result["stale"], json!([]));
    assert_eq!(pair.files(), (before.clone(), before.clone()));

    // For real: the same file and lines. The next step names the tool, not the command.
    let (code, err, lines, error, text) = pair.run(None, false);
    assert_eq!(code, 0, "{err}");
    assert!(!error, "{text}");
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(result["written"], true);
    let tool = messages_of(&result);
    assert_eq!(tool[0], progress[0]);
    let (tool_lines, cli_lines) = (&tool[1..], lines.as_slice());
    assert_eq!(cli_lines.len(), tool_lines.len(), "{lines:?} / {tool:?}");
    let last = cli_lines.len() - 1;
    for (cli_line, tool_line) in cli_lines[..last].iter().zip(tool_lines) {
        assert_eq!(&tool_words(cli_line), tool_line);
    }
    assert!(cli_lines[last].starts_with("Run freemapper-print check"));
    assert!(tool_lines[last].starts_with("Call check_project"));
    let (cli_file, mcp_file) = pair.files();
    assert_eq!(cli_file, mcp_file);
    assert_ne!(cli_file, before);

    // Nothing new: the same line, nothing written.
    let (code, err, lines, error, text) = pair.run(None, false);
    assert_eq!(code, 0, "{err}");
    assert!(!error, "{text}");
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(result["written"], false);
    assert_eq!(messages_of(&result)[1..], lines);
    assert_eq!(pair.files(), (cli_file.clone(), cli_file));

    // A course file the project does not use: exit 2 and a tool error in the same words.
    for dir in [&pair.cli_dir, &pair.mcp_dir] {
        std::fs::write(dir.path().join("other.ppen"), "x").unwrap();
    }
    let (code, err, _, error, text) = pair.run(Some("other.ppen"), false);
    assert_eq!(code, 2, "{err}");
    assert!(error, "{text}");
    assert_eq!(
        tool_words(err.trim_end().trim_start_matches("Error: ")),
        text
    );
    assert!(!text.contains("--"), "{text}");
    assert_eq!(pair.files().0, pair.files().1);
}

#[test]
fn update_project_takes_the_courses_into_a_project_without_them() {
    let mut pair = UpdatePair::new(false);
    // Without a course file anywhere: exit 2 and a tool error in the same words.
    let (code, err, _, error, text) = pair.run(None, false);
    assert_eq!(code, 2, "{err}");
    assert!(error, "{text}");
    assert!(err.contains("pass one with --courses"), "{err}");
    assert!(text.contains("give one as courses"), "{text}");
    assert!(!text.contains("--"), "{text}");
    // With one: it goes into `[sources]` and the same things are added.
    let (code, err, lines, error, text) = pair.run(Some("luebeck.ppen"), false);
    assert_eq!(code, 0, "{err}");
    assert!(!error, "{text}");
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(result["written"], true);
    assert_eq!(result["sources_added"], "luebeck.ppen");
    assert_eq!(
        result["assignments_added"][0],
        json!({"course": "Lang", "layout": "a4-5000"})
    );
    let tool = messages_of(&result);
    assert_eq!(tool.len(), lines.len() + 1, "{lines:?} / {tool:?}");
    let (cli_file, mcp_file) = pair.files();
    assert_eq!(cli_file, mcp_file);
    assert!(
        cli_file.contains("courses = \"luebeck.ppen\""),
        "{cli_file}"
    );
}

// ---- course variations ----

const VARIATION_FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../freemapper-print/tests/fixtures/courses"
);
const LUEBECK_MAP: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/maps/luebeck.omap"
);

/// A project on the Lübeck map with the course file `luebeck-variations.ppen` (`Kurz`, `Gabel` with codes A and B,
/// `Schleife` with six), one layout `a4` and `rows` after it.
fn variation_project(rows: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(LUEBECK_MAP, dir.path().join("luebeck.omap")).unwrap();
    std::fs::copy(
        std::path::Path::new(VARIATION_FIXTURES).join("luebeck-variations.ppen"),
        dir.path().join("courses.ppen"),
    )
    .unwrap();
    std::fs::write(
        dir.path().join("freemapper-print.toml"),
        format!(
            "format = 1\n[event]\ntitle = \"Staffel\"\n[sources]\nmap = \"luebeck.omap\"\n\
             courses = \"courses.ppen\"\n[map]\nkind = \"sprint\"\n[[layouts]]\nid = \"a4\"\n{rows}"
        ),
    )
    .unwrap();
    dir
}

fn json_text(texts: &[String]) -> Value {
    serde_json::from_str(&texts[0]).unwrap_or_else(|e| panic!("{e}: {texts:?}"))
}

#[test]
fn export_project_variants_writes_what_the_cli_writes() {
    let cli = variation_project("");
    let cli_out = cli.path().join("out");
    std::fs::create_dir(&cli_out).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_freemapper-print"))
        .env("FREEMAPPER_PRINT_UPDATE", "off")
        .args(["--lang", "en", "export"])
        .arg(cli.path())
        .arg("--out-dir")
        .arg(&cli_out)
        .args(["--course", "Gabel", "--variant", "B", "--variant", "A"])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));

    let mcp = variation_project("");
    let mcp_out = mcp.path().join("out");
    std::fs::create_dir(&mcp_out).unwrap();
    let mut server = Server::start(&[]);
    let (error, texts) = server.call_all(
        "export_project",
        json!({
            "project": mcp.path(), "out_dir": mcp_out,
            "courses": ["Gabel"], "variants": ["B", "A"]
        }),
    );
    assert!(!error, "{texts:?}");
    assert_eq!(names_in(&mcp_out), ["Gabel A.pdf", "Gabel B.pdf"]);
    assert_eq!(names_in(&mcp_out), names_in(&cli_out));
    for name in names_in(&mcp_out) {
        assert_eq!(
            std::fs::read(mcp_out.join(&name)).unwrap(),
            std::fs::read(cli_out.join(&name)).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn export_project_variants_mean_the_course_given() {
    // Another course with forks is called `Gabel A`, without a choice and with one.
    let row = "[[assignments]]\ncourse = \"Gabel A\"\nlayout = \"a4\"\nvariations = [\"CAB\"]\n";
    let mut server = Server::start(&[]);
    for rows in ["", row] {
        let dir = variation_project(rows);
        let file = dir.path().join("courses.ppen");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.matches("<name>Schleife<").count(), 1);
        std::fs::write(&file, text.replace("<name>Schleife<", "<name>Gabel A<")).unwrap();
        let out = dir.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let (error, texts) = server.call_all(
            "export_project",
            json!({
                "project": dir.path(), "out_dir": out, "courses": ["Gabel"], "variants": ["A"]
            }),
        );
        assert!(!error, "{texts:?}");
        assert_eq!(names_in(&out), ["Gabel A.pdf"]);
    }
}

#[test]
fn export_project_variants_refused_like_the_cli() {
    let dir = variation_project("");
    let out = dir.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let mut server = Server::start(&[]);
    let mut call = |courses: Value, variants: Value| {
        let (error, texts) = server.call_all(
            "export_project",
            json!({
                "project": dir.path(), "out_dir": out,
                "courses": courses, "variants": variants
            }),
        );
        assert!(error, "{texts:?}");
        texts.join(" ")
    };
    // An unknown code: the CLI's sentence, naming the tool parameter, not the flag.
    let unknown = call(json!(["Schleife"]), json!(["abc"]));
    assert!(
        unknown.contains("course \"Schleife\" has no variation abc; valid codes include"),
        "{unknown}"
    );
    assert!(!unknown.contains("--variant"), "{unknown}");
    // Two courses with variants.
    let two = call(json!(["Gabel", "Kurz"]), json!(["A"]));
    assert!(
        two.contains("variants needs exactly one entry in courses"),
        "{two}"
    );
    assert!(!two.contains("--"), "{two}");
    // A plain course.
    let plain = call(json!(["Kurz"]), json!(["A"]));
    assert!(plain.contains("for variants"), "{plain}");
    assert!(!plain.contains("--"), "{plain}");
    // A course with variations and no choice.
    let nothing = call(json!(["Schleife"]), json!([]));
    assert!(nothing.contains("Give variants"), "{nothing}");
    assert!(!nothing.contains("--"), "{nothing}");
    assert!(names_in(&out).is_empty());
}

#[test]
fn list_courses_has_variation_courses() {
    let dir = variation_project("");
    let mut server = Server::start(&[]);
    let (error, texts) = server.call_all("list_courses", json!({ "project": dir.path() }));
    assert!(!error, "{texts:?}");
    let result = json_text(&texts);
    let schleife = result["variation_courses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["course"] == "Schleife")
        .unwrap_or_else(|| panic!("{result}"));
    assert_eq!(schleife["count"], 6);
    assert!(schleife["first_codes"].as_array().unwrap().len() <= 10);
    assert_eq!(schleife["chosen"], json!([]));
    assert!(result.get("more_variation_courses").is_none(), "{result}");
    // project_info says the same.
    let (error, texts) = server.call_all("project_info", json!({ "project": dir.path() }));
    assert!(!error, "{texts:?}");
    assert_eq!(
        json_text(&texts)["variation_courses"],
        result["variation_courses"]
    );
}

#[test]
fn check_project_has_variations_and_error_notes() {
    let dir = variation_project(
        "[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nvariations = [\"C\"]\n",
    );
    let mut server = Server::start(&[]);
    let (error, texts) = server.call_all("check_project", json!({ "project": dir.path() }));
    assert!(!error, "{texts:?}");
    let doc = json_text(&texts);
    assert_eq!(doc["variations"][0]["course"], "Gabel");
    assert_eq!(doc["variations"][0]["count"], 2);
    assert_eq!(doc["variations"][1]["course"], "Schleife");
    assert_eq!(doc["needs_attention"], true);
    let notes = doc["course_file"].as_array().unwrap();
    let find = |kind: &str| {
        notes
            .iter()
            .find(|n| n["kind"] == kind)
            .unwrap_or_else(|| panic!("no {kind} in {doc}"))
    };
    assert_eq!(find("variation_unknown")["severity"], "error");
    assert_eq!(find("variation_unknown")["course"], "Gabel");
    let unchosen = find("course_variations");
    assert_eq!(unchosen["severity"], "warning");
    // The agent reads the tool, not the flag.
    let message = unchosen["message"].as_str().unwrap();
    assert!(message.contains("export_project"), "{message}");
    assert!(!message.contains("--variant"), "{message}");
}

#[test]
fn set_variations_writes_the_choice_that_check_project_reads() {
    let dir = variation_project("");
    let mut server = Server::start(&[]);
    let (error, texts) = server.call_all(
        "set_variations",
        json!({ "project": dir.path(), "course": "Gabel", "codes": ["B", "A"] }),
    );
    assert!(!error, "{texts:?}");
    let result = json_text(&texts);
    assert_eq!(result["change"], "added");
    assert_eq!(result["assignment"]["variations"], json!(["B", "A"]));
    let (error, texts) = server.call_all(
        "set_variations",
        json!({ "project": dir.path(), "course": "Schleife", "codes": ["CAB"] }),
    );
    assert!(!error, "{texts:?}");
    let (error, texts) = server.call_all("check_project", json!({ "project": dir.path() }));
    assert!(!error, "{texts:?}");
    let doc = json_text(&texts);
    assert_eq!(doc["variations"][0]["chosen"], json!(["B", "A"]));
    assert_eq!(doc["variations"][1]["chosen"], json!(["CAB"]));
    let kinds: Vec<&str> = doc["course_file"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["kind"].as_str().unwrap())
        .collect();
    assert!(!kinds.contains(&"course_variations"), "{doc}");
}

#[test]
fn set_variations_refuses_codes_the_course_cannot_print() {
    let dir = variation_project("");
    let before = std::fs::read_to_string(dir.path().join("freemapper-print.toml")).unwrap();
    let mut server = Server::start(&[]);
    let mut call = |course: &str, codes: Value| {
        let (error, texts) = server.call_all(
            "set_variations",
            json!({ "project": dir.path(), "course": course, "codes": codes }),
        );
        assert!(error, "{texts:?}");
        texts.join(" ")
    };
    let plain = call("Kurz", json!(["A"]));
    assert!(
        plain.contains("course \"Kurz\" has no forks or loops, so it has no variations to choose"),
        "{plain}"
    );
    let unknown = call("Gabel", json!(["C"]));
    assert!(unknown.contains("has no variation C"), "{unknown}");
    let empty = call("Gabel", json!([""]));
    assert!(empty.contains("a variation code is empty"), "{empty}");
    for message in [plain, unknown, empty] {
        assert!(
            !message.contains("--") && !message.contains("for variants"),
            "{message}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(dir.path().join("freemapper-print.toml")).unwrap(),
        before
    );
}

#[test]
fn export_project_refuses_too_many_variants_and_variants_with_layouts() {
    let dir = variation_project("");
    let out = dir.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let mut server = Server::start(&[]);
    let codes: Vec<String> = (0..501).map(|i| format!("A{i}")).collect();
    let (error, texts) = server.call_all(
        "export_project",
        json!({
            "project": dir.path(), "out_dir": out,
            "courses": ["Schleife"], "variants": codes
        }),
    );
    assert!(error, "{texts:?}");
    let message = texts.join(" ");
    assert!(
        message.contains("variants asks for 501 variations of course \"Schleife\""),
        "{message}"
    );
    assert!(!message.contains("--variant"), "{message}");
    // variants with layouts and no courses would export the layouts and drop the variants.
    let (error, texts) = server.call_all(
        "export_project",
        json!({
            "project": dir.path(), "out_dir": out,
            "layouts": ["a4"], "variants": ["A"]
        }),
    );
    assert!(error, "{texts:?}");
    let message = texts.join(" ");
    assert!(message.contains("variants"), "{message}");
    assert!(names_in(&out).is_empty(), "{:?}", names_in(&out));
}

// ---- the parts of a course ----

/// [`variation_project`] on `luebeck-parts.ppen`, whose course `Wechsel-2` is called `Andere` here, so that the name
/// means part 2 of `Wechsel`.
fn parts_project(rows: &str) -> tempfile::TempDir {
    let dir = variation_project(rows);
    let fixture = std::path::Path::new(VARIATION_FIXTURES).join("luebeck-parts.ppen");
    let text = std::fs::read_to_string(fixture).unwrap();
    let text = text.replace("<name>Wechsel-2<", "<name>Andere<");
    std::fs::write(dir.path().join("courses.ppen"), text).unwrap();
    dir
}

const MASK_M: &str = "[[masks]]\nid = \"m\"\npolygons = [[[[0, 0], [9, 0], [9, 9], [0, 9]]]]\n";

#[test]
fn assign_mask_writes_the_row_of_a_course_or_a_part() {
    let row = "[[assignments]] # by hand\ncourse = \"Wechsel\"\nlayout = \"a4\"\nmask = \"m\"\n";
    let dir = parts_project(&format!("{MASK_M}{row}"));
    let file = || std::fs::read_to_string(dir.path().join("freemapper-print.toml")).unwrap();
    let before = file();
    let mut server = Server::start(&[]);
    let mut assign = |course: &str, mask: Value| {
        let args = json!({ "project": dir.path(), "course": course, "mask": mask });
        let (error, texts) = server.call_all("assign_mask", args);
        assert!(!error, "{texts:?}");
        json_text(&texts)
    };
    // Without a mask the part prints without the course's.
    let result = assign("Wechsel-2", Value::Null);
    assert_eq!(result["change"], "added");
    assert_eq!(result["assignment"]["part"], 2);
    let part = "[[assignments]]\ncourse = \"Wechsel\"\npart = 2\nlayout = \"a4\"\n";
    let text = file();
    assert!(text.starts_with(&before), "{text}");
    assert!(text.ends_with(&format!("{part}no_mask = true\n")), "{text}");
    // A mask takes `no_mask` away again.
    assert_eq!(assign("Wechsel-2", json!("m"))["change"], "changed");
    let text = file();
    assert!(text.starts_with(&before), "{text}");
    assert!(!text.contains("no_mask"), "{text}");
    assert!(text.ends_with(&format!("{part}mask = \"m\"\n")), "{text}");
    // The course's own row.
    let result = assign("Wechsel", Value::Null);
    assert!(result["assignment"].get("part").is_none(), "{result}");
    let text = file();
    assert!(text.contains("[[assignments]] # by hand\n"), "{text}");
    assert_eq!(text.matches("mask = \"m\"").count(), 1, "{text}");
    assert!(!text.contains("no_mask"), "{text}");
}

#[test]
fn set_variations_refuses_a_part() {
    let dir = parts_project("");
    let mut server = Server::start(&[]);
    let mut set = |course: &str, code: &str| {
        let args = json!({ "project": dir.path(), "course": course, "codes": [code] });
        let (error, texts) = server.call_all("set_variations", args);
        assert!(error, "{texts:?}");
        texts.join(" ")
    };
    let text = set("Gabel A-2", "A");
    assert!(
        text.contains("\"Gabel A-2\" is a part of course \"Gabel\""),
        "{text}"
    );
    let text = set("Wechsel-1", "A");
    assert!(
        text.contains("\"Wechsel-1\" is a part of course \"Wechsel\""),
        "{text}"
    );
    // A code with a part number.
    let text = set("Gabel", "A-2");
    assert!(text.contains("give A"), "{text}");
    assert!(!text.contains("--"), "{text}");
}

#[test]
fn the_write_tools_take_a_part() {
    let dir = parts_project("");
    let mut server = Server::start(&[]);
    let mut call = |tool: &str, mut args: Value| {
        args["project"] = json!(dir.path());
        let (error, texts) = server.call_all(tool, args);
        assert!(!error, "{texts:?}");
        json_text(&texts)
    };
    let result = call(
        "numbers_accept",
        json!({ "course": "Wechsel-2", "control": "31", "scope": "sheet", "direction": 90, "gap": 1 }),
    );
    let scope = json!({ "kind": "course", "name": "Wechsel", "part": 2 });
    assert_eq!(result["scope"], scope);
    let result = call(
        "numbers_accept",
        json!({ "course": "Andere", "control": "34", "scope": "sheet", "direction": 90, "gap": 1 }),
    );
    assert_eq!(
        result["scope"],
        json!({ "kind": "course", "name": "Andere" })
    );
    let result = call(
        "masks_window",
        json!({ "course": "Wechsel-2", "assign": true }),
    );
    let assigned = json!({ "course": "Wechsel", "part": 2, "layout": "a4" });
    assert_eq!(result["assigned"], assigned);
    let result = call(
        "masks_corridor",
        json!({ "course": "Andere", "points": "-40,10;10,20;60,15", "assign": true }),
    );
    let assigned = json!({ "course": "Andere", "layout": "a4" });
    assert_eq!(result["assigned"], assigned);
    let result = call(
        "set_description_placement",
        json!({ "course": "Wechsel-2", "columns": 2 }),
    );
    assert_eq!(result["row"]["part"], 2);
    let result = call("list_descriptions", json!({ "course": "Wechsel" }));
    let lines = result["courses"].as_array().unwrap();
    assert_eq!(lines.len(), 2, "{result}");
    assert_eq!(lines[1]["course"], "Wechsel-2");
    assert_eq!(lines[1]["base_course"], "Wechsel");
    assert_eq!(lines[1]["part"], 2);
}

#[test]
fn a_tool_that_draws_a_sheet_asks_for_a_part() {
    let dir = parts_project("");
    let mut server = Server::start(&[]);
    let args = json!({ "project": dir.path(), "course": "Wechsel", "assign": true });
    let (error, texts) = server.call_all("masks_window", args);
    assert!(error, "{texts:?}");
    assert!(
        texts[0].contains("name one of them: \"Wechsel-1\" and \"Wechsel-2\"."),
        "{texts:?}"
    );
}

#[test]
fn the_lists_of_courses_name_the_course_of_a_part() {
    let dir = parts_project("");
    let mut server = Server::start(&[]);
    for tool in ["list_courses", "project_info"] {
        let (error, texts) = server.call_all(tool, json!({ "project": dir.path() }));
        assert!(!error, "{texts:?}");
        let doc = json_text(&texts);
        let courses = doc["courses"].as_array().unwrap();
        let find = |name: &str| courses.iter().find(|c| c["name"] == name).unwrap();
        let part = find("Wechsel-2");
        assert_eq!(part["base_course"], "Wechsel");
        assert_eq!(part["part"], 2);
        // Its own controls: 32, where it begins, 33 and 31.
        assert_eq!(part["controls"], 3);
        let plain = find("Andere");
        assert!(plain.get("base_course").is_none() && plain.get("part").is_none());
    }
}

#[test]
fn export_project_refuses_variants_of_a_sheet() {
    let dir = variation_project("");
    let out = dir.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let mut server = Server::start(&[]);
    let (error, texts) = server.call_all(
        "export_project",
        json!({ "project": dir.path(), "out_dir": out, "courses": ["Gabel A"], "variants": ["B"] }),
    );
    let message = texts.join(" ");
    assert!(error, "{message}");
    assert!(
        message.contains("give \"Gabel A\" in courses and leave out variants"),
        "{message}"
    );
    assert!(message.contains("give \"Gabel\" in courses"), "{message}");
    assert!(!message.contains("--"), "{message}");
    assert!(names_in(&out).is_empty());
}
