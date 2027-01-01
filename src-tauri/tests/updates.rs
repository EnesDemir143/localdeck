//! Updates from the IPC commands down to the real updater plugin, with a local server standing in
//! for GitHub.

use base64::prelude::{Engine as _, BASE64_STANDARD};
use localdeck_lib::engine::project_detector::DetectorConfig;
use localdeck_lib::engine::Engine;
use localdeck_lib::persistence::Database;
use localdeck_lib::register_commands;
use localdeck_lib::services::runtime::Runtime;
use localdeck_lib::services::updates::{check_if_due, Setup, Updates, UPDATE_EVENT};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::{Listener, Manager, WebviewWindow};
use tempfile::TempDir;

/// What `mock_context` says this app is.
const CURRENT: &str = "0.1.0";
const NEW: &str = "2.0.0";
/// Test vector of the updater plugin: a throwaway key, and its signature of `test` for 2.0.0.
const PACKAGE: &str = "test";
const PUBLIC_KEY: &str = "untrusted comment: minisign public key: A49EF4746FA6E6D7\nRWTX5qZvdPSepDGWg2bz8n6ArQnBMwgQK1geVosorcbLzcunD+KJ+cYe";
const SIGNATURE: &str = "untrusted comment: signature from tauri secret key\nRUTX5qZvdPSepPF2zsjvP/L/TQtBLRnWRvaq+4omK1UEugtQp/USrGiI1v762sDy3id3aor7bRC9ETyeot6lMHHrWoZ5hjUM1Qc=\ntrusted comment: timestamp:1791649051\tfile:payload\tversion:2.0.0\nDDq2CLOEl5cQmC2eJRHlnZPVViOZsu1CjpPKQoei4A/XBfkDqGO0B+QMrcrHgEQ5qV3mne75tdFWhJpqUXh9AA==";

/// Answers by path; a body that starts with `http` is a redirect to it.
struct Server {
    address: String,
    pages: Arc<Mutex<HashMap<String, String>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let pages: Arc<Mutex<HashMap<String, String>>> = Arc::default();
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let (served, log) = (pages.clone(), asked.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let Some(Ok(request)) = lines.next() else {
                    continue;
                };
                while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
                let path = request.split(' ').nth(1).unwrap().to_string();
                let page = served.lock().unwrap().get(&path).cloned();
                log.lock().unwrap().push(path);
                let (head, body) = match page {
                    Some(to) if to.starts_with("http") => {
                        (format!("302 Found\r\nLocation: {to}"), String::new())
                    }
                    Some(body) => ("200 OK".to_string(), body),
                    None => ("404 Not Found".to_string(), String::new()),
                };
                let length = body.len();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {head}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
                );
            }
        });
        Self {
            address,
            pages,
            asked,
        }
    }

    fn page(&self, path: &str, body: impl Into<String>) {
        self.pages.lock().unwrap().insert(path.into(), body.into());
    }

    /// Announces `version`, with a package at `url`.
    fn release(&self, version: &str, url: &str) {
        let entry = json!({ "url": url, "signature": BASE64_STANDARD.encode(SIGNATURE) });
        let manifest = json!({
            "version": version,
            "notes": "### What is new\n\n- **Updates** in the app",
            "pub_date": "2027-01-01T00:00:00Z",
            "platforms": {
                "darwin-aarch64": entry, "darwin-x86_64": entry,
                "linux-aarch64": entry, "linux-x86_64": entry,
            }
        });
        self.page("/latest.json", manifest.to_string());
    }

    fn github_file(version: &str) -> String {
        format!("https://github.com/EnesDemir143/localdeck/releases/download/v{version}/a.tar.gz")
    }

    fn asked(&self, path: &str) -> usize {
        let asked = self.asked.lock().unwrap();
        asked.iter().filter(|known| *known == path).count()
    }
}

struct Harness {
    webview: WebviewWindow<tauri::test::MockRuntime>,
    runtime: Arc<Runtime>,
    events: Arc<Mutex<Vec<Value>>>,
}

fn runtime() -> Arc<Runtime> {
    let db = Database::open_in_memory().unwrap();
    Arc::new(Runtime::new(db, Engine::new(DetectorConfig::default())).unwrap())
}

/// A new LocalDeck process over what `runtime` stored.
fn launch(runtime: Arc<Runtime>, address: &str, setup: Setup) -> Harness {
    let mut context = mock_context(noop_assets());
    context.config_mut().plugins.0.insert(
        "updater".into(),
        json!({
            "pubkey": BASE64_STANDARD.encode(PUBLIC_KEY),
            "requireSignedVersion": true,
            "endpoints": [format!("{address}/latest.json")],
        }),
    );
    let app = register_commands(mock_builder())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(runtime.clone())
        .build(context)
        .unwrap();
    app.state::<Updates>().set_up(setup);
    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let heard = events.clone();
    app.listen_any(UPDATE_EVENT, move |event| {
        let status = serde_json::from_str(event.payload()).unwrap();
        heard.lock().unwrap().push(status);
    });
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    // The app must outlive the webview handle used by the test.
    std::mem::forget(app);
    Harness {
        webview,
        runtime,
        events,
    }
}

impl Harness {
    fn call(&self, cmd: &str, body: Value) -> Result<Value, Value> {
        let request = InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        };
        match get_ipc_response(&self.webview, request)? {
            InvokeResponseBody::Json(text) => Ok(serde_json::from_str(&text).unwrap()),
            InvokeResponseBody::Raw(_) => panic!("unexpected raw response"),
        }
    }

    fn status(&self) -> Value {
        self.call("get_update_status", json!({})).unwrap()
    }

    fn check(&self) -> Value {
        self.call("check_for_updates", json!({})).unwrap()
    }

    /// The title of the notification a check in the background would show.
    fn background(&self) -> Option<String> {
        let app = self.webview.app_handle();
        tauri::async_runtime::block_on(check_if_due(app)).map(|note| note.title)
    }

    fn phases(&self) -> Vec<String> {
        let events = self.events.lock().unwrap();
        let mut phases: Vec<String> = events
            .iter()
            .map(|status| status["phase"].as_str().unwrap().to_string())
            .collect();
        phases.dedup();
        phases
    }
}

/// An installation in `tmp` that trusts the local server.
fn replaceable(tmp: &TempDir) -> (Setup, PathBuf) {
    let executable = if cfg!(target_os = "macos") {
        let macos = tmp.path().join("LocalDeck.app/Contents/MacOS");
        fs::create_dir_all(&macos).unwrap();
        macos.join("localdeck")
    } else {
        tmp.path().join("LocalDeck.AppImage")
    };
    fs::write(&executable, "old").unwrap();
    let setup = Setup {
        executable: Some(executable.clone()),
        may_redirect_to: |_| true,
        may_download: |_, _| true,
    };
    (setup, executable)
}

#[test]
fn without_a_connection_the_check_is_a_quiet_failure_that_is_not_repeated_at_once() {
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let h = launch(runtime(), &address, Setup::new(None));
    assert_eq!(h.status()["phase"], "idle");

    let status = h.check();
    assert_eq!(status["phase"], "failed");
    assert_eq!(status["error"], "GitHub couldn't be reached.");
    assert_eq!(status["version"], Value::Null);
    assert_eq!(status["lastCheckedAt"], Value::Null);
    assert_eq!(h.phases(), ["checking", "failed"]);

    assert_eq!(h.background(), None);
    assert_eq!(
        h.phases(),
        ["checking", "failed"],
        "waits before it retries"
    );
}

#[test]
fn only_a_newer_version_is_offered() {
    let server = Server::start();
    let h = launch(runtime(), &server.address, Setup::new(None));
    for version in [CURRENT, "0.0.9"] {
        server.release(version, &Server::github_file(version));
        let status = h.check();
        assert_eq!(status["phase"], "upToDate", "{version}");
        assert_eq!(status["version"], Value::Null);
        assert!(status["lastCheckedAt"].is_i64());
    }

    server.release(NEW, &Server::github_file(NEW));
    let status = h.check();
    assert_eq!(status["phase"], "available");
    assert_eq!(status["currentVersion"], CURRENT);
    assert_eq!(status["version"], NEW);
    assert_eq!(status["notes"], "What is new\n\n- Updates in the app");

    // GitHub stops answering: what was found is still on offer.
    server.pages.lock().unwrap().clear();
    let later = h.check();
    assert_eq!(later["phase"], "available");
    assert_eq!(later["version"], NEW);
    assert_eq!(later["lastCheckedAt"], status["lastCheckedAt"]);
}

#[test]
fn a_manifest_can_not_point_away_from_the_release() {
    let server = Server::start();
    let h = launch(runtime(), &server.address, Setup::new(None));
    for (version, url) in [
        (NEW, "https://evil.example/a.tar.gz".to_string()),
        (NEW, Server::github_file("1.0.0")),
        ("2.0.0-beta.1", Server::github_file("2.0.0-beta.1")),
    ] {
        server.release(version, &url);
        let status = h.check();
        assert_eq!(status["phase"], "failed", "{version} {url}");
        assert_eq!(status["version"], Value::Null);
    }

    server.page("/moved.json", "{}");
    server.page("/latest.json", format!("{}/moved.json", server.address));
    let status = h.check();
    assert_eq!(
        status["error"],
        "GitHub pointed to an address LocalDeck doesn't trust."
    );
    assert_eq!(
        server.asked("/moved.json"),
        0,
        "the redirect was not followed"
    );
}

#[test]
fn a_manual_installation_only_learns_about_the_version() {
    let server = Server::start();
    server.release(NEW, &Server::github_file(NEW));
    let h = launch(runtime(), &server.address, Setup::new(None));
    let err = h.call("open_update_release", json!({})).unwrap_err();
    assert_eq!(err["code"], "INVALID_INPUT", "nothing is known yet");

    assert_eq!(h.check()["install"], "manual");
    let err = h
        .call("download_update", json!({ "version": NEW }))
        .unwrap_err();
    assert_eq!(err["code"], "UNSUPPORTED_OPERATION");
    let err = h.call("restart_to_update", json!({})).unwrap_err();
    assert_eq!(err["code"], "UNSUPPORTED_OPERATION");
    assert_eq!(h.status()["phase"], "available");
}

#[test]
fn an_accepted_version_is_downloaded_and_verified_and_a_failed_install_changes_nothing() {
    let server = Server::start();
    let tmp = TempDir::new().unwrap();
    let (setup, executable) = replaceable(&tmp);
    server.release(NEW, &format!("{}/package", server.address));
    server.page("/package", PACKAGE);
    let h = launch(runtime(), &server.address, setup);
    assert_eq!(h.check()["install"], "selfInstall");

    for (command, body) in [
        ("download_update", json!({ "version": "1.9.0" })),
        ("skip_update", json!({ "version": "1.9.0" })),
        ("restart_to_update", json!({})),
    ] {
        let err = h.call(command, body).unwrap_err();
        assert_eq!(err["code"], "INVALID_INPUT", "{command}");
    }
    assert_eq!(server.asked("/package"), 0);

    h.call("skip_update", json!({ "version": NEW })).unwrap();
    h.call("download_update", json!({ "version": NEW }))
        .unwrap();
    let status = h.status();
    assert_eq!(status["phase"], "ready");
    assert_eq!(status["downloadedBytes"], PACKAGE.len());
    assert_eq!(status["totalBytes"], PACKAGE.len());
    assert_eq!(status["skipped"], false, "downloading takes the skip back");
    assert_eq!(
        h.phases(),
        ["checking", "available", "downloading", "verifying", "ready"]
    );

    // Neither a second click nor a check throws the download away.
    h.call("download_update", json!({ "version": NEW }))
        .unwrap();
    assert_eq!(h.check()["phase"], "ready");
    assert_eq!(server.asked("/package"), 1);

    // `test` is signed, but no app.
    h.call("restart_to_update", json!({})).unwrap();
    let status = h.status();
    assert_eq!(status["phase"], "failed");
    assert_eq!(status["version"], NEW);
    assert_eq!(status["error"], "The new version couldn't be put in place.");
    assert_eq!(fs::read_to_string(&executable).unwrap(), "old");
    h.call("download_update", json!({ "version": NEW }))
        .unwrap();
    assert_eq!(h.status()["phase"], "ready", "it can be tried again");
}

#[test]
fn a_package_that_is_not_signed_for_its_version_is_thrown_away() {
    let server = Server::start();
    let tmp = TempDir::new().unwrap();
    let h = launch(runtime(), &server.address, replaceable(&tmp).0);
    let package = format!("{}/package", server.address);
    // A changed package, and a genuine one that is announced as a later version.
    for (version, body) in [(NEW, "tampered"), ("3.0.0", PACKAGE)] {
        server.release(version, &package);
        server.page("/package", body);
        h.check();
        h.call("download_update", json!({ "version": version }))
            .unwrap();
        let status = h.status();
        assert_eq!(status["phase"], "failed", "{version}");
        assert!(status["error"].as_str().unwrap().contains("isn't signed"));
        let err = h.call("restart_to_update", json!({})).unwrap_err();
        assert_eq!(err["code"], "INVALID_INPUT");
    }
}

#[test]
fn nothing_is_downloaded_where_the_app_can_not_be_replaced() {
    let server = Server::start();
    let tmp = TempDir::new().unwrap();
    let (setup, executable) = replaceable(&tmp);
    server.release(NEW, &format!("{}/package", server.address));
    server.page("/package", PACKAGE);
    let h = launch(runtime(), &server.address, setup);
    h.check();
    // The app was moved away while it ran.
    fs::remove_file(&executable).unwrap();
    fs::remove_dir_all(tmp.path()).unwrap();
    h.call("download_update", json!({ "version": NEW }))
        .unwrap();
    let status = h.status();
    assert_eq!(status["phase"], "failed");
    assert!(status["error"]
        .as_str()
        .unwrap()
        .contains("where it is now"));
    assert_eq!(server.asked("/package"), 0);
}

#[test]
fn a_background_find_is_announced_once_and_remembered_across_launches() {
    let server = Server::start();
    server.release(NEW, &Server::github_file(NEW));
    let runtime = runtime();
    let set = |enabled: bool| {
        let mut settings = runtime.settings();
        settings.check_for_updates = enabled;
        runtime.update_settings(settings).unwrap();
    };
    set(false);
    let h = launch(runtime.clone(), &server.address, Setup::new(None));
    assert_eq!(h.background(), None);
    assert_eq!(server.asked("/latest.json"), 0, "turned off");
    set(true);
    assert_eq!(
        h.background().as_deref(),
        Some("LocalDeck 2.0.0 is available")
    );
    assert_eq!(h.background(), None);
    assert_eq!(server.asked("/latest.json"), 1, "once a day");

    let again = launch(h.runtime.clone(), &server.address, Setup::new(None));
    assert_eq!(again.background(), None);
    assert_eq!(server.asked("/latest.json"), 1, "a restart doesn't count");
    assert_eq!(again.status()["lastCheckedAt"], h.status()["lastCheckedAt"]);
}

#[test]
fn a_skipped_version_stays_skipped_but_a_check_by_hand_shows_it() {
    let server = Server::start();
    server.release(NEW, &Server::github_file(NEW));
    let h = launch(runtime(), &server.address, Setup::new(None));
    h.check();
    let status = h.call("skip_update", json!({ "version": NEW })).unwrap();
    assert_eq!(status["skipped"], true);

    let again = launch(h.runtime.clone(), &server.address, Setup::new(None));
    assert_eq!(again.status()["skipped"], false, "no version is known yet");
    let status = again.check();
    assert_eq!(status["phase"], "available");
    assert_eq!(status["version"], NEW);
    assert_eq!(status["skipped"], true);

    server.release("2.0.1", &Server::github_file("2.0.1"));
    assert_eq!(again.check()["skipped"], false);
}
