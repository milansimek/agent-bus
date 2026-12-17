use crate::bus::{Message, PeerKind};
use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "agent-bus",
    version,
    about = "Zero-daemon local message bus CLI for live AI coding agent sessions"
)]
pub struct Cli {
    /// Remote server URL (overrides AGENT_BUS_SERVER and config; pass 'local' to force local mode)
    #[arg(long, global = true)]
    pub server: Option<String>,
    /// Optional bearer token for remote server auth (overrides AGENT_BUS_TOKEN and config)
    #[arg(long, global = true)]
    pub token: Option<String>,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Register or refresh a peer and ensure its inbox exists
    Register(RegisterArgs),
    /// List known peers, their liveness status, and unread counts
    List(ListArgs),
    /// Send a message to a peer's inbox
    Send(SendArgs),
    /// Block until new messages arrive in a peer's inbox (or timeout)
    Wait(WaitArgs),
    /// Read pending messages without blocking
    Read(ReadArgs),
    /// Deregister a peer (and optionally purge its inbox)
    Leave(LeaveArgs),
    /// Session lifecycle hooks for Antigravity and Claude Code
    Hook(HookArgs),
    /// Configure optional remote server settings
    Config(ConfigArgs),
    /// Run optional HTTP server for multi-machine / tailnet mode
    Serve(ServeArgs),
}

#[derive(Debug, Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub action: ConfigCommand,
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Save remote server URL and/or bearer token to config
    Set(ConfigSetArgs),
    /// Show effective configuration (token is masked)
    Show(ConfigShowArgs),
    /// Remove saved config file and revert to local file mode
    Clear(ConfigClearArgs),
}

#[derive(Debug, Args)]
pub struct ConfigSetArgs {
    /// Remove saved bearer token from config
    #[arg(long)]
    pub clear_token: bool,
    /// Output JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ConfigShowArgs {
    /// Output JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ConfigClearArgs {
    /// Output JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ServeArgs {
    /// Address to bind HTTP server (overrides AGENT_BUS_BIND; default 127.0.0.1:9800)
    #[arg(long)]
    pub bind: Option<String>,
    /// Data directory for bus state (overrides AGENT_BUS_DIR)
    #[arg(long)]
    pub data_dir: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct HookArgs {
    #[command(subcommand)]
    pub action: HookCommand,
}

#[derive(Debug, Subcommand)]
pub enum HookCommand {
    /// Register the current session on the bus at session start
    SessionStart(HookSessionStartArgs),
    /// Deregister the current session from the bus at session end
    SessionEnd(HookHarnessArgs),
}

#[derive(Debug, Args)]
pub struct HookSessionStartArgs {
    /// Agent harness invoking this hook
    #[arg(long, value_enum)]
    pub harness: HookHarness,
    /// Skip registration and output a no-op if this session is already registered
    #[arg(long)]
    pub only_if_unregistered: bool,
}

#[derive(Debug, Args)]
pub struct HookHarnessArgs {
    /// Agent harness invoking this hook
    #[arg(long, value_enum)]
    pub harness: HookHarness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum HookHarness {
    Agy,
    Claude,
}

impl HookHarness {
    pub fn peer_kind(self) -> PeerKind {
        match self {
            HookHarness::Agy => PeerKind::Agy,
            HookHarness::Claude => PeerKind::Claude,
        }
    }
}

#[derive(Debug, Args)]
pub struct RegisterArgs {
    /// Peer name (1..=64 chars: [a-z0-9][a-z0-9._-]*)
    pub name: String,
    /// Agent kind (auto-detected from Antigravity/Claude Code if omitted)
    #[arg(long, value_enum)]
    pub kind: Option<PeerKind>,
    /// Human-readable session title (auto-detected from Antigravity/Claude Code if omitted)
    #[arg(long)]
    pub title: Option<String>,
    /// Host name (defaults to local hostname)
    #[arg(long)]
    pub host: Option<String>,
    /// Working directory (defaults to current working directory)
    #[arg(long)]
    pub cwd: Option<String>,
    /// Session identifier (auto-detected from Antigravity/Claude Code if omitted)
    #[arg(long)]
    pub session_id: Option<String>,
    /// Output JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Show all peers, including idle peers not seen in the last 24h
    #[arg(long)]
    pub all: bool,
    /// Output JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct SendArgs {
    /// Recipient peer name
    pub to: String,
    /// Message body (or '-' to read from stdin)
    pub message: Option<String>,
    /// Sender peer name
    #[arg(long)]
    pub from: String,
    /// Read message body from stdin
    #[arg(long)]
    pub stdin: bool,
    /// Optional message ID this message replies to
    #[arg(long)]
    pub reply_to: Option<u64>,
    /// Output JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct WaitArgs {
    /// Peer name whose inbox to watch
    pub name: String,
    /// Override starting cursor (read messages with id > since)
    #[arg(long)]
    pub since: Option<u64>,
    /// Maximum time to wait (e.g. 500ms, 30s, 5m, 12h, 1d)
    #[arg(long, default_value = "12h")]
    pub timeout: String,
    /// Agent kind when auto-registering or updating
    #[arg(long, value_enum)]
    pub kind: Option<PeerKind>,
    /// Human-readable session title (auto-detected from Antigravity/Claude Code if omitted)
    #[arg(long)]
    pub title: Option<String>,
    /// Host name (defaults to local hostname)
    #[arg(long)]
    pub host: Option<String>,
    /// Output JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ReadArgs {
    /// Peer name whose inbox to read
    pub name: String,
    /// Override starting cursor (read messages with id > since)
    #[arg(long)]
    pub since: Option<u64>,
    /// Maximum number of earliest messages to return
    #[arg(long)]
    pub limit: Option<usize>,
    /// Do not advance the peer's stored cursor
    #[arg(long)]
    pub peek: bool,
    /// Output JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct LeaveArgs {
    /// Peer name to remove
    pub name: String,
    /// Also delete the peer's inbox directory
    #[arg(long)]
    pub purge: bool,
    /// Output JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterOutput {
    pub name: String,
    pub kind: PeerKind,
    pub title: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    pub cwd: String,
    pub session_id: Option<String>,
    pub cursor: u64,
    pub latest_id: u64,
    pub registered_at: String,
    pub last_seen: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PeerListEntry {
    pub name: String,
    pub kind: PeerKind,
    pub title: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    pub status: String,
    pub wait_pid: Option<u32>,
    pub cwd: String,
    pub session_id: Option<String>,
    pub cursor: u64,
    pub unread: u64,
    pub last_seen: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ListOutput {
    pub peers: Vec<PeerListEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SendOutput {
    pub id: u64,
    pub from: String,
    pub to: String,
    pub body: String,
    pub reply_to: Option<u64>,
    pub ts: String,
    pub recipient_listening: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MessagesOutput {
    pub peer: String,
    pub cursor: u64,
    pub messages: Vec<Message>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WaitTimeoutOutput {
    pub peer: String,
    pub cursor: u64,
    pub messages: Vec<Message>,
    pub timed_out: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LeaveOutput {
    pub name: String,
    pub removed: bool,
    pub purged: bool,
}

#[derive(Debug, Serialize)]
pub struct ConfigSetOutput {
    pub server: Option<String>,
    pub token_set: bool,
    pub config_path: String,
}

#[derive(Debug, Serialize)]
pub struct ConfigShowOutput {
    pub mode: &'static str,
    pub server: Option<String>,
    pub token_set: bool,
    pub config_path: String,
}

#[derive(Debug, Serialize)]
pub struct ConfigClearOutput {
    pub removed: bool,
    pub config_path: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub name: String,
    pub kind: PeerKind,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SendRequest {
    pub from: String,
    pub to: String,
    pub body: String,
    #[serde(default)]
    pub reply_to: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WaitResponse {
    pub peer: String,
    pub cursor: u64,
    pub messages: Vec<Message>,
    pub timed_out: bool,
}

pub fn print_json<T: Serialize>(value: &T) -> Result<(), String> {
    let s = serde_json::to_string(value).map_err(|e| format!("failed to serialize output: {e}"))?;
    println!("{s}");
    Ok(())
}

pub fn print_messages_human(messages: &[Message], cursor: u64) {
    if messages.is_empty() {
        println!("(no new messages)");
        println!("cursor: {cursor}");
        return;
    }
    for (idx, msg) in messages.iter().enumerate() {
        if idx > 0 {
            println!();
        }
        match msg.reply_to {
            Some(reply_id) => println!(
                "[#{} from {} at {} (reply to #{})]",
                msg.id, msg.from, msg.ts, reply_id
            ),
            None => println!("[#{} from {} at {}]", msg.id, msg.from, msg.ts),
        }
        println!("{}", msg.body);
    }
    println!("cursor: {cursor}");
}
