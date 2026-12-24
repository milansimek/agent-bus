mod bus;
mod cli;
mod config;
mod detect;
mod remote;
mod server;

use bus::{
    Bus, Message, PeerKind, default_cwd, non_empty_env, now_unix_secs, parse_duration,
    parse_iso8601_unix_secs, peer_status, validate_peer_name,
};
use clap::Parser;
use cli::{
    Cli, Command, ConfigClearArgs, ConfigClearOutput, ConfigCommand, ConfigSetArgs,
    ConfigSetOutput, ConfigShowArgs, ConfigShowOutput, HookArgs, HookCommand, HookHarness,
    HookSessionStartArgs, LeaveArgs, LeaveOutput, ListArgs, ListOutput, MessagesOutput,
    PeerListEntry, ReadArgs, RegisterArgs, RegisterOutput, RegisterRequest, SendArgs, SendOutput,
    SendRequest, WaitArgs, WaitTimeoutOutput, print_json, print_messages_human,
};
use notify::{RecursiveMode, Watcher};
use remote::{RemoteClient, RemoteWaitOutcome, RemoteWaitParams};
use std::fs::OpenOptions;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

const COALESCE_WINDOW: Duration = Duration::from_millis(15);
const ACTIVE_WINDOW_SECS: u64 = 86_400;

enum Transport {
    Local(Bus),
    Remote(RemoteClient),
}

impl Transport {
    fn open(cli_server: Option<&str>, cli_token: Option<&str>) -> Result<Self, String> {
        match config::resolve_endpoint(cli_server, cli_token)? {
            Some(endpoint) => Ok(Transport::Remote(RemoteClient::new(endpoint)?)),
            None => Ok(Transport::Local(Bus::open_default()?)),
        }
    }
}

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
    let cli_server = cli.server;
    let cli_token = cli.token;

    match cli.command {
        Command::Config(args) => cmd_config(args.action, cli_server, cli_token),
        Command::Serve(args) => {
            server::run_server(args.bind, args.data_dir, cli_token)?;
            Ok(ExitCode::from(0))
        }
        Command::Hook(args) => cmd_hook(args, cli_server.as_deref(), cli_token.as_deref()),
        Command::Register(args) => {
            let transport = Transport::open(cli_server.as_deref(), cli_token.as_deref())?;
            cmd_register(&transport, args)
        }
        Command::List(args) => {
            let transport = Transport::open(cli_server.as_deref(), cli_token.as_deref())?;
            cmd_list(&transport, args)
        }
        Command::Send(args) => {
            let transport = Transport::open(cli_server.as_deref(), cli_token.as_deref())?;
            cmd_send(&transport, args)
        }
        Command::Wait(args) => {
            let transport = Transport::open(cli_server.as_deref(), cli_token.as_deref())?;
            cmd_wait(&transport, args)
        }
        Command::Read(args) => {
            let transport = Transport::open(cli_server.as_deref(), cli_token.as_deref())?;
            cmd_read(&transport, args)
        }
        Command::Leave(args) => {
            let transport = Transport::open(cli_server.as_deref(), cli_token.as_deref())?;
            cmd_leave(&transport, args)
        }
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

fn cmd_config(
    action: ConfigCommand,
    cli_server: Option<String>,
    cli_token: Option<String>,
) -> Result<ExitCode, String> {
    match action {
        ConfigCommand::Set(args) => cmd_config_set(args, cli_server, cli_token),
        ConfigCommand::Show(args) => cmd_config_show(args, cli_server, cli_token),
        ConfigCommand::Clear(args) => cmd_config_clear(args),
    }
}

fn cmd_config_set(
    args: ConfigSetArgs,
    cli_server: Option<String>,
    cli_token: Option<String>,
) -> Result<ExitCode, String> {
    if cli_token.is_some() && args.clear_token {
        return Err("cannot specify both --token and --clear-token".to_string());
    }
    if cli_server.is_none() && cli_token.is_none() && !args.clear_token {
        return Err("specify at least one of --server, --token, or --clear-token".to_string());
    }

    let (_, mut cfg) = config::load_config()?;

    if let Some(raw_server) = cli_server {
        if raw_server.trim().eq_ignore_ascii_case("local") {
            return Err(
                "cannot save 'local' as server URL; run `agent-bus config clear` to revert to local mode"
                    .to_string(),
            );
        }
        cfg.server = Some(config::normalize_server_url(&raw_server)?);
    }

    if args.clear_token {
        cfg.token = None;
    } else if let Some(raw_token) = cli_token {
        let trimmed = raw_token.trim();
        if trimmed.is_empty() {
            return Err("token cannot be empty (use --clear-token to remove)".to_string());
        }
        cfg.token = Some(trimmed.to_string());
    }

    let path = config::save_config(&cfg)?;
    let token_set = cfg.token.is_some();

    if args.json {
        print_json(&ConfigSetOutput {
            server: cfg.server,
            token_set,
            config_path: path.display().to_string(),
        })?;
    } else {
        println!(
            "saved config at {} (server={}, token={})",
            path.display(),
            cfg.server.as_deref().unwrap_or("(none)"),
            if token_set { "set (masked)" } else { "not set" }
        );
    }
    Ok(ExitCode::from(0))
}

fn cmd_config_show(
    args: ConfigShowArgs,
    cli_server: Option<String>,
    cli_token: Option<String>,
) -> Result<ExitCode, String> {
    let config_path = config::resolve_config_path()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "(unset)".to_string());
    let endpoint = config::resolve_endpoint(cli_server.as_deref(), cli_token.as_deref())?;

    let (mode, server, token_set) = match endpoint {
        Some(ep) => ("remote", Some(ep.server), ep.token.is_some()),
        None => ("local", None, false),
    };

    if args.json {
        print_json(&ConfigShowOutput {
            mode,
            server,
            token_set,
            config_path,
        })?;
    } else {
        println!("mode: {mode}");
        println!("server: {}", server.as_deref().unwrap_or("(none)"));
        println!(
            "token: {}",
            if token_set { "set (masked)" } else { "not set" }
        );
        println!("config_path: {config_path}");
    }
    Ok(ExitCode::from(0))
}

fn cmd_config_clear(args: ConfigClearArgs) -> Result<ExitCode, String> {
    let (path, removed) = config::clear_config()?;
    if args.json {
        print_json(&ConfigClearOutput {
            removed,
            config_path: path.display().to_string(),
        })?;
    } else if removed {
        println!("cleared config {} (reverted to local mode)", path.display());
    } else {
        println!(
            "no config file at {} (already in local mode)",
            path.display()
        );
    }
    Ok(ExitCode::from(0))
}

fn cmd_register(transport: &Transport, args: RegisterArgs) -> Result<ExitCode, String> {
    validate_peer_name(&args.name)?;
    let detected = detect::detect_session();
    let kind = args.kind.or(detected.kind).unwrap_or(PeerKind::Other);
    let session_id = normalize_non_empty(args.session_id).or(detected.session_id);
    let title = normalize_non_empty(args.title).or(detected.title);
    let host = normalize_non_empty(args.host).or_else(detect::local_hostname);

    let out = match transport {
        Transport::Local(bus) => {
            let (record, latest_id) =
                bus.register_peer(&args.name, kind, args.cwd, host, session_id, title)?;
            RegisterOutput {
                name: record.name,
                kind: record.kind,
                title: record.title,
                host: record.host,
                cwd: record.cwd,
                session_id: record.session_id,
                cursor: record.cursor,
                latest_id,
                registered_at: record.registered_at,
                last_seen: record.last_seen,
            }
        }
        Transport::Remote(client) => {
            let cwd = Some(args.cwd.unwrap_or_else(default_cwd));
            client.register(&RegisterRequest {
                name: args.name,
                kind,
                cwd,
                host,
                session_id,
                title,
            })?
        }
    };

    if args.json {
        print_json(&out)?;
    } else {
        match &out.title {
            Some(t) => println!(
                "registered {} {:?} (kind={}, cursor={}, latest_id={})",
                out.name, t, out.kind, out.cursor, out.latest_id
            ),
            None => println!(
                "registered {} (kind={}, cursor={}, latest_id={})",
                out.name, out.kind, out.cursor, out.latest_id
            ),
        }
    }
    Ok(ExitCode::from(0))
}

fn cmd_list(transport: &Transport, args: ListArgs) -> Result<ExitCode, String> {
    let entries = match transport {
        Transport::Local(bus) => {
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
                    host: peer.host,
                    status: status.to_string(),
                    wait_pid,
                    cwd: peer.cwd,
                    session_id: peer.session_id,
                    cursor: peer.cursor,
                    unread,
                    last_seen: peer.last_seen,
                });
            }
            entries
        }
        Transport::Remote(client) => client.list(args.all)?.peers,
    };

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
            let host_col = match &p.host {
                Some(h) => format!("\thost={h}"),
                None => String::new(),
            };
            println!(
                "{}\t{}\t{}{}{}\tunread={}\tcursor={}\tlast_seen={}{}\tcwd={}",
                p.name,
                p.status,
                p.kind,
                pid_info,
                title_col,
                p.unread,
                p.cursor,
                p.last_seen,
                host_col,
                p.cwd
            );
        }
    }
    Ok(ExitCode::from(0))
}

fn cmd_send(transport: &Transport, args: SendArgs) -> Result<ExitCode, String> {
    validate_peer_name(&args.to)?;
    validate_peer_name(&args.from)?;
    let body = resolve_send_body(&args)?;

    let out = match transport {
        Transport::Local(bus) => {
            let (msg, recipient_listening) =
                bus.send_message(&args.from, &args.to, body, args.reply_to)?;
            SendOutput {
                id: msg.id,
                from: msg.from,
                to: msg.to,
                body: msg.body,
                reply_to: msg.reply_to,
                ts: msg.ts,
                recipient_listening,
            }
        }
        Transport::Remote(client) => client.send(&SendRequest {
            from: args.from,
            to: args.to,
            body,
            reply_to: args.reply_to,
        })?,
    };

    if args.json {
        print_json(&out)?;
    } else {
        let status = if out.recipient_listening {
            "listening"
        } else {
            "idle"
        };
        println!("sent #{} to {} (recipient: {})", out.id, out.to, status);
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

fn cmd_wait(transport: &Transport, args: WaitArgs) -> Result<ExitCode, String> {
    validate_peer_name(&args.name)?;
    let timeout = parse_duration(&args.timeout)?;

    match transport {
        Transport::Local(bus) => cmd_wait_local(bus, args, timeout),
        Transport::Remote(client) => cmd_wait_remote(client, args, timeout),
    }
}

fn cmd_wait_remote(
    client: &RemoteClient,
    args: WaitArgs,
    timeout: Duration,
) -> Result<ExitCode, String> {
    let detected = detect::detect_session();
    let kind = args.kind.or(detected.kind);
    let title = normalize_non_empty(args.title).or(detected.title);
    let host = normalize_non_empty(args.host).or_else(detect::local_hostname);

    let outcome = client.wait(RemoteWaitParams {
        name: args.name.clone(),
        since: args.since,
        timeout,
        kind,
        title,
        host,
        cwd: Some(default_cwd()),
        session_id: detected.session_id,
    })?;

    match outcome {
        RemoteWaitOutcome::Messages(resp) => {
            if args.json {
                print_json(&MessagesOutput {
                    peer: resp.peer,
                    cursor: resp.cursor,
                    messages: resp.messages,
                })?;
            } else {
                print_messages_human(&resp.messages, resp.cursor);
            }
            Ok(ExitCode::from(0))
        }
        RemoteWaitOutcome::TimedOut { cursor } => {
            if args.json {
                print_json(&WaitTimeoutOutput {
                    peer: args.name,
                    cursor,
                    messages: Vec::new(),
                    timed_out: true,
                })?;
            } else {
                eprintln!(
                    "timed out waiting for messages for {} (cursor: {})",
                    args.name, cursor
                );
            }
            Ok(ExitCode::from(4))
        }
        RemoteWaitOutcome::Interrupted => {
            eprintln!("interrupted while waiting for {}", args.name);
            Ok(ExitCode::from(1))
        }
    }
}

fn cmd_wait_local(bus: &Bus, args: WaitArgs, timeout: Duration) -> Result<ExitCode, String> {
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
    let host = normalize_non_empty(args.host).or_else(detect::local_hostname);
    let peer = bus.enter_wait(
        &args.name,
        kind,
        None,
        host,
        detected.session_id,
        title,
        Some(my_pid),
    )?;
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
                let coalesce_until = (Instant::now() + COALESCE_WINDOW).min(deadline);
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

fn cmd_read(transport: &Transport, args: ReadArgs) -> Result<ExitCode, String> {
    validate_peer_name(&args.name)?;
    let out = match transport {
        Transport::Local(bus) => {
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

            MessagesOutput {
                peer: args.name,
                cursor: reported_cursor,
                messages,
            }
        }
        Transport::Remote(client) => client.read(&args.name, args.since, args.limit, args.peek)?,
    };

    if args.json {
        print_json(&out)?;
    } else {
        print_messages_human(&out.messages, out.cursor);
    }
    Ok(ExitCode::from(0))
}

fn cmd_leave(transport: &Transport, args: LeaveArgs) -> Result<ExitCode, String> {
    validate_peer_name(&args.name)?;
    let out = match transport {
        Transport::Local(bus) => {
            let (removed, purged) = bus.leave_peer(&args.name, args.purge)?;
            LeaveOutput {
                name: args.name,
                removed,
                purged,
            }
        }
        Transport::Remote(client) => client.leave(&args.name, args.purge)?,
    };

    if args.json {
        print_json(&out)?;
    } else {
        println!(
            "left {} (removed={}, purged={})",
            out.name, out.removed, out.purged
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

fn cmd_hook(
    args: HookArgs,
    cli_server: Option<&str>,
    cli_token: Option<&str>,
) -> Result<ExitCode, String> {
    match args.action {
        HookCommand::SessionStart(args) => cmd_hook_session_start(args, cli_server, cli_token),
        HookCommand::SessionEnd(h) => cmd_hook_session_end(h.harness, cli_server, cli_token),
    }
}

fn find_existing_peer_for_session(
    transport: &Transport,
    session_id: &str,
    kind: PeerKind,
    host: Option<&str>,
) -> Result<Option<String>, String> {
    let mut best: Option<(bool, bool, bool, u64, std::cmp::Reverse<String>)> = None;

    let mut consider = |name: String,
                        peer_kind: PeerKind,
                        peer_host: Option<&str>,
                        listening: bool,
                        cursor: u64| {
        let candidate = (
            listening,
            peer_kind == kind,
            host.is_some() && peer_host == host,
            cursor,
            std::cmp::Reverse(name),
        );
        if best.as_ref().is_none_or(|current| candidate > *current) {
            best = Some(candidate);
        }
    };

    match transport {
        Transport::Local(bus) => {
            for peer in bus.list_peers()? {
                if peer.session_id.as_deref() == Some(session_id) {
                    let listening = peer_status(&peer).0 == "listening";
                    consider(
                        peer.name,
                        peer.kind,
                        peer.host.as_deref(),
                        listening,
                        peer.cursor,
                    );
                }
            }
        }
        Transport::Remote(client) => {
            for peer in client.list(true)?.peers {
                if peer.session_id.as_deref() == Some(session_id) {
                    let listening = peer.status == "listening";
                    consider(
                        peer.name,
                        peer.kind,
                        peer.host.as_deref(),
                        listening,
                        peer.cursor,
                    );
                }
            }
        }
    }

    Ok(best.map(|(_, _, _, _, std::cmp::Reverse(name))| name))
}

fn write_claude_env_peer(env_file: &str, peer_name: &str) {
    let dest = std::path::Path::new(env_file);
    let target_line = format!("export AGENT_BUS_PEER='{peer_name}'");
    let existing_bytes = std::fs::read(dest).ok();

    let mut clean_lines: Vec<String> = Vec::new();
    if let Some(ref raw) = existing_bytes {
        let stripped: Vec<u8> = raw.iter().copied().filter(|&b| b != 0).collect();
        let text = String::from_utf8_lossy(&stripped);
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("export AGENT_BUS_PEER=") {
                continue;
            }
            clean_lines.push(line.to_string());
        }
    }
    clean_lines.push(target_line);

    let mut desired = clean_lines.join("\n");
    desired.push('\n');

    if existing_bytes.as_deref() == Some(desired.as_bytes()) {
        return;
    }

    let Some(parent) = dest.parent() else {
        return;
    };
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = parent.join(format!(".agent-bus-env-{pid}-{nanos:x}.tmp"));

    let existing_perms = std::fs::metadata(dest).ok().map(|m| m.permissions());
    let write_ok = (|| -> io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(desired.as_bytes())?;
        file.sync_all()?;
        drop(file);
        if let Some(perms) = existing_perms {
            let _ = std::fs::set_permissions(&tmp_path, perms);
        }
        std::fs::rename(&tmp_path, dest)?;
        Ok(())
    })();

    if write_ok.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
}

fn cmd_hook_session_start(
    args: HookSessionStartArgs,
    cli_server: Option<&str>,
    cli_token: Option<&str>,
) -> Result<ExitCode, String> {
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
    let host = detect::local_hostname();

    let transport = Transport::open(cli_server, cli_token)?;
    let existing_peer = if let Some(ref sid) = session_id {
        find_existing_peer_for_session(&transport, sid, kind, host.as_deref())?
    } else {
        None
    };

    if args.only_if_unregistered && existing_peer.is_some() {
        return Ok(emit_hook_noop(harness));
    }

    let peer_name = existing_peer
        .unwrap_or_else(|| detect::derive_peer_name(kind, &cwd, session_id.as_deref()));
    let cursor = match &transport {
        Transport::Local(bus) => {
            let (record, _latest_id) =
                bus.register_peer(&peer_name, kind, Some(cwd), host, session_id, title)?;
            record.cursor
        }
        Transport::Remote(client) => {
            let out = client.register(&RegisterRequest {
                name: peer_name.clone(),
                kind,
                cwd: Some(cwd),
                host,
                session_id,
                title,
            })?;
            out.cursor
        }
    };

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
            if let Some(env_file) = non_empty_env("CLAUDE_ENV_FILE") {
                write_claude_env_peer(&env_file, &peer_name);
            }
            println!(
                "Registered on agent-bus as {peer_name} (cursor {cursor}). On your first turn, arm `agent-bus wait {peer_name} --since {cursor} --timeout 12h --json` in the background (Bash with run_in_background: true) in parallel with your first action, and re-arm after replies. Use the agent-bus skill for messaging."
            );
        }
    }

    Ok(ExitCode::from(0))
}

fn cmd_hook_session_end(
    harness: HookHarness,
    cli_server: Option<&str>,
    cli_token: Option<&str>,
) -> Result<ExitCode, String> {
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

    let transport = Transport::open(cli_server, cli_token)?;
    let mut removed_any = false;
    match &transport {
        Transport::Local(bus) => {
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
        }
        Transport::Remote(client) => {
            if let Some(ref sid) = session_id {
                for peer in client.list(true)?.peers {
                    if peer.session_id.as_deref() == Some(sid.as_str()) {
                        let _ = client.leave(&peer.name, false);
                        removed_any = true;
                    }
                }
            }
            if !removed_any {
                let fallback_name = detect::derive_peer_name(kind, &cwd, session_id.as_deref());
                let _ = client.leave(&fallback_name, false);
            }
        }
    }

    Ok(emit_hook_noop(harness))
}
