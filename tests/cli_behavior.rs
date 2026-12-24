use serde_json::Value;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempBusDir {
    path: PathBuf,
}

impl TempBusDir {
    fn new(label: &str) -> Self {
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("agent-bus-test-{label}-{pid}-{seq}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp bus dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn cmd(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_agent-bus"));
        c.env("AGENT_BUS_DIR", &self.path)
            .env("AGENT_BUS_CONFIG", self.path.join("config.json"))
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
                self.path.join("no-claude-sessions"),
            );
        c
    }

    fn run_json(&self, args: &[&str]) -> (Output, Value) {
        let out = self.cmd().args(args).output().expect("run agent-bus");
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

impl Drop for TempBusDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn send_before_wait_returns_immediately_and_advances_cursor() {
    let bus = TempBusDir::new("send-before-wait");

    let (send_out, send_json) = bus.run_json(&[
        "send",
        "worker-a",
        "hello before wait",
        "--from",
        "coord",
        "--json",
    ]);
    assert!(send_out.status.success());
    assert_eq!(send_json["id"], 1);
    assert_eq!(send_json["from"], "coord");
    assert_eq!(send_json["to"], "worker-a");
    assert_eq!(send_json["body"], "hello before wait");
    assert_eq!(send_json["recipient_listening"], false);

    let start = Instant::now();
    let (wait_out, wait_json) =
        bus.run_json(&["wait", "worker-a", "--timeout", "5s", "--json"]);
    let elapsed = start.elapsed();

    assert!(wait_out.status.success());
    assert!(
        elapsed < Duration::from_millis(500),
        "expected immediate delivery, took {elapsed:?}"
    );
    assert_eq!(wait_json["peer"], "worker-a");
    assert_eq!(wait_json["cursor"], 1);
    let msgs = wait_json["messages"].as_array().expect("messages array");
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0]["id"], 1);
    assert_eq!(msgs[0]["body"], "hello before wait");

    // Subsequent read should return empty and keep cursor at 1.
    let (read_out, read_json) = bus.run_json(&["read", "worker-a", "--json"]);
    assert!(read_out.status.success());
    assert_eq!(read_json["cursor"], 1);
    assert_eq!(read_json["messages"].as_array().unwrap().len(), 0);
}

#[test]
fn live_wait_wakes_on_send_and_updates_liveness_status() {
    let bus = TempBusDir::new("live-wait");

    let (reg_out, _) = bus.run_json(&["register", "bob", "--kind", "claude", "--json"]);
    assert!(reg_out.status.success());

    let child = bus
        .cmd()
        .args(["wait", "bob", "--timeout", "5s", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wait");

    // Poll `list --json` until bob is reported as listening.
    let poll_deadline = Instant::now() + Duration::from_secs(2);
    let mut saw_listening = false;
    while Instant::now() < poll_deadline {
        let (list_out, list_json) = bus.run_json(&["list", "--json"]);
        assert!(list_out.status.success());
        if let Some(bob) = list_json["peers"]
            .as_array()
            .and_then(|arr| arr.iter().find(|p| p["name"] == "bob"))
            && bob["status"] == "listening"
            && bob["wait_pid"] == child.id()
        {
            saw_listening = true;
            break;
        }
        thread::sleep(Duration::from_millis(15));
    }
    assert!(saw_listening, "expected bob to appear as listening while waiting");

    let send_start = Instant::now();
    let (send_out, send_json) = bus.run_json(&[
        "send",
        "bob",
        "wake up now",
        "--from",
        "alice",
        "--json",
    ]);
    assert!(send_out.status.success());
    assert_eq!(send_json["id"], 1);
    assert_eq!(send_json["recipient_listening"], true);

    let wait_out = child.wait_with_output().expect("wait child");
    let wake_latency = send_start.elapsed();

    assert!(
        wait_out.status.success(),
        "wait failed: stderr={}",
        String::from_utf8_lossy(&wait_out.stderr)
    );
    assert!(
        wake_latency < Duration::from_millis(500),
        "expected wake latency < 500ms, got {wake_latency:?}"
    );

    let wait_json: Value =
        serde_json::from_slice(&wait_out.stdout).expect("parse wait json");
    assert_eq!(wait_json["peer"], "bob");
    assert_eq!(wait_json["cursor"], 1);
    let msgs = wait_json["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0]["body"], "wake up now");

    // After wait exits, bob must be idle with wait_pid cleared and 0 unread.
    let (list_out, list_json) = bus.run_json(&["list", "--json"]);
    assert!(list_out.status.success());
    let bob = list_json["peers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "bob")
        .expect("bob in list");
    assert_eq!(bob["status"], "idle");
    assert!(bob["wait_pid"].is_null());
    assert_eq!(bob["unread"], 0);
}

#[test]
fn concurrent_sends_produce_strictly_monotonic_unique_ids() {
    let bus = TempBusDir::new("concurrent-send");
    let bus_path = bus.path().to_path_buf();
    let num_threads = 10usize;

    let mut handles = Vec::with_capacity(num_threads);
    for i in 0..num_threads {
        let dir = bus_path.clone();
        handles.push(thread::spawn(move || {
            let out = Command::new(env!("CARGO_BIN_EXE_agent-bus"))
                .env("AGENT_BUS_DIR", &dir)
                .env("AGENT_BUS_CONFIG", dir.join("config.json"))
                .env_remove("AGENT_BUS_SERVER")
                .env_remove("AGENT_BUS_TOKEN")
                .args([
                    "send",
                    "sink",
                    &format!("payload-{i}"),
                    "--from",
                    &format!("sender-{i}"),
                    "--json",
                ])
                .output()
                .expect("spawn concurrent send");
            assert!(
                out.status.success(),
                "send {i} failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            let v: Value = serde_json::from_slice(&out.stdout).expect("parse send json");
            v["id"].as_u64().expect("numeric id")
        }));
    }

    let mut returned_ids: Vec<u64> = handles
        .into_iter()
        .map(|h| h.join().expect("join sender"))
        .collect();
    returned_ids.sort_unstable();
    let expected: Vec<u64> = (1..=num_threads as u64).collect();
    assert_eq!(returned_ids, expected);

    // Read all messages back and verify none were dropped or corrupted.
    let (read_out, read_json) = bus.run_json(&["read", "sink", "--json"]);
    assert!(read_out.status.success());
    let msgs = read_json["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), num_threads);
    let read_ids: Vec<u64> = msgs
        .iter()
        .map(|m| m["id"].as_u64().unwrap())
        .collect();
    assert_eq!(read_ids, expected);
    assert_eq!(read_json["cursor"], num_threads as u64);

    let mut bodies: Vec<String> = msgs
        .iter()
        .map(|m| m["body"].as_str().unwrap().to_string())
        .collect();
    bodies.sort();
    let mut expected_bodies: Vec<String> = (0..num_threads)
        .map(|i| format!("payload-{i}"))
        .collect();
    expected_bodies.sort();
    assert_eq!(bodies, expected_bodies);
}

#[test]
fn wait_timeout_exits_with_code_4_and_clears_wait_pid() {
    let bus = TempBusDir::new("wait-timeout");

    let start = Instant::now();
    let (wait_out, wait_json) =
        bus.run_json(&["wait", "sleeper", "--timeout", "150ms", "--json"]);
    let elapsed = start.elapsed();

    assert_eq!(wait_out.status.code(), Some(4));
    assert!(
        elapsed >= Duration::from_millis(120),
        "timed out too early: {elapsed:?}"
    );
    assert_eq!(wait_json["peer"], "sleeper");
    assert_eq!(wait_json["cursor"], 0);
    assert_eq!(wait_json["timed_out"], true);
    assert_eq!(wait_json["messages"].as_array().unwrap().len(), 0);

    // Verify wait_pid was cleared on disk and peer is idle.
    let peer_path = bus.path().join("peers").join("sleeper.json");
    let raw = fs::read_to_string(&peer_path).expect("read sleeper peer file");
    let peer_json: Value = serde_json::from_str(&raw).expect("parse sleeper peer json");
    assert!(peer_json["wait_pid"].is_null());

    let (list_out, list_json) = bus.run_json(&["list", "--json"]);
    assert!(list_out.status.success());
    let sleeper = list_json["peers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "sleeper")
        .expect("sleeper in list");
    assert_eq!(sleeper["status"], "idle");
    assert!(sleeper["wait_pid"].is_null());
}

#[test]
fn replay_peek_stdin_multiline_reply_to_and_leave_purge() {
    let bus = TempBusDir::new("replay-peek-stdin-leave");

    // Register peer first so we can verify cursor preservation on re-register too.
    let (reg_out, reg_json) = bus.run_json(&["register", "carol", "--kind", "agy", "--json"]);
    assert!(reg_out.status.success());
    assert_eq!(reg_json["cursor"], 0);
    assert_eq!(reg_json["latest_id"], 0);

    // Message 1 via --stdin with multiline body.
    let multiline = "line one\nline two\nline three";
    let mut child = bus
        .cmd()
        .args(["send", "carol", "--stdin", "--from", "dave", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn send --stdin");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(multiline.as_bytes())
        .expect("write stdin");
    let out1 = child.wait_with_output().expect("wait send --stdin");
    assert!(out1.status.success());
    let msg1: Value = serde_json::from_slice(&out1.stdout).unwrap();
    assert_eq!(msg1["id"], 1);
    assert_eq!(msg1["body"], multiline);
    assert!(msg1["reply_to"].is_null());

    // Message 2 via '-' stdin shorthand with --reply-to 1.
    let mut child2 = bus
        .cmd()
        .args([
            "send",
            "carol",
            "-",
            "--from",
            "dave",
            "--reply-to",
            "1",
            "--json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn send -");
    child2
        .stdin
        .take()
        .unwrap()
        .write_all(b"threaded reply")
        .expect("write stdin 2");
    let out2 = child2.wait_with_output().expect("wait send -");
    assert!(out2.status.success());
    let msg2: Value = serde_json::from_slice(&out2.stdout).unwrap();
    assert_eq!(msg2["id"], 2);
    assert_eq!(msg2["reply_to"], 1);
    assert_eq!(msg2["body"], "threaded reply");

    // Peek should return both messages WITHOUT advancing stored cursor.
    let (peek_out, peek_json) = bus.run_json(&["read", "carol", "--peek", "--json"]);
    assert!(peek_out.status.success());
    assert_eq!(peek_json["cursor"], 0);
    assert_eq!(peek_json["messages"].as_array().unwrap().len(), 2);

    // Read with --limit 1 advances cursor to 1 only (earliest message).
    let (lim_out, lim_json) = bus.run_json(&["read", "carol", "--limit", "1", "--json"]);
    assert!(lim_out.status.success());
    assert_eq!(lim_json["cursor"], 1);
    let lim_msgs = lim_json["messages"].as_array().unwrap();
    assert_eq!(lim_msgs.len(), 1);
    assert_eq!(lim_msgs[0]["id"], 1);

    // Normal read gets remaining message #2 and advances cursor to 2.
    let (read2_out, read2_json) = bus.run_json(&["read", "carol", "--json"]);
    assert!(read2_out.status.success());
    assert_eq!(read2_json["cursor"], 2);
    let read2_msgs = read2_json["messages"].as_array().unwrap();
    assert_eq!(read2_msgs.len(), 1);
    assert_eq!(read2_msgs[0]["id"], 2);
    assert_eq!(read2_msgs[0]["reply_to"], 1);

    // Re-registering preserves cursor=2 and reports latest_id=2.
    let (rereg_out, rereg_json) = bus.run_json(&["register", "carol", "--json"]);
    assert!(rereg_out.status.success());
    assert_eq!(rereg_json["cursor"], 2);
    assert_eq!(rereg_json["latest_id"], 2);

    // Explicit --since 0 --peek replays both messages while preserving cursor=2.
    let (replay_out, replay_json) =
        bus.run_json(&["read", "carol", "--since", "0", "--peek", "--json"]);
    assert!(replay_out.status.success());
    assert_eq!(replay_json["cursor"], 2);
    assert_eq!(replay_json["messages"].as_array().unwrap().len(), 2);

    // Invalid peer name is rejected with exit code 1.
    let bad = bus
        .cmd()
        .args(["register", "../evil"])
        .output()
        .expect("run invalid register");
    assert_eq!(bad.status.code(), Some(1));

    // leave --purge removes peer record AND inbox directory.
    let (leave_out, leave_json) = bus.run_json(&["leave", "carol", "--purge", "--json"]);
    assert!(leave_out.status.success());
    assert_eq!(leave_json["name"], "carol");
    assert_eq!(leave_json["removed"], true);
    assert_eq!(leave_json["purged"], true);
    assert!(!bus.path().join("peers").join("carol.json").exists());
    assert!(!bus.path().join("inbox").join("carol").exists());
}

#[cfg(unix)]
#[test]
fn wait_sigterm_clears_wait_pid() {
    let bus = TempBusDir::new("wait-sigterm");

    let child = bus
        .cmd()
        .args(["wait", "term-peer", "--timeout", "10s", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wait");

    let pid = child.id();
    let poll_deadline = Instant::now() + Duration::from_secs(2);
    let mut saw_listening = false;
    while Instant::now() < poll_deadline {
        let (_, list_json) = bus.run_json(&["list", "--json"]);
        if let Some(p) = list_json["peers"]
            .as_array()
            .and_then(|arr| arr.iter().find(|p| p["name"] == "term-peer"))
            && p["status"] == "listening"
            && p["wait_pid"] == pid
        {
            saw_listening = true;
            break;
        }
        thread::sleep(Duration::from_millis(15));
    }
    assert!(saw_listening, "expected term-peer to become listening");

    let kill_rc = unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
    assert_eq!(kill_rc, 0, "failed to send SIGTERM");

    let out = child.wait_with_output().expect("wait after SIGTERM");
    assert_eq!(out.status.code(), Some(1));

    let peer_raw = fs::read_to_string(bus.path().join("peers").join("term-peer.json"))
        .expect("read term-peer.json");
    let peer_json: Value = serde_json::from_str(&peer_raw).unwrap();
    assert!(
        peer_json["wait_pid"].is_null(),
        "expected wait_pid cleared on SIGTERM, got: {peer_json}"
    );
}

#[test]
fn explicit_title_on_register_and_wait_shows_in_list_and_persists() {
    let bus = TempBusDir::new("explicit-title");

    let (reg_out, reg_json) = bus.run_json(&[
        "register",
        "agy-bus",
        "--kind",
        "agy",
        "--title",
        "  Agent Bus Implementation  ",
        "--json",
    ]);
    assert!(reg_out.status.success());
    assert_eq!(reg_json["title"], "Agent Bus Implementation");

    // Human register output shows the title clearly.
    let human_reg = bus
        .cmd()
        .args(["register", "human-peer", "--title", "Human Session"])
        .output()
        .expect("run human register");
    assert!(human_reg.status.success());
    let human_reg_stdout = String::from_utf8_lossy(&human_reg.stdout);
    assert!(
        human_reg_stdout.contains("\"Human Session\""),
        "expected title in human register output, got: {human_reg_stdout}"
    );

    // Subsequent wait without --title preserves existing title.
    let (wait_out, _) = bus.run_json(&["wait", "agy-bus", "--timeout", "50ms", "--json"]);
    assert_eq!(wait_out.status.code(), Some(4));

    // Wait with explicit --title auto-registers peer with that title.
    let (wait_b_out, _) = bus.run_json(&[
        "wait",
        "worker-b",
        "--title",
        "Background Worker",
        "--timeout",
        "50ms",
        "--json",
    ]);
    assert_eq!(wait_b_out.status.code(), Some(4));

    let (list_out, list_json) = bus.run_json(&["list", "--json"]);
    assert!(list_out.status.success());
    let peers = list_json["peers"].as_array().unwrap();
    let agy_bus = peers.iter().find(|p| p["name"] == "agy-bus").unwrap();
    assert_eq!(agy_bus["title"], "Agent Bus Implementation");
    let worker_b = peers.iter().find(|p| p["name"] == "worker-b").unwrap();
    assert_eq!(worker_b["title"], "Background Worker");

    // Human list output displays titles.
    let human_list = bus.cmd().args(["list"]).output().expect("run human list");
    assert!(human_list.status.success());
    let human_list_stdout = String::from_utf8_lossy(&human_list.stdout);
    assert!(
        human_list_stdout.contains("\"Agent Bus Implementation\""),
        "expected agy-bus title in human list: {human_list_stdout}"
    );
    assert!(
        human_list_stdout.contains("\"Background Worker\""),
        "expected worker-b title in human list: {human_list_stdout}"
    );
}

#[test]
fn antigravity_auto_detects_title_and_falls_back_to_summary() {
    let bus = TempBusDir::new("agy-detect");
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock LS");
    let addr = listener.local_addr().expect("mock LS local addr");

    let long_summary = "Implementing automatic session title detection across Antigravity and Claude Code harnesses cleanly";
    assert!(long_summary.chars().count() > 80);

    let server = thread::spawn(move || {
        for expected_idx in 0..2 {
            let (mut stream, _) = listener.accept().expect("accept connection");
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut req_buf = [0u8; 4096];
            let n = stream.read(&mut req_buf).expect("read request");
            let req = String::from_utf8_lossy(&req_buf[..n]);

            assert!(
                req.starts_with("POST /product.v1.ConversationService/GetConversation HTTP/1.1\r\n"),
                "unexpected request line: {req}"
            );
            assert!(
                req.contains("x-antigravity-csrf-token: test-csrf-123\r\n"),
                "missing csrf header: {req}"
            );
            assert!(
                req.contains("Connect-Protocol-Version: 1\r\n"),
                "missing connect protocol header: {req}"
            );

            let (expected_id, resp_body) = if expected_idx == 0 {
                (
                    "conv-agy-1",
                    serde_json::json!({
                        "annotations": { "title": "Agent Bus Implementation" },
                        "state": { "summary": "Fallback should not be used" }
                    })
                    .to_string(),
                )
            } else {
                (
                    "conv-agy-2",
                    serde_json::json!({
                        "annotations": { "title": "" },
                        "state": { "summary": long_summary }
                    })
                    .to_string(),
                )
            };

            let body_part = req.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
            let req_json: Value = serde_json::from_str(body_part).expect("parse request json");
            assert_eq!(req_json["conversationId"], expected_id);

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                resp_body.len(),
                resp_body
            );
            stream.write_all(resp.as_bytes()).expect("write response");
        }
    });

    // 1) Primary title from annotations.title
    let out1 = bus
        .cmd()
        .env("ANTIGRAVITY_LS_ADDRESS", addr.to_string())
        .env("ANTIGRAVITY_CONVERSATION_ID", "conv-agy-1")
        .env("ANTIGRAVITY_CSRF_TOKEN", "test-csrf-123")
        .args(["register", "agy-primary", "--json"])
        .output()
        .expect("run agy register 1");
    assert!(
        out1.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out1.stderr)
    );
    let json1: Value = serde_json::from_slice(&out1.stdout).expect("parse reg 1");
    assert_eq!(json1["kind"], "agy");
    assert_eq!(json1["session_id"], "conv-agy-1");
    assert_eq!(json1["title"], "Agent Bus Implementation");

    // 2) Fallback to truncated state.summary when annotations.title is empty
    let out2 = bus
        .cmd()
        .env("ANTIGRAVITY_LS_ADDRESS", addr.to_string())
        .env("ANTIGRAVITY_CONVERSATION_ID", "conv-agy-2")
        .env("ANTIGRAVITY_CSRF_TOKEN", "test-csrf-123")
        .args(["register", "agy-fallback", "--json"])
        .output()
        .expect("run agy register 2");
    assert!(
        out2.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out2.stderr)
    );
    let json2: Value = serde_json::from_slice(&out2.stdout).expect("parse reg 2");
    assert_eq!(json2["kind"], "agy");
    assert_eq!(json2["session_id"], "conv-agy-2");
    let fallback_title = json2["title"].as_str().expect("fallback title string");
    assert!(
        fallback_title.chars().count() <= 80,
        "expected <= 80 chars, got {}: {fallback_title}",
        fallback_title.chars().count()
    );
    assert!(
        fallback_title.ends_with('…'),
        "expected ellipsis suffix: {fallback_title}"
    );
    assert!(fallback_title.starts_with("Implementing automatic session title"));

    server.join().expect("mock LS server thread");
}

#[cfg(target_os = "linux")]
#[test]
fn claude_code_auto_detects_session_from_ancestor_pid() {
    let bus = TempBusDir::new("claude-detect");
    let sessions_dir = bus.path().join("claude-sessions");
    fs::create_dir_all(&sessions_dir).expect("create claude sessions dir");

    let parent_pid = std::process::id();
    let session_file = sessions_dir.join(format!("{parent_pid}.json"));
    fs::write(
        &session_file,
        serde_json::json!({
            "pid": parent_pid,
            "sessionId": "claude-sess-42",
            "name": "  Claude Frontend Review  "
        })
        .to_string(),
    )
    .expect("write claude session json");

    let out = bus
        .cmd()
        .env("AGENT_BUS_CLAUDE_SESSIONS_DIR", &sessions_dir)
        .args(["register", "claude-auto", "--json"])
        .output()
        .expect("run claude register");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let reg_json: Value = serde_json::from_slice(&out.stdout).expect("parse claude register json");
    assert_eq!(reg_json["kind"], "claude");
    assert_eq!(reg_json["session_id"], "claude-sess-42");
    assert_eq!(reg_json["title"], "Claude Frontend Review");

    // Verify list --json reflects the auto-detected metadata.
    let (list_out, list_json) = bus.run_json(&["list", "--json"]);
    assert!(list_out.status.success());
    let claude = list_json["peers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "claude-auto")
        .expect("claude-auto in list");
    assert_eq!(claude["kind"], "claude");
    assert_eq!(claude["session_id"], "claude-sess-42");
    assert_eq!(claude["title"], "Claude Frontend Review");

    // Explicit --title overrides auto-detected title while keeping detected kind & session_id.
    let override_out = bus
        .cmd()
        .env("AGENT_BUS_CLAUDE_SESSIONS_DIR", &sessions_dir)
        .args([
            "register",
            "claude-auto",
            "--title",
            "Custom Override Title",
            "--json",
        ])
        .output()
        .expect("run claude register override");
    assert!(override_out.status.success());
    let override_json: Value = serde_json::from_slice(&override_out.stdout).unwrap();
    assert_eq!(override_json["kind"], "claude");
    assert_eq!(override_json["session_id"], "claude-sess-42");
    assert_eq!(override_json["title"], "Custom Override Title");
}

fn run_with_stdin(cmd: &mut Command, stdin_bytes: &[u8]) -> Output {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn command with stdin");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin_bytes)
        .expect("write stdin");
    child.wait_with_output().expect("wait command output")
}

#[test]
fn hook_session_start_agy_registers_and_emits_inject_steps_and_skips_subagents() {
    let bus = TempBusDir::new("hook-agy");
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock LS");
    let addr = listener.local_addr().expect("mock LS addr");

    let server = thread::spawn(move || {
        for expected_idx in 0..2 {
            let (mut stream, _) = listener.accept().expect("accept connection");
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut req_buf = [0u8; 4096];
            let n = stream.read(&mut req_buf).expect("read request");
            let req = String::from_utf8_lossy(&req_buf[..n]);
            let body_part = req.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
            let req_json: Value = serde_json::from_str(body_part).expect("parse request json");

            let resp_body = if expected_idx == 0 {
                assert_eq!(req_json["conversationId"], "3d99fc29-277b");
                serde_json::json!({
                    "metadata": { "parentConversationId": "" },
                    "annotations": { "title": "Agent Bus Hook Work" }
                })
                .to_string()
            } else {
                assert_eq!(req_json["conversationId"], "sub12345-child");
                serde_json::json!({
                    "metadata": { "parentConversationId": "3d99fc29-277b" },
                    "annotations": { "title": "Subagent Worker" }
                })
                .to_string()
            };

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                resp_body.len(),
                resp_body
            );
            stream.write_all(resp.as_bytes()).expect("write response");
        }
    });

    // 1) Top-level session registers and emits injectSteps JSON.
    let mut cmd_top = bus.cmd();
    cmd_top
        .env("ANTIGRAVITY_LS_ADDRESS", addr.to_string())
        .env("ANTIGRAVITY_CONVERSATION_ID", "3d99fc29-277b")
        .env("ANTIGRAVITY_CSRF_TOKEN", "csrf-hook")
        .args(["hook", "session-start", "--harness", "agy"]);
    let out_top = run_with_stdin(
        &mut cmd_top,
        br#"{"conversationId":"3d99fc29-277b","workspacePaths":["/home/user/agent-bus"]}"#,
    );
    assert!(
        out_top.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_top.stderr)
    );
    let top_json: Value = serde_json::from_slice(&out_top.stdout).expect("parse agy hook json");
    let injected = top_json["injectSteps"][0]["systemMessage"]["systemMessage"]
        .as_str()
        .expect("injected systemMessage string");
    assert_eq!(
        injected,
        "Registered on agent-bus as `agy-agent-bus-3d99` (cursor 0). On your first turn, arm `~/.local/bin/agent-bus wait agy-agent-bus-3d99 --since 0 --timeout 12h --json` in the background (WaitMsBeforeAsync: 500, NotificationTimeoutSeconds: 43200) in parallel with your first action, and re-arm after replies. Use the `agent-bus` skill for messaging."
    );

    let (list_out, list_json) = bus.run_json(&["list", "--json"]);
    assert!(list_out.status.success());
    let peers = list_json["peers"].as_array().unwrap();
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0]["name"], "agy-agent-bus-3d99");
    assert_eq!(peers[0]["kind"], "agy");
    assert_eq!(peers[0]["cwd"], "/home/user/agent-bus");
    assert_eq!(peers[0]["session_id"], "3d99fc29-277b");
    assert_eq!(peers[0]["title"], "Agent Bus Hook Work");

    // 2) Subagent with non-empty parentConversationId outputs {} and does NOT register.
    let mut cmd_sub = bus.cmd();
    cmd_sub
        .env("ANTIGRAVITY_LS_ADDRESS", addr.to_string())
        .env("ANTIGRAVITY_CONVERSATION_ID", "sub12345-child")
        .env("ANTIGRAVITY_CSRF_TOKEN", "csrf-hook")
        .args(["hook", "session-start", "--harness", "agy"]);
    let out_sub = run_with_stdin(
        &mut cmd_sub,
        br#"{"conversationId":"sub12345-child","cwd":"/home/user/agent-bus"}"#,
    );
    assert!(out_sub.status.success());
    assert_eq!(String::from_utf8_lossy(&out_sub.stdout).trim(), "{}");

    let (_, list_after_sub) = bus.run_json(&["list", "--all", "--json"]);
    assert_eq!(list_after_sub["peers"].as_array().unwrap().len(), 1);

    // 3) AGENT_BUS_DISABLE=1 skips cleanly without contacting LS or registering.
    let mut cmd_disabled = bus.cmd();
    cmd_disabled
        .env("AGENT_BUS_DISABLE", "1")
        .args(["hook", "session-start", "--harness", "agy"]);
    let out_disabled = run_with_stdin(
        &mut cmd_disabled,
        br#"{"conversationId":"dis00001","cwd":"/home/user/disabled"}"#,
    );
    assert!(out_disabled.status.success());
    assert_eq!(String::from_utf8_lossy(&out_disabled.stdout).trim(), "{}");
    let (_, list_after_disabled) = bus.run_json(&["list", "--all", "--json"]);
    assert_eq!(list_after_disabled["peers"].as_array().unwrap().len(), 1);

    // 4) session-end deregisters by conversationId and outputs {}.
    let mut cmd_end = bus.cmd();
    cmd_end.args(["hook", "session-end", "--harness", "agy"]);
    let out_end = run_with_stdin(&mut cmd_end, br#"{"conversationId":"3d99fc29-277b"}"#);
    assert!(out_end.status.success());
    assert_eq!(String::from_utf8_lossy(&out_end.stdout).trim(), "{}");
    let (_, list_after_end) = bus.run_json(&["list", "--all", "--json"]);
    assert_eq!(list_after_end["peers"].as_array().unwrap().len(), 0);

    server.join().expect("mock LS server thread");
}

#[test]
fn hook_session_start_and_end_claude_registers_writes_env_and_cleans_up() {
    let bus = TempBusDir::new("hook-claude");
    let env_file = bus.path().join("claude.env");
    let sessions_dir = bus.path().join("claude-sessions");
    fs::create_dir_all(&sessions_dir).expect("create claude sessions dir");

    #[cfg(target_os = "linux")]
    {
        let parent_pid = std::process::id();
        fs::write(
            sessions_dir.join(format!("{parent_pid}.json")),
            serde_json::json!({
                "pid": parent_pid,
                "sessionId": "816e-abcd-1234",
                "name": "Finance Dashboard",
                "kind": "interactive"
            })
            .to_string(),
        )
        .expect("write interactive claude session json");
    }

    // 1) Interactive session registers, appends AGENT_BUS_PEER to CLAUDE_ENV_FILE, and prints reminder.
    let mut cmd_start = bus.cmd();
    cmd_start
        .env("AGENT_BUS_CLAUDE_SESSIONS_DIR", &sessions_dir)
        .env("CLAUDE_ENV_FILE", &env_file)
        .args(["hook", "session-start", "--harness", "claude"]);
    let out_start = run_with_stdin(
        &mut cmd_start,
        br#"{"session_id":"816e-abcd-1234","cwd":"/tmp/personal-finance-d"}"#,
    );
    assert!(
        out_start.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_start.stderr)
    );
    let stdout = String::from_utf8_lossy(&out_start.stdout);
    assert_eq!(
        stdout.trim(),
        "Registered on agent-bus as claude-personal-finance-d-816e (cursor 0). On your first turn, arm `agent-bus wait claude-personal-finance-d-816e --since 0 --timeout 12h --json` in the background (Bash with run_in_background: true) in parallel with your first action, and re-arm after replies. Use the agent-bus skill for messaging."
    );

    let env_contents = fs::read_to_string(&env_file).expect("read CLAUDE_ENV_FILE");
    assert_eq!(
        env_contents,
        "export AGENT_BUS_PEER='claude-personal-finance-d-816e'\n"
    );

    let (list_out, list_json) = bus.run_json(&["list", "--json"]);
    assert!(list_out.status.success());
    let peers = list_json["peers"].as_array().unwrap();
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0]["name"], "claude-personal-finance-d-816e");
    assert_eq!(peers[0]["kind"], "claude");
    assert_eq!(peers[0]["cwd"], "/tmp/personal-finance-d");
    assert_eq!(peers[0]["session_id"], "816e-abcd-1234");
    #[cfg(target_os = "linux")]
    assert_eq!(peers[0]["title"], "Finance Dashboard");

    // 2) Non-interactive Claude session is skipped cleanly with empty stdout.
    #[cfg(target_os = "linux")]
    {
        let parent_pid = std::process::id();
        fs::write(
            sessions_dir.join(format!("{parent_pid}.json")),
            serde_json::json!({
                "pid": parent_pid,
                "sessionId": "9999-bg-run",
                "name": "Background Run",
                "kind": "background"
            })
            .to_string(),
        )
        .expect("write non-interactive claude session json");

        let mut cmd_bg = bus.cmd();
        cmd_bg
            .env("AGENT_BUS_CLAUDE_SESSIONS_DIR", &sessions_dir)
            .env("CLAUDE_ENV_FILE", &env_file)
            .args(["hook", "session-start", "--harness", "claude"]);
        let out_bg = run_with_stdin(
            &mut cmd_bg,
            br#"{"session_id":"9999-bg-run","cwd":"/tmp/bg-job"}"#,
        );
        assert!(out_bg.status.success());
        assert!(
            out_bg.stdout.is_empty(),
            "expected empty stdout for skipped non-interactive run, got: {}",
            String::from_utf8_lossy(&out_bg.stdout)
        );

        let (_, list_after_bg) = bus.run_json(&["list", "--all", "--json"]);
        assert_eq!(list_after_bg["peers"].as_array().unwrap().len(), 1);
    }

    // 3) AGENT_BUS_DISABLE=true exits 0 silently without registering.
    let mut cmd_disabled = bus.cmd();
    cmd_disabled
        .env("AGENT_BUS_DISABLE", "TRUE")
        .args(["hook", "session-start", "--harness", "claude"]);
    let out_disabled = run_with_stdin(
        &mut cmd_disabled,
        br#"{"session_id":"dis2222","cwd":"/tmp/disabled"}"#,
    );
    assert!(out_disabled.status.success());
    assert!(out_disabled.stdout.is_empty());

    // 4) session-end removes the peer registration cleanly and exits silently.
    let mut cmd_end = bus.cmd();
    cmd_end.args(["hook", "session-end", "--harness", "claude"]);
    let out_end = run_with_stdin(
        &mut cmd_end,
        br#"{"session_id":"816e-abcd-1234","cwd":"/tmp/personal-finance-d"}"#,
    );
    assert!(out_end.status.success());
    assert!(out_end.stdout.is_empty());

    let (_, list_after_end) = bus.run_json(&["list", "--all", "--json"]);
    assert_eq!(list_after_end["peers"].as_array().unwrap().len(), 0);
}

#[test]
fn hook_session_start_only_if_unregistered_skips_already_registered_session() {
    let bus = TempBusDir::new("hook-only-if-unregistered");

    // 1) First call registers the peer and outputs non-empty injectSteps.
    let mut cmd_first = bus.cmd();
    cmd_first.args([
        "hook",
        "session-start",
        "--harness",
        "agy",
        "--only-if-unregistered",
    ]);
    let out_first = run_with_stdin(
        &mut cmd_first,
        br#"{"conversationId":"abcd1234-5678","workspacePaths":["/home/user/agent-bus"],"lastUserInput":"hello"}"#,
    );
    assert!(
        out_first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_first.stderr)
    );
    let first_json: Value =
        serde_json::from_slice(&out_first.stdout).expect("parse first agy hook json");
    let inject_steps = first_json["injectSteps"]
        .as_array()
        .expect("injectSteps array");
    assert!(!inject_steps.is_empty());

    let (_, list_after_first) = bus.run_json(&["list", "--all", "--json"]);
    let peers_first = list_after_first["peers"].as_array().unwrap();
    assert_eq!(peers_first.len(), 1);
    assert_eq!(peers_first[0]["name"], "agy-agent-bus-abcd");
    assert_eq!(peers_first[0]["session_id"], "abcd1234-5678");

    // 2) Second call with the same conversationId outputs {} (no injectSteps) and keeps peer count at 1.
    let mut cmd_second = bus.cmd();
    cmd_second.args([
        "hook",
        "session-start",
        "--harness",
        "agy",
        "--only-if-unregistered",
    ]);
    let out_second = run_with_stdin(
        &mut cmd_second,
        br#"{"conversationId":"abcd1234-5678","workspacePaths":["/home/user/agent-bus"],"lastUserInput":"follow up"}"#,
    );
    assert!(out_second.status.success());
    assert_eq!(String::from_utf8_lossy(&out_second.stdout).trim(), "{}");

    let (_, list_after_second) = bus.run_json(&["list", "--all", "--json"]);
    assert_eq!(list_after_second["peers"].as_array().unwrap().len(), 1);

    // 3) Session previously registered manually under a different peer name with the same session_id is also skipped.
    let (reg_out, _) = bus.run_json(&[
        "register",
        "agy-custom",
        "--kind",
        "agy",
        "--session-id",
        "manual-9999-sess",
        "--json",
    ]);
    assert!(reg_out.status.success());

    let mut cmd_manual = bus.cmd();
    cmd_manual.args([
        "hook",
        "session-start",
        "--harness",
        "agy",
        "--only-if-unregistered",
    ]);
    let out_manual = run_with_stdin(
        &mut cmd_manual,
        br#"{"conversationId":"manual-9999-sess","workspacePaths":["/home/user/other-repo"],"lastUserInput":"hi"}"#,
    );
    assert!(out_manual.status.success());
    assert_eq!(String::from_utf8_lossy(&out_manual.stdout).trim(), "{}");

    let (_, list_after_manual) = bus.run_json(&["list", "--all", "--json"]);
    assert_eq!(list_after_manual["peers"].as_array().unwrap().len(), 2);

    // 4) Claude harness also skips silently (empty stdout) when session_id is already registered.
    let mut cmd_claude = bus.cmd();
    cmd_claude.args([
        "hook",
        "session-start",
        "--harness",
        "claude",
        "--only-if-unregistered",
    ]);
    let out_claude = run_with_stdin(
        &mut cmd_claude,
        br#"{"session_id":"manual-9999-sess","cwd":"/home/user/other-repo"}"#,
    );
    assert!(out_claude.status.success());
    assert!(out_claude.stdout.is_empty());
    let (_, list_after_claude) = bus.run_json(&["list", "--all", "--json"]);
    assert_eq!(list_after_claude["peers"].as_array().unwrap().len(), 2);
}

#[cfg(target_os = "linux")]
#[test]
fn wait_does_not_busy_loop_while_idle() {
    let bus = TempBusDir::new("idle-cpu");
    let child = bus
        .cmd()
        .args(["wait", "idle-peer", "--timeout", "10s", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn idle wait");

    let pid = child.id();
    // Wait until the peer is listening, then let it idle for 500ms.
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let (_, list) = bus.run_json(&["list", "--json"]);
        if list["peers"]
            .as_array()
            .is_some_and(|p| p.iter().any(|x| x["name"] == "idle-peer" && x["status"] == "listening"))
        {
            break;
        }
        assert!(Instant::now() < deadline, "idle-peer did not enter listening state");
        thread::sleep(Duration::from_millis(10));
    }

    let read_cpu_ticks = |pid: u32| -> u64 {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).expect("read /proc/pid/stat");
        let after_comm = stat.rfind(')').expect("closing paren in stat") + 2;
        let fields: Vec<&str> = stat[after_comm..].split_whitespace().collect();
        // After state (idx 0): utime is idx 11, stime is idx 12.
        let utime: u64 = fields[11].parse().expect("parse utime");
        let stime: u64 = fields[12].parse().expect("parse stime");
        utime + stime
    };

    let t0 = read_cpu_ticks(pid);
    thread::sleep(Duration::from_millis(500));
    let t1 = read_cpu_ticks(pid);

    // Cleanly wake it via send so we also confirm inotify still wakes after filtering Access events.
    let (send_out, _) = bus.run_json(&["send", "idle-peer", "wake up", "--from", "tester", "--json"]);
    assert!(send_out.status.success());
    let out = child.wait_with_output().expect("wait child");
    assert_eq!(out.status.code(), Some(0));

    let delta_ticks = t1.saturating_sub(t0);
    // At 100 Hz (USER_HZ), 500ms of busy-looping burns ~45-50+ ticks; sleeping on inotify burns 0.
    assert!(
        delta_ticks <= 5,
        "wait busy-looped while idle: consumed {delta_ticks} CPU ticks over 500ms wall time"
    );
}

#[test]
fn hook_skips_subagents_fail_closed_for_agy_and_claude() {
    let bus = TempBusDir::new("hook-subagent-filter");

    // 1) Agy without ANTIGRAVITY_LS_ADDRESS and missing/empty lastUserInput fails closed -> {}.
    let mut cmd_no_input = bus.cmd();
    cmd_no_input.args(["hook", "session-start", "--harness", "agy"]);
    let out_no_input = run_with_stdin(
        &mut cmd_no_input,
        br#"{"conversationId":"sub1-0000","workspacePaths":["/home/user/repo"],"lastUserInput":""}"#,
    );
    assert!(out_no_input.status.success());
    assert_eq!(String::from_utf8_lossy(&out_no_input.stdout).trim(), "{}");

    // 2) Agy with SYSTEM_SDK transcript line 1 is skipped even if lastUserInput is present.
    let sub_transcript = bus.path().join("sub-transcript.jsonl");
    fs::write(
        &sub_transcript,
        "{\"step_index\":0,\"source\":\"SYSTEM_SDK\",\"type\":\"SYSTEM_MESSAGE\",\"content\":\"task\"}\n",
    )
    .expect("write subagent transcript");
    let sub_payload = serde_json::json!({
        "conversationId": "sub2-0000",
        "workspacePaths": ["/home/user/repo"],
        "lastUserInput": "some text",
        "transcriptPath": sub_transcript.to_string_lossy(),
    })
    .to_string();
    let mut cmd_sub_tr = bus.cmd();
    cmd_sub_tr.args(["hook", "session-start", "--harness", "agy"]);
    let out_sub_tr = run_with_stdin(&mut cmd_sub_tr, sub_payload.as_bytes());
    assert!(out_sub_tr.status.success());
    assert_eq!(String::from_utf8_lossy(&out_sub_tr.stdout).trim(), "{}");

    // 3) Top-level Agy with non-empty lastUserInput + USER_INPUT transcript registers cleanly.
    let user_transcript = bus.path().join("user-transcript.jsonl");
    fs::write(
        &user_transcript,
        "{\"step_index\":0,\"source\":\"USER_EXPLICIT\",\"type\":\"USER_INPUT\",\"content\":\"hi\"}\n",
    )
    .expect("write user transcript");
    let top_payload = serde_json::json!({
        "conversationId": "top1-9999",
        "workspacePaths": ["/home/user/my-app"],
        "lastUserInput": "hi",
        "transcriptPath": user_transcript.to_string_lossy(),
    })
    .to_string();
    let mut cmd_top = bus.cmd();
    cmd_top.args([
        "hook",
        "session-start",
        "--harness",
        "agy",
        "--only-if-unregistered",
    ]);
    let out_top = run_with_stdin(&mut cmd_top, top_payload.as_bytes());
    assert!(out_top.status.success());
    let top_json: Value = serde_json::from_slice(&out_top.stdout).expect("parse top json");
    assert!(!top_json["injectSteps"].as_array().unwrap().is_empty());

    // 4) Claude Code subagent (agent_id / agent_type set) is skipped on both session-start and session-end.
    let mut cmd_cc_parent = bus.cmd();
    cmd_cc_parent.args(["hook", "session-start", "--harness", "claude"]);
    let out_cc_parent = run_with_stdin(
        &mut cmd_cc_parent,
        br#"{"session_id":"ccparent-1111","cwd":"/home/user/my-app"}"#,
    );
    assert!(out_cc_parent.status.success());
    assert!(!out_cc_parent.stdout.is_empty());

    let mut cmd_cc_sub_start = bus.cmd();
    cmd_cc_sub_start.args(["hook", "session-start", "--harness", "claude"]);
    let out_cc_sub_start = run_with_stdin(
        &mut cmd_cc_sub_start,
        br#"{"session_id":"ccsub-2222","cwd":"/home/user/my-app","agent_id":"subagent-abc","agent_type":"Explore"}"#,
    );
    assert!(out_cc_sub_start.status.success());
    assert!(out_cc_sub_start.stdout.is_empty());

    // Subagent session-end sharing parent session_id must NOT deregister the parent peer.
    let mut cmd_cc_sub_end = bus.cmd();
    cmd_cc_sub_end.args(["hook", "session-end", "--harness", "claude"]);
    let out_cc_sub_end = run_with_stdin(
        &mut cmd_cc_sub_end,
        br#"{"session_id":"ccparent-1111","cwd":"/home/user/my-app","agent_id":"subagent-abc"}"#,
    );
    assert!(out_cc_sub_end.status.success());

    let (_, list_final) = bus.run_json(&["list", "--all", "--json"]);
    let peers = list_final["peers"].as_array().unwrap();
    let names: Vec<&str> = peers.iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["agy-my-app-top1", "claude-my-app-ccpa"]);
}

#[test]
fn hook_session_start_reuses_existing_peer_across_compact_and_cwd_change() {
    let bus = TempBusDir::new("hook-claude-compact");
    let env_file = bus.path().join("claude.env");

    // 1) Initial startup in /tmp/game registers claude-game-2a58 at cursor 0.
    let mut cmd_start = bus.cmd();
    cmd_start
        .env("CLAUDE_ENV_FILE", &env_file)
        .args(["hook", "session-start", "--harness", "claude"]);
    let out_start = run_with_stdin(
        &mut cmd_start,
        br#"{"session_id":"2a58-abcd-9999","cwd":"/tmp/game","source":"startup"}"#,
    );
    assert!(
        out_start.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_start.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out_start.stdout)
            .contains("Registered on agent-bus as claude-game-2a58 (cursor 0).")
    );
    assert_eq!(
        fs::read_to_string(&env_file).unwrap(),
        "export AGENT_BUS_PEER='claude-game-2a58'\n"
    );

    // 2) Receive and read two messages so cursor advances to 2.
    let (s1, _) = bus.run_json(&["send", "claude-game-2a58", "msg 1", "--from", "agy", "--json"]);
    let (s2, _) = bus.run_json(&["send", "claude-game-2a58", "msg 2", "--from", "agy", "--json"]);
    assert!(s1.status.success() && s2.status.success());
    let (read_out, read_json) = bus.run_json(&["read", "claude-game-2a58", "--json"]);
    assert!(read_out.status.success());
    assert_eq!(read_json["cursor"], 2);

    // 3) Context compaction from a different cwd reuses claude-game-2a58, keeps cursor 2,
    //    prints the reminder with the existing name+cursor, and avoids duplicating CLAUDE_ENV_FILE.
    let mut cmd_compact = bus.cmd();
    cmd_compact
        .env("CLAUDE_ENV_FILE", &env_file)
        .args(["hook", "session-start", "--harness", "claude"]);
    let out_compact = run_with_stdin(
        &mut cmd_compact,
        br#"{"session_id":"2a58-abcd-9999","cwd":"/tmp/work","source":"compact"}"#,
    );
    assert!(out_compact.status.success());
    let compact_stdout = String::from_utf8_lossy(&out_compact.stdout);
    assert!(
        compact_stdout.contains("Registered on agent-bus as claude-game-2a58 (cursor 2)."),
        "expected existing peer and cursor 2 on compact, got: {compact_stdout}"
    );
    assert!(
        compact_stdout.contains("agent-bus wait claude-game-2a58 --since 2"),
        "expected wait reminder with existing peer and cursor 2, got: {compact_stdout}"
    );
    assert_eq!(
        fs::read_to_string(&env_file).unwrap(),
        "export AGENT_BUS_PEER='claude-game-2a58'\n"
    );

    let (_, list_after_compact) = bus.run_json(&["list", "--all", "--json"]);
    let peers = list_after_compact["peers"].as_array().unwrap();
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0]["name"], "claude-game-2a58");
    assert_eq!(peers[0]["cursor"], 2);

    // 4) Resume from another cwd with a fresh CLAUDE_ENV_FILE still keeps the same single peer
    //    and writes the existing name to the fresh env file.
    let fresh_env_file = bus.path().join("claude-resume.env");
    let mut cmd_resume = bus.cmd();
    cmd_resume
        .env("CLAUDE_ENV_FILE", &fresh_env_file)
        .args(["hook", "session-start", "--harness", "claude"]);
    let out_resume = run_with_stdin(
        &mut cmd_resume,
        br#"{"session_id":"2a58-abcd-9999","cwd":"/tmp/films","source":"resume"}"#,
    );
    assert!(out_resume.status.success());
    assert!(
        String::from_utf8_lossy(&out_resume.stdout)
            .contains("Registered on agent-bus as claude-game-2a58 (cursor 2).")
    );
    assert_eq!(
        fs::read_to_string(&fresh_env_file).unwrap(),
        "export AGENT_BUS_PEER='claude-game-2a58'\n"
    );

    let (_, list_after_resume) = bus.run_json(&["list", "--all", "--json"]);
    assert_eq!(list_after_resume["peers"].as_array().unwrap().len(), 1);

    // 5) If a pre-existing legacy duplicate peer shares session_id (at cursor 0), session-start
    //    prefers the higher-cursor peer and session-end removes ALL peers for that session_id.
    let (dup_out, _) = bus.run_json(&[
        "register",
        "claude-aaa-legacy-2a58",
        "--kind",
        "claude",
        "--session-id",
        "2a58-abcd-9999",
        "--json",
    ]);
    assert!(dup_out.status.success());

    let mut cmd_prefer = bus.cmd();
    cmd_prefer.args(["hook", "session-start", "--harness", "claude"]);
    let out_prefer = run_with_stdin(
        &mut cmd_prefer,
        br#"{"session_id":"2a58-abcd-9999","cwd":"/tmp/world","source":"compact"}"#,
    );
    assert!(out_prefer.status.success());
    assert!(
        String::from_utf8_lossy(&out_prefer.stdout)
            .contains("Registered on agent-bus as claude-game-2a58 (cursor 2).")
    );

    let mut cmd_end = bus.cmd();
    cmd_end.args(["hook", "session-end", "--harness", "claude"]);
    let out_end = run_with_stdin(
        &mut cmd_end,
        br#"{"session_id":"2a58-abcd-9999","cwd":"/tmp/world"}"#,
    );
    assert!(out_end.status.success());

    let (_, list_after_end) = bus.run_json(&["list", "--all", "--json"]);
    assert_eq!(
        list_after_end["peers"].as_array().unwrap().len(),
        0,
        "session-end must remove all peers sharing session_id"
    );
}

#[test]
fn hook_claude_env_file_heals_nul_bytes_and_deduplicates_peer_exports() {
    let bus = TempBusDir::new("hook-claude-env-heal");
    let env_file = bus.path().join("sessionstart-hook-0.sh");

    // Seed a crash-corrupted CLAUDE_ENV_FILE containing duplicate AGENT_BUS_PEER lines,
    // a separate unrelated export that must be preserved, and a run of NUL bytes.
    let mut corrupted = Vec::new();
    corrupted.extend_from_slice(b"export OTHER_VAR='keep-me'\n");
    corrupted.extend_from_slice(b"export AGENT_BUS_PEER='claude-old-name-9c44'\n");
    corrupted.extend_from_slice(b"export AGENT_BUS_PEER='claude-old-name-9c44'\n");
    corrupted.extend_from_slice(&[0u8; 40]);
    corrupted.extend_from_slice(b"export AGENT_BUS_PEER='claude-main-ws'\n");
    fs::write(&env_file, &corrupted).expect("write corrupted env file");

    let (reg_out, _) = bus.run_json(&[
        "register",
        "claude-main-ws",
        "--kind",
        "claude",
        "--session-id",
        "9c44-c8db-49c9",
        "--json",
    ]);
    assert!(reg_out.status.success());

    let mut cmd = bus.cmd();
    cmd.env("CLAUDE_ENV_FILE", &env_file)
        .args(["hook", "session-start", "--harness", "claude"]);
    let out = run_with_stdin(
        &mut cmd,
        br#"{"session_id":"9c44-c8db-49c9","cwd":"/tmp/other","source":"resume"}"#,
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let healed = fs::read(&env_file).expect("read healed env file");
    assert!(
        !healed.contains(&0),
        "healed CLAUDE_ENV_FILE must contain zero NUL bytes: {healed:?}"
    );
    assert_eq!(
        String::from_utf8(healed).expect("valid utf8"),
        "export OTHER_VAR='keep-me'\nexport AGENT_BUS_PEER='claude-main-ws'\n"
    );
}
