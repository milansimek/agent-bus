use serde_json::Value;
use std::fs;
use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("agent-bus-srv-test-{label}-{pid}-{seq}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp test dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn free_local_addr() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let addr = listener.local_addr().expect("local addr");
    drop(listener);
    addr.to_string()
}

struct TestServer {
    _root: TempDir,
    data_dir: PathBuf,
    config_path: PathBuf,
    local_dir: PathBuf,
    url: String,
    child: Child,
}

impl TestServer {
    fn start(label: &str, token: Option<&str>) -> Self {
        let root = TempDir::new(label);
        let data_dir = root.path().join("server-data");
        let config_path = root.path().join("client-config.json");
        let local_dir = root.path().join("client-local-data");
        let bind_addr = free_local_addr();
        let url = format!("http://{bind_addr}");

        let mut cmd = Command::new(env!("CARGO_BIN_EXE_agent-bus"));
        cmd.arg("serve")
            .arg("--bind")
            .arg(&bind_addr)
            .arg("--data-dir")
            .arg(&data_dir)
            .env_remove("AGENT_BUS_SERVER")
            .env_remove("AGENT_BUS_TOKEN")
            .env_remove("AGENT_BUS_BIND")
            .env_remove("AGENT_BUS_DIR")
            .env("AGENT_BUS_CONFIG", &config_path)
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        if let Some(tok) = token {
            cmd.arg("--token").arg(tok);
        }

        let child = cmd.spawn().expect("spawn agent-bus serve");
        let server = Self {
            _root: root,
            data_dir,
            config_path,
            local_dir,
            url,
            child,
        };
        server.wait_for_health();
        server
    }

    fn wait_for_health(&self) {
        let health_url = format!("{}/v1/health", self.url);
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_millis(500))
            .build()
            .expect("health client");
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Ok(resp) = client.get(&health_url).send()
                && resp.status().is_success()
            {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("agent-bus serve failed to become healthy at {health_url}");
    }

    fn client_cmd(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_agent-bus"));
        c.env("AGENT_BUS_DIR", &self.local_dir)
            .env("AGENT_BUS_CONFIG", &self.config_path)
            .env_remove("AGENT_BUS_SERVER")
            .env_remove("AGENT_BUS_TOKEN")
            .env_remove("AGENT_BUS_DISABLE")
            .env_remove("CLAUDE_ENV_FILE")
            .env_remove("ANTIGRAVITY_CONVERSATION_ID")
            .env_remove("ANTIGRAVITY_LS_ADDRESS")
            .env_remove("ANTIGRAVITY_CSRF_TOKEN")
            .env_remove("CLAUDECODE")
            .env_remove("CLAUDE_CODE_ENTRYPOINT")
            .env(
                "AGENT_BUS_CLAUDE_SESSIONS_DIR",
                self.data_dir.join("no-claude-sessions"),
            );
        c
    }

    fn remote_cmd(&self) -> Command {
        let mut c = self.client_cmd();
        c.env("AGENT_BUS_SERVER", &self.url);
        c
    }

    fn run_json_cmd(cmd: &mut Command, args: &[&str]) -> (Output, Value) {
        let out = cmd.args(args).output().expect("run agent-bus");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let json: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
            panic!(
                "expected valid JSON for {:?}, status={:?}, err={e}\nstdout: {stdout}\nstderr: {stderr}",
                args, out.status
            )
        });
        (out, json)
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn remote_register_list_send_live_wait_and_host_field() {
    let srv = TestServer::start("live-wait", None);

    let (reg_a_out, reg_a) = TestServer::run_json_cmd(
        &mut srv.remote_cmd(),
        &[
            "register",
            "peer-a",
            "--kind",
            "agy",
            "--title",
            "Backend API",
            "--host",
            "milan-ws",
            "--json",
        ],
    );
    assert!(reg_a_out.status.success());
    assert_eq!(reg_a["name"], "peer-a");
    assert_eq!(reg_a["host"], "milan-ws");

    let (reg_b_out, reg_b) = TestServer::run_json_cmd(
        &mut srv.remote_cmd(),
        &[
            "register",
            "peer-b",
            "--kind",
            "claude",
            "--host",
            "dev1",
            "--json",
        ],
    );
    assert!(reg_b_out.status.success());
    assert_eq!(reg_b["name"], "peer-b");
    assert_eq!(reg_b["host"], "dev1");

    let wait_child = srv
        .remote_cmd()
        .args([
            "wait",
            "peer-a",
            "--host",
            "milan-ws",
            "--timeout",
            "5s",
            "--json",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn remote wait");

    // Poll list --json until peer-a is reported as listening with host field.
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut saw_listening = false;
    while Instant::now() < deadline {
        let (list_out, list_json) =
            TestServer::run_json_cmd(&mut srv.remote_cmd(), &["list", "--json"]);
        assert!(list_out.status.success());
        let peers = list_json["peers"].as_array().expect("peers array");
        if let Some(a) = peers.iter().find(|p| p["name"] == "peer-a")
            && a["status"] == "listening"
            && a["host"] == "milan-ws"
            && a["wait_pid"].is_null()
        {
            let b = peers
                .iter()
                .find(|p| p["name"] == "peer-b")
                .expect("peer-b in list");
            assert_eq!(b["host"], "dev1");
            saw_listening = true;
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        saw_listening,
        "expected peer-a to appear as listening with host=milan-ws"
    );

    // Human list output displays host=<h>.
    let human_list = srv
        .remote_cmd()
        .arg("list")
        .output()
        .expect("run human list");
    assert!(human_list.status.success());
    let human_stdout = String::from_utf8_lossy(&human_list.stdout);
    assert!(
        human_stdout.contains("host=milan-ws") && human_stdout.contains("host=dev1"),
        "expected host fields in human list output, got:\n{human_stdout}"
    );

    // Client B sends a message; client A wakes quickly.
    let send_start = Instant::now();
    let (send_out, send_json) = TestServer::run_json_cmd(
        &mut srv.remote_cmd(),
        &[
            "send",
            "peer-a",
            "hello across tailnet",
            "--from",
            "peer-b",
            "--json",
        ],
    );
    assert!(send_out.status.success());
    assert_eq!(send_json["id"], 1);
    assert_eq!(send_json["recipient_listening"], true);

    let wait_out = wait_child.wait_with_output().expect("wait child");
    let wake_latency = send_start.elapsed();
    assert!(
        wait_out.status.success(),
        "remote wait failed: stderr={}",
        String::from_utf8_lossy(&wait_out.stderr)
    );
    assert!(
        wake_latency < Duration::from_secs(1),
        "expected fast wakeup (<1s), took {wake_latency:?}"
    );
    let wait_json: Value =
        serde_json::from_slice(&wait_out.stdout).expect("parse remote wait output");
    assert_eq!(wait_json["peer"], "peer-a");
    assert_eq!(wait_json["cursor"], 1);
    let msgs = wait_json["messages"].as_array().expect("messages array");
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0]["id"], 1);
    assert_eq!(msgs[0]["from"], "peer-b");
    assert_eq!(msgs[0]["body"], "hello across tailnet");

    // Subsequent read returns empty and keeps cursor at 1.
    let (read_out, read_json) =
        TestServer::run_json_cmd(&mut srv.remote_cmd(), &["read", "peer-a", "--json"]);
    assert!(read_out.status.success());
    assert_eq!(read_json["cursor"], 1);
    assert_eq!(read_json["messages"].as_array().unwrap().len(), 0);
}

#[test]
fn remote_send_before_wait_and_concurrent_sends() {
    let srv = TestServer::start("queued-and-concurrent", None);

    let (send_out, send_json) = TestServer::run_json_cmd(
        &mut srv.remote_cmd(),
        &[
            "send",
            "queued-peer",
            "queued before wait",
            "--from",
            "coord",
            "--json",
        ],
    );
    assert!(send_out.status.success());
    assert_eq!(send_json["id"], 1);
    assert_eq!(send_json["recipient_listening"], false);

    let start = Instant::now();
    let (wait_out, wait_json) = TestServer::run_json_cmd(
        &mut srv.remote_cmd(),
        &["wait", "queued-peer", "--timeout", "5s", "--json"],
    );
    assert!(wait_out.status.success());
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "expected immediate queued delivery, took {:?}",
        start.elapsed()
    );
    assert_eq!(wait_json["cursor"], 1);
    assert_eq!(wait_json["messages"][0]["body"], "queued before wait");

    // 10 concurrent remote sends must assign strictly monotonic unique IDs 1..=10.
    let mut handles = Vec::new();
    for i in 0..10 {
        let url = srv.url.clone();
        let config_path = srv.config_path.clone();
        let local_dir = srv.local_dir.clone();
        handles.push(thread::spawn(move || {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_agent-bus"));
            cmd.env("AGENT_BUS_SERVER", &url)
                .env("AGENT_BUS_CONFIG", &config_path)
                .env("AGENT_BUS_DIR", &local_dir)
                .env_remove("AGENT_BUS_TOKEN");
            let from = format!("sender-{i}");
            let body = format!("burst-msg-{i}");
            let (out, json) = TestServer::run_json_cmd(
                &mut cmd,
                &["send", "burst-peer", &body, "--from", &from, "--json"],
            );
            assert!(out.status.success());
            json["id"].as_u64().expect("message id")
        }));
    }

    let mut ids: Vec<u64> = handles
        .into_iter()
        .map(|h| h.join().expect("join sender thread"))
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, (1..=10).collect::<Vec<u64>>());

    let (read_out, read_json) =
        TestServer::run_json_cmd(&mut srv.remote_cmd(), &["read", "burst-peer", "--json"]);
    assert!(read_out.status.success());
    assert_eq!(read_json["cursor"], 10);
    let read_ids: Vec<u64> = read_json["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_u64().unwrap())
        .collect();
    assert_eq!(read_ids, (1..=10).collect::<Vec<u64>>());
}

#[test]
fn remote_wait_timeout_exits_4_and_config_roundtrip() {
    let srv = TestServer::start("timeout-config", None);

    // Initially local mode.
    let (show_init_out, show_init) =
        TestServer::run_json_cmd(&mut srv.client_cmd(), &["config", "show", "--json"]);
    assert!(show_init_out.status.success());
    assert_eq!(show_init["mode"], "local");
    assert!(show_init["server"].is_null());
    assert_eq!(show_init["token_set"], false);

    // Save server (with trailing slash to verify normalization) and a token.
    let url_with_slash = format!("{}/", srv.url);
    let (set_out, set_json) = TestServer::run_json_cmd(
        &mut srv.client_cmd(),
        &[
            "config",
            "set",
            "--server",
            &url_with_slash,
            "--token",
            "super-secret-value",
            "--json",
        ],
    );
    assert!(set_out.status.success());
    assert_eq!(set_json["server"], srv.url);
    assert_eq!(set_json["token_set"], true);
    assert!(
        !String::from_utf8_lossy(&set_out.stdout).contains("super-secret-value"),
        "config set must not echo raw secret"
    );

    // config show masks token in both JSON and human output.
    let (show_out, show_json) =
        TestServer::run_json_cmd(&mut srv.client_cmd(), &["config", "show", "--json"]);
    assert!(show_out.status.success());
    assert_eq!(show_json["mode"], "remote");
    assert_eq!(show_json["server"], srv.url);
    assert_eq!(show_json["token_set"], true);
    assert!(
        !String::from_utf8_lossy(&show_out.stdout).contains("super-secret-value"),
        "config show --json must not echo raw secret"
    );

    let show_human = srv
        .client_cmd()
        .args(["config", "show"])
        .output()
        .expect("config show human");
    assert!(show_human.status.success());
    let human_str = String::from_utf8_lossy(&show_human.stdout);
    assert!(human_str.contains("set (masked)"));
    assert!(!human_str.contains("super-secret-value"));

    // Clear token while keeping server.
    let (clear_tok_out, clear_tok) = TestServer::run_json_cmd(
        &mut srv.client_cmd(),
        &["config", "set", "--clear-token", "--json"],
    );
    assert!(clear_tok_out.status.success());
    assert_eq!(clear_tok["server"], srv.url);
    assert_eq!(clear_tok["token_set"], false);

    // Wait uses saved config automatically and exits 4 on timeout.
    let wait_out = srv
        .client_cmd()
        .args(["wait", "sleepy-peer", "--timeout", "200ms", "--json"])
        .output()
        .expect("remote wait timeout");
    assert_eq!(wait_out.status.code(), Some(4));
    let wait_json: Value =
        serde_json::from_slice(&wait_out.stdout).expect("parse timeout json");
    assert_eq!(wait_json["peer"], "sleepy-peer");
    assert_eq!(wait_json["timed_out"], true);
    assert_eq!(wait_json["messages"].as_array().unwrap().len(), 0);

    // --server local overrides saved config file.
    let (local_show_out, local_show) = TestServer::run_json_cmd(
        &mut srv.client_cmd(),
        &["--server", "local", "config", "show", "--json"],
    );
    assert!(local_show_out.status.success());
    assert_eq!(local_show["mode"], "local");

    // config clear removes config file and reverts to local mode.
    let (clear_out, clear_json) =
        TestServer::run_json_cmd(&mut srv.client_cmd(), &["config", "clear", "--json"]);
    assert!(clear_out.status.success());
    assert_eq!(clear_json["removed"], true);

    let (after_out, after_json) =
        TestServer::run_json_cmd(&mut srv.client_cmd(), &["config", "show", "--json"]);
    assert!(after_out.status.success());
    assert_eq!(after_json["mode"], "local");
}

#[test]
fn remote_optional_token_auth_enforced_when_configured() {
    let srv = TestServer::start("auth", Some("secret123"));

    // /v1/health stays open without authentication.
    let health = reqwest::blocking::get(format!("{}/v1/health", srv.url)).expect("GET health");
    assert!(health.status().is_success());
    let health_json: Value = health.json().expect("health json");
    assert_eq!(health_json["ok"], true);

    // Unauthenticated request fails with exit 1.
    let unauth = srv
        .remote_cmd()
        .args(["list", "--json"])
        .output()
        .expect("unauth list");
    assert_eq!(unauth.status.code(), Some(1));

    // Wrong token fails fast (even on long wait).
    let wrong_start = Instant::now();
    let wrong_wait = srv
        .remote_cmd()
        .args([
            "--token",
            "wrong-token",
            "wait",
            "auth-peer",
            "--timeout",
            "5s",
            "--json",
        ])
        .output()
        .expect("wrong token wait");
    assert_eq!(wrong_wait.status.code(), Some(1));
    assert!(
        wrong_start.elapsed() < Duration::from_secs(2),
        "401 should fail fast, took {:?}",
        wrong_start.elapsed()
    );

    // Matching CLI --token succeeds.
    let (cli_tok_out, cli_tok_json) = TestServer::run_json_cmd(
        &mut srv.remote_cmd(),
        &[
            "--token",
            "secret123",
            "register",
            "auth-peer",
            "--kind",
            "agy",
            "--json",
        ],
    );
    assert!(cli_tok_out.status.success());
    assert_eq!(cli_tok_json["name"], "auth-peer");

    // Matching AGENT_BUS_TOKEN env succeeds.
    let mut env_cmd = srv.remote_cmd();
    env_cmd.env("AGENT_BUS_TOKEN", "secret123");
    let (env_out, env_json) = TestServer::run_json_cmd(&mut env_cmd, &["list", "--json"]);
    assert!(env_out.status.success());
    assert!(
        env_json["peers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "auth-peer")
    );

    // Matching saved config token succeeds without CLI/env overrides.
    let (cfg_set_out, _) = TestServer::run_json_cmd(
        &mut srv.client_cmd(),
        &[
            "config",
            "set",
            "--server",
            &srv.url,
            "--token",
            "secret123",
            "--json",
        ],
    );
    assert!(cfg_set_out.status.success());

    let (cfg_list_out, cfg_list_json) =
        TestServer::run_json_cmd(&mut srv.client_cmd(), &["list", "--json"]);
    assert!(cfg_list_out.status.success());
    assert!(
        cfg_list_json["peers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "auth-peer")
    );
}

#[test]
fn remote_hook_session_start_and_end_use_configured_server() {
    let srv = TestServer::start("hooks", None);

    let (set_out, _) = TestServer::run_json_cmd(
        &mut srv.client_cmd(),
        &["config", "set", "--server", &srv.url, "--json"],
    );
    assert!(set_out.status.success());

    // Claude session-start registers on the remote server.
    let mut claude_start = srv
        .client_cmd()
        .args(["hook", "session-start", "--harness", "claude"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn claude session-start");
    claude_start
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"session_id":"sess-remote-1","cwd":"/tmp/remote-app"}"#)
        .unwrap();
    let claude_start_out = claude_start.wait_with_output().unwrap();
    assert!(
        claude_start_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&claude_start_out.stderr)
    );
    let claude_stdout = String::from_utf8_lossy(&claude_start_out.stdout);
    assert!(
        claude_stdout.contains("Registered on agent-bus as claude-remote-app-sess (cursor 0)"),
        "unexpected claude hook stdout: {claude_stdout}"
    );

    // Antigravity session-start --only-if-unregistered registers once, then no-ops on second call.
    let run_agy_hook = || {
        let mut child = srv
            .client_cmd()
            .args([
                "hook",
                "session-start",
                "--harness",
                "agy",
                "--only-if-unregistered",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn agy session-start");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(
                br#"{"conversationId":"conv-agy-1","cwd":"/tmp/agy-app","lastUserInput":"hello"}"#,
            )
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let agy_first = run_agy_hook();
    assert!(agy_first.status.success());
    let agy_first_json: Value = serde_json::from_slice(&agy_first.stdout).unwrap();
    assert!(agy_first_json.get("injectSteps").is_some());

    let agy_second = run_agy_hook();
    assert!(agy_second.status.success());
    assert_eq!(String::from_utf8_lossy(&agy_second.stdout).trim(), "{}");

    // Verify both peers exist on remote server and local dir was not touched.
    let (list_out, list_json) =
        TestServer::run_json_cmd(&mut srv.client_cmd(), &["list", "--json"]);
    assert!(list_out.status.success());
    let peers = list_json["peers"].as_array().unwrap();
    assert!(
        peers
            .iter()
            .any(|p| p["name"] == "claude-remote-app-sess" && p["session_id"] == "sess-remote-1")
    );
    assert!(
        peers
            .iter()
            .any(|p| p["name"] == "agy-agy-app-conv" && p["session_id"] == "conv-agy-1")
    );
    assert!(
        !srv.local_dir.join("peers").exists(),
        "remote hooks must not create local peer files"
    );

    // Claude session-end deregisters from remote server.
    let mut claude_end = srv
        .client_cmd()
        .args(["hook", "session-end", "--harness", "claude"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn claude session-end");
    claude_end
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"session_id":"sess-remote-1","cwd":"/tmp/remote-app"}"#)
        .unwrap();
    let claude_end_out = claude_end.wait_with_output().unwrap();
    assert!(claude_end_out.status.success());

    let (after_out, after_json) =
        TestServer::run_json_cmd(&mut srv.client_cmd(), &["list", "--json"]);
    assert!(after_out.status.success());
    let peers_after = after_json["peers"].as_array().unwrap();
    assert!(
        !peers_after
            .iter()
            .any(|p| p["name"] == "claude-remote-app-sess"),
        "expected claude peer to be deregistered from remote server"
    );
    assert!(
        peers_after.iter().any(|p| p["name"] == "agy-agy-app-conv"),
        "expected agy peer to remain registered"
    );
}

#[test]
fn remote_hook_session_start_reuses_existing_peer_across_compact_and_cleans_all_on_end() {
    let srv = TestServer::start("hooks-compact", None);

    let (set_out, _) = TestServer::run_json_cmd(
        &mut srv.client_cmd(),
        &["config", "set", "--server", &srv.url, "--json"],
    );
    assert!(set_out.status.success());

    let run_claude_hook = |action: &str, payload: &[u8]| {
        let mut child = srv
            .client_cmd()
            .args(["hook", action, "--harness", "claude"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn remote claude hook");
        child.stdin.take().unwrap().write_all(payload).unwrap();
        child.wait_with_output().unwrap()
    };

    // 1) Initial startup registers claude-game-2a58 at cursor 0.
    let start_out = run_claude_hook(
        "session-start",
        br#"{"session_id":"2a58-remote-1","cwd":"/tmp/game","source":"startup"}"#,
    );
    assert!(start_out.status.success());
    assert!(
        String::from_utf8_lossy(&start_out.stdout)
            .contains("Registered on agent-bus as claude-game-2a58 (cursor 0).")
    );

    // 2) Send and read one message to advance cursor to 1.
    let (send_out, _) = TestServer::run_json_cmd(
        &mut srv.client_cmd(),
        &[
            "send",
            "claude-game-2a58",
            "hello before compact",
            "--from",
            "agy-ws",
            "--json",
        ],
    );
    assert!(send_out.status.success());
    let (read_out, read_json) = TestServer::run_json_cmd(
        &mut srv.client_cmd(),
        &["read", "claude-game-2a58", "--json"],
    );
    assert!(read_out.status.success());
    assert_eq!(read_json["cursor"], 1);

    // 3) Compaction from a different cwd keeps the single existing peer and cursor 1.
    let compact_out = run_claude_hook(
        "session-start",
        br#"{"session_id":"2a58-remote-1","cwd":"/tmp/other-dir","source":"compact"}"#,
    );
    assert!(compact_out.status.success());
    let compact_stdout = String::from_utf8_lossy(&compact_out.stdout);
    assert!(
        compact_stdout.contains("Registered on agent-bus as claude-game-2a58 (cursor 1)."),
        "expected existing peer and cursor 1 on remote compact, got: {compact_stdout}"
    );

    let (_, list_json) =
        TestServer::run_json_cmd(&mut srv.client_cmd(), &["list", "--all", "--json"]);
    let peers = list_json["peers"].as_array().unwrap();
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0]["name"], "claude-game-2a58");
    assert_eq!(peers[0]["cursor"], 1);

    // 4) Legacy duplicate sharing session_id is also removed by session-end.
    let (dup_out, _) = TestServer::run_json_cmd(
        &mut srv.client_cmd(),
        &[
            "register",
            "claude-old-dup-2a58",
            "--kind",
            "claude",
            "--session-id",
            "2a58-remote-1",
            "--json",
        ],
    );
    assert!(dup_out.status.success());

    let end_out = run_claude_hook(
        "session-end",
        br#"{"session_id":"2a58-remote-1","cwd":"/tmp/other-dir"}"#,
    );
    assert!(end_out.status.success());

    let (_, after_end) =
        TestServer::run_json_cmd(&mut srv.client_cmd(), &["list", "--all", "--json"]);
    assert_eq!(after_end["peers"].as_array().unwrap().len(), 0);
}
