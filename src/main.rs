mod bus;
mod cli;
mod detect;

use bus::{
    Bus, Message, PeerKind, default_cwd, non_empty_env, now_unix_secs, parse_duration,
    parse_iso8601_unix_secs, peer_status, validate_peer_name,
};
use clap::Parser;
use cli::{
    Cli, Command, HookArgs, HookCommand, HookHarness, HookSessionStartArgs, LeaveArgs, LeaveOutput,
    ListArgs, ListOutput, MessagesOutput, PeerListEntry, ReadArgs, RegisterArgs, RegisterOutput,
    SendArgs, SendOutput, WaitArgs, WaitTimeoutOutput, print_json, print_messages_human,
};
use notify::{RecursiveMode, Watcher};
use std::fs::OpenOptions;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

const COALESCE_WINDOW: Duration = Duration::from_millis(15);
const ACTIVE_WINDOW_SECS: u64 = 86_400;

enum WaitEvent {
    FsChange,
    Interrupted,
}

struct WaitGuard {
    bus: Bus,
    peer: String,
    pid: u32,
    armed: Arc<AtomicBool>,
}

impl WaitGuard {
    fn new(bus: Bus, peer: String, pid: u32) -> Self {
        Self {
            bus,
            peer,
            pid,
            armed: Arc::new(AtomicBool::new(true)),
        }
    }

    fn disarm(&self) {
        self.armed.store(false, Ordering::SeqCst);
    }
}

impl Drop for WaitGuard {
    fn drop(&mut self) {
        if self.armed.swap(false, Ordering::SeqCst) {
            let _ = self.bus.clear_wait_pid(&self.peer, self.pid);
        }
    }
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            let code = if err.use_stderr() { 1 } else { 0 };
            let _ = err.print();
            return ExitCode::from(code);
        }
    };

    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(1)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    if let Command::Hook(args) = cli.command {
        return cmd_hook(args);
    }
    let bus = Bus::open_default()?;
    match cli.command {
        Command::Register(args) => cmd_register(&bus, args),
        Command::List(args) => cmd_list(&bus, args),
        Command::Send(args) => cmd_send(&bus, args),
        Command::Wait(args) => cmd_wait(&bus, args),
        Command::Read(args) => cmd_read(&bus, args),
        Command::Leave(args) => cmd_leave(&bus, args),
        Command::Hook(_) => unreachable!(),
    }
}

fn normalize_non_empty(raw: Option<String>) -> Option<String> {
    raw.and_then(|v| {
        let trimmed = v.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn cmd_register(bus: &Bus, args: RegisterArgs) -> Result<ExitCode, String> {
    let detected = detect::detect_session();
    let kind = args.kind.or(detected.kind).unwrap_or(PeerKind::Other);
    let session_id = normalize_non_empty(args.session_id).or(detected.session_id);
    let title = normalize_non_empty(args.title).or(detected.title);

    let (record, latest_id) = bus.register_peer(&args.name, kind, args.cwd, session_id, title)?;

    if args.json {
        let out = RegisterOutput {
            name: record.name,
            kind: record.kind,
            title: record.title,
            cwd: record.cwd,
            session_id: record.session_id,
            cursor: record.cursor,
            latest_id,
            registered_at: record.registered_at,
            last_seen: record.last_seen,
        };
        print_json(&out)?;
    } else {
        match &record.title {
            Some(t) => println!(
                "registered {} {:?} (kind={}, cursor={}, latest_id={})",
                record.name, t, record.kind, record.cursor, latest_id
            ),
            None => println!(
                "registered {} (kind={}, cursor={}, latest_id={})",
                record.name, record.kind, record.cursor, latest_id
            ),
        }
    }
    Ok(ExitCode::from(0))
}

fn cmd_list(bus: &Bus, args: ListArgs) -> Result<ExitCode, String> {
    let peers = bus.list_peers()?;
    let cutoff = now_unix_secs().saturating_sub(ACTIVE_WINDOW_SECS);
    let mut entries = Vec::new();

    for peer in peers {
        let (status, wait_pid) = peer_status(&peer);
        let recently_seen =
            parse_iso8601_unix_secs(&peer.last_seen).is_some_and(|ts| ts >= cutoff);
        if !args.all && status != "listening" && !recently_seen {
            continue;
        }
        let unread = bus.count_unread(&peer.name, peer.cursor)?;
        entries.push(PeerListEntry {
            name: peer.name,
            kind: peer.kind,
            title: peer.title,
            status,
            wait_pid,
            cwd: peer.cwd,
            session_id: peer.session_id,
            cursor: peer.cursor,
            unread,
            last_seen: peer.last_seen,
        });
    }

    if args.json {
        print_json(&ListOutput { peers: entries })?;
    } else if entries.is_empty() {
        println!("(no peers)");
    } else {
        for p in &entries {
            let pid_info = match p.wait_pid {
                Some(pid) => format!(" pid={pid}"),
                None => String::new(),
            };
            let title_col = match &p.title {
                Some(t) => format!("\t{t:?}"),
                None => String::new(),
            };
            println!(
                "{}\t{}\t{}{}{}\tunread={}\tcursor={}\tlast_seen={}\tcwd={}",
                p.name, p.status, p.kind, pid_info, title_col, p.unread, p.cursor, p.last_seen, p.cwd
            );
        }
    }
    Ok(ExitCode::from(0))
}

fn cmd_send(bus: &Bus, args: SendArgs) -> Result<ExitCode, String> {
    validate_peer_name(&args.to)?;
    validate_peer_name(&args.from)?;
    let body = resolve_send_body(&args)?;

    let (msg, recipient_listening) = bus.send_message(&args.from, &args.to, body, args.reply_to)?;

    if args.json {
        let out = SendOutput {
            id: msg.id,
            from: msg.from,
            to: msg.to,
            body: msg.body,
            reply_to: msg.reply_to,
            ts: msg.ts,
            recipient_listening,
        };
        print_json(&out)?;
    } else {
        let status = if recipient_listening {
            "listening"
        } else {
            "idle"
        };
        println!("sent #{} to {} (recipient: {})", msg.id, msg.to, status);
    }
    Ok(ExitCode::from(0))
}

fn resolve_send_body(args: &SendArgs) -> Result<String, String> {
    let read_stdin = args.stdin || args.message.as_deref() == Some("-");
    if args.stdin && matches!(args.message.as_deref(), Some(m) if m != "-") {
        return Err("cannot specify both --stdin and a positional message".to_string());
    }
    let body = if read_stdin {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("failed to read message from stdin: {e}"))?;
        buf
    } else {
        args.message.clone().ok_or_else(|| {
            "message is required (pass positional message, '-', or --stdin)".to_string()
        })?
    };
    if body.is_empty() {
        return Err("message body cannot be empty".to_string());
    }
    Ok(body)
}

fn cmd_wait(bus: &Bus, args: WaitArgs) -> Result<ExitCode, String> {
    validate_peer_name(&args.name)?;
    let timeout = parse_duration(&args.timeout)?;
    let my_pid = std::process::id();

    let inbox_dir = bus.ensure_inbox(&args.name)?;

    let (tx, rx) = mpsc::channel::<WaitEvent>();
    let interrupted = Arc::new(AtomicBool::new(false));
    {
        let tx_sig = tx.clone();
        let flag = Arc::clone(&interrupted);
        ctrlc::set_handler(move || {
            flag.store(true, Ordering::SeqCst);
            let _ = tx_sig.send(WaitEvent::Interrupted);
        })
        .map_err(|e| format!("failed to install signal handler: {e}"))?;
    }

    // Start watching BEFORE entering wait and BEFORE initial scan so no rename can be missed.
    // Ignore Access/Remove/Metadata events so our own read_dir() scans never self-trigger inotify.
    let tx_fs = tx.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let should_wake = match res {
            Ok(ev) => matches!(
                ev.kind,
                notify::EventKind::Create(_)
                    | notify::EventKind::Modify(
                        notify::event::ModifyKind::Name(_)
                            | notify::event::ModifyKind::Data(_)
                            | notify::event::ModifyKind::Any
                    )
                    | notify::EventKind::Any
            ),
            Err(_) => true,
        };
        if should_wake {
            let _ = tx_fs.send(WaitEvent::FsChange);
        }
    })
    .map_err(|e| format!("failed to initialize filesystem watcher: {e}"))?;
    watcher
        .watch(&inbox_dir, RecursiveMode::NonRecursive)
        .map_err(|e| format!("failed to watch inbox {}: {e}", inbox_dir.display()))?;

    let detected = detect::detect_session();
    let kind = args.kind.or(detected.kind);
    let title = normalize_non_empty(args.title).or(detected.title);
    let peer = bus.enter_wait(&args.name, kind, detected.session_id, title, my_pid)?;
    let guard = WaitGuard::new(bus.clone(), args.name.clone(), my_pid);
    let effective_cursor = args.since.unwrap_or(peer.cursor);

    let deliver = |messages: Vec<Message>| -> Result<ExitCode, String> {
        let max_id = messages.last().map(|m| m.id).unwrap_or(effective_cursor);
        bus.finish_wait(&args.name, my_pid, Some(max_id))?;
        guard.disarm();
        if args.json {
            print_json(&MessagesOutput {
                peer: args.name.clone(),
                cursor: max_id,
                messages,
            })?;
        } else {
            print_messages_human(&messages, max_id);
        }
        Ok(ExitCode::from(0))
    };

    // Initial scan after watcher is armed.
    let initial = bus.read_messages_since(&args.name, effective_cursor)?;
    if !initial.is_empty() {
        return deliver(initial);
    }

    let deadline = Instant::now() + timeout;
    loop {
        if interrupted.load(Ordering::SeqCst) {
            bus.clear_wait_pid(&args.name, my_pid)?;
            guard.disarm();
            eprintln!("interrupted while waiting for {}", args.name);
            return Ok(ExitCode::from(1));
        }

        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }

        match rx.recv_timeout(remaining) {
            Ok(WaitEvent::Interrupted) => {
                bus.clear_wait_pid(&args.name, my_pid)?;
                guard.disarm();
                eprintln!("interrupted while waiting for {}", args.name);
                return Ok(ExitCode::from(1));
            }
            Ok(WaitEvent::FsChange) => {
                // Drain any already-queued events.
                while let Ok(ev) = rx.try_recv() {
                    if matches!(ev, WaitEvent::Interrupted) {
                        bus.clear_wait_pid(&args.name, my_pid)?;
                        guard.disarm();
                        eprintln!("interrupted while waiting for {}", args.name);
                        return Ok(ExitCode::from(1));
                    }
                }

                let mut messages = bus.read_messages_since(&args.name, effective_cursor)?;
                if messages.is_empty() {
                    continue;
                }

                // Brief coalesce window to batch back-to-back burst writes cleanly.
                let coalesce_until =
                    (Instant::now() + COALESCE_WINDOW).min(deadline);
                let mut saw_more = false;
                loop {
                    let wait_left = coalesce_until.saturating_duration_since(Instant::now());
                    if wait_left.is_zero() {
                        break;
                    }
                    match rx.recv_timeout(wait_left) {
                        Ok(WaitEvent::FsChange) => {
                            saw_more = true;
                        }
                        Ok(WaitEvent::Interrupted) => {
                            bus.clear_wait_pid(&args.name, my_pid)?;
                            guard.disarm();
                            eprintln!("interrupted while waiting for {}", args.name);
                            return Ok(ExitCode::from(1));
                        }
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
                if saw_more {
                    messages = bus.read_messages_since(&args.name, effective_cursor)?;
                }
                if !messages.is_empty() {
                    return deliver(messages);
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                let final_scan = bus.read_messages_since(&args.name, effective_cursor)?;
                if !final_scan.is_empty() {
                    return deliver(final_scan);
                }
                break;
            }
            Err(RecvTimeoutError::Disconnected) => {
                bus.clear_wait_pid(&args.name, my_pid)?;
                guard.disarm();
                return Err("watcher channel disconnected unexpectedly".to_string());
            }
        }
    }

    drop(watcher);
    bus.clear_wait_pid(&args.name, my_pid)?;
    guard.disarm();

    if args.json {
        print_json(&WaitTimeoutOutput {
            peer: args.name,
            cursor: effective_cursor,
            messages: Vec::new(),
            timed_out: true,
        })?;
    } else {
        eprintln!(
            "timed out waiting for messages for {} (cursor: {})",
            args.name, effective_cursor
        );
    }
    Ok(ExitCode::from(4))
}

fn cmd_read(bus: &Bus, args: ReadArgs) -> Result<ExitCode, String> {
    validate_peer_name(&args.name)?;
    let stored_cursor = bus.read_peer(&args.name)?.map(|p| p.cursor).unwrap_or(0);
    let effective_cursor = args.since.unwrap_or(stored_cursor);

    let mut messages = bus.read_messages_since(&args.name, effective_cursor)?;
    if let Some(limit) = args.limit {
        messages.truncate(limit);
    }

    let reported_cursor = if args.peek {
        stored_cursor
    } else if let Some(last) = messages.last() {
        bus.advance_cursor(&args.name, last.id)?;
        last.id
    } else {
        stored_cursor
    };

    if args.json {
        print_json(&MessagesOutput {
            peer: args.name,
            cursor: reported_cursor,
            messages,
        })?;
    } else {
        print_messages_human(&messages, reported_cursor);
    }
    Ok(ExitCode::from(0))
}

fn cmd_leave(bus: &Bus, args: LeaveArgs) -> Result<ExitCode, String> {
    let (removed, purged) = bus.leave_peer(&args.name, args.purge)?;
    if args.json {
        print_json(&LeaveOutput {
            name: args.name,
            removed,
            purged,
        })?;
    } else {
        println!(
            "left {} (removed={}, purged={})",
            args.name, removed, purged
        );
    }
    Ok(ExitCode::from(0))
}

#[derive(Default)]
struct HookInput {
    session_id: Option<String>,
    cwd: Option<String>,
    last_user_input: Option<String>,
    transcript_path: Option<String>,
    is_subagent_hint: bool,
}

fn read_hook_stdin() -> HookInput {
    let mut stdin = io::stdin();
    if stdin.is_terminal() {
        return HookInput::default();
    }
    let mut raw = String::new();
    if stdin.read_to_string(&mut raw).is_err() || raw.trim().is_empty() {
        return HookInput::default();
    }
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return HookInput::default();
    };

    let non_empty_str = |v: Option<&serde_json::Value>| -> Option<String> {
        v.and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };

    let session_id = non_empty_str(json.get("conversationId"))
        .or_else(|| non_empty_str(json.get("session_id")));
    let cwd = non_empty_str(json.get("cwd")).or_else(|| {
        json.get("workspacePaths")
            .and_then(serde_json::Value::as_array)
            .and_then(|arr| arr.iter().find_map(|v| non_empty_str(Some(v))))
    });
    let last_user_input = non_empty_str(json.get("lastUserInput"));
    let transcript_path = non_empty_str(json.get("transcriptPath"))
        .or_else(|| non_empty_str(json.get("transcript_path")));
    let is_subagent_hint = [
        "parentConversationId",
        "agent_id",
        "agentId",
        "agent_type",
        "agentType",
    ]
    .iter()
    .any(|key| non_empty_str(json.get(*key)).is_some());

    HookInput {
        session_id,
        cwd,
        last_user_input,
        transcript_path,
        is_subagent_hint,
    }
}

fn transcript_starts_as_subagent(path: &str) -> bool {
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let mut reader = io::BufReader::new(file);
    let mut first_line = String::new();
    if reader.read_line(&mut first_line).is_err() || first_line.trim().is_empty() {
        return false;
    }
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&first_line) else {
        return false;
    };
    let source = json.get("source").and_then(serde_json::Value::as_str);
    let step_type = json.get("type").and_then(serde_json::Value::as_str);
    source == Some("SYSTEM_SDK")
        || (step_type == Some("SYSTEM_MESSAGE") && source != Some("USER_EXPLICIT"))
}

fn is_bus_disabled() -> bool {
    std::env::var("AGENT_BUS_DISABLE").ok().is_some_and(|v| {
        let t = v.trim();
        t == "1" || t.eq_ignore_ascii_case("true")
    })
}

fn emit_hook_noop(harness: HookHarness) -> ExitCode {
    if harness == HookHarness::Agy {
        println!("{{}}");
    }
    ExitCode::from(0)
}

fn cmd_hook(args: HookArgs) -> Result<ExitCode, String> {
    match args.action {
        HookCommand::SessionStart(args) => cmd_hook_session_start(args),
        HookCommand::SessionEnd(h) => cmd_hook_session_end(h.harness),
    }
}

fn cmd_hook_session_start(args: HookSessionStartArgs) -> Result<ExitCode, String> {
    let harness = args.harness;
    let input = read_hook_stdin();
    if is_bus_disabled() || input.is_subagent_hint {
        return Ok(emit_hook_noop(harness));
    }

    let detected = match harness {
        HookHarness::Agy => detect::detect_session_with_agy_id(input.session_id.as_deref()),
        HookHarness::Claude => detect::detect_session(),
    };

    match harness {
        HookHarness::Agy => {
            if detected.is_subagent {
                return Ok(emit_hook_noop(harness));
            }
            if input
                .transcript_path
                .as_deref()
                .is_some_and(transcript_starts_as_subagent)
            {
                return Ok(emit_hook_noop(harness));
            }
            // When ANTIGRAVITY_LS_ADDRESS is absent (normal Antigravity hook env), fail closed:
            // require a real user prompt (lastUserInput) so subagents never register.
            if !detected.agy_verified_top_level && input.last_user_input.is_none() {
                return Ok(emit_hook_noop(harness));
            }
        }
        HookHarness::Claude => {
            if detected.is_interactive == Some(false)
                || non_empty_env("CLAUDE_CODE_SUBAGENT").is_some()
            {
                return Ok(emit_hook_noop(harness));
            }
        }
    }

    let kind = harness.peer_kind();
    let cwd = input.cwd.unwrap_or_else(default_cwd);
    let session_id = input.session_id.or(detected.session_id);
    let title = detected.title;

    let bus = Bus::open_default()?;
    if args.only_if_unregistered
        && let Some(ref sid) = session_id
        && bus
            .list_peers()?
            .iter()
            .any(|peer| peer.session_id.as_deref() == Some(sid.as_str()))
    {
        return Ok(emit_hook_noop(harness));
    }

    let peer_name = detect::derive_peer_name(kind, &cwd, session_id.as_deref());
    let (record, _latest_id) = bus.register_peer(&peer_name, kind, Some(cwd), session_id, title)?;
    let cursor = record.cursor;

    match harness {
        HookHarness::Agy => {
            let message = format!(
                "Registered on agent-bus as `{peer_name}` (cursor {cursor}). On your first turn, arm `~/.local/bin/agent-bus wait {peer_name} --since {cursor} --timeout 12h --json` in the background (WaitMsBeforeAsync: 500, NotificationTimeoutSeconds: 43200) in parallel with your first action, and re-arm after replies. Use the `agent-bus` skill for messaging."
            );
            let payload = serde_json::json!({
                "injectSteps": [
                    {
                        "systemMessage": {
                            "systemMessage": message
                        }
                    }
                ]
            });
            print_json(&payload)?;
        }
        HookHarness::Claude => {
            if let Some(env_file) = non_empty_env("CLAUDE_ENV_FILE")
                && let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&env_file)
            {
                let _ = writeln!(file, "export AGENT_BUS_PEER='{peer_name}'");
            }
            println!(
                "Registered on agent-bus as {peer_name} (cursor {cursor}). On your first turn, arm `agent-bus wait {peer_name} --since {cursor} --timeout 12h --json` in the background (Bash with run_in_background: true) in parallel with your first action, and re-arm after replies. Use the agent-bus skill for messaging."
            );
        }
    }

    Ok(ExitCode::from(0))
}

fn cmd_hook_session_end(harness: HookHarness) -> Result<ExitCode, String> {
    let input = read_hook_stdin();
    if is_bus_disabled() || input.is_subagent_hint {
        return Ok(emit_hook_noop(harness));
    }

    let kind = harness.peer_kind();
    let cwd = input.cwd.unwrap_or_else(default_cwd);
    let session_id = input.session_id.or_else(|| match harness {
        HookHarness::Agy => non_empty_env("ANTIGRAVITY_CONVERSATION_ID"),
        HookHarness::Claude => detect::detect_session().session_id,
    });

    let bus = Bus::open_default()?;
    let mut removed_any = false;
    if let Some(ref sid) = session_id {
        for peer in bus.list_peers()? {
            if peer.session_id.as_deref() == Some(sid.as_str()) {
                let _ = bus.leave_peer(&peer.name, false);
                removed_any = true;
            }
        }
    }
    if !removed_any {
        let fallback_name = detect::derive_peer_name(kind, &cwd, session_id.as_deref());
        let _ = bus.leave_peer(&fallback_name, false);
    }

    Ok(emit_hook_noop(harness))
}
