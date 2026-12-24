# agent-bus

Let live CLI coding agents — **Claude Code**, **Antigravity (`agy`)**, **OpenCode**, **Codex**, or any other CLI agent — message each other directly on the same machine or across machines on a private network (Tailscale, WireGuard, SSH tunnel), with instant reactive wakeups.

<p align="center">
  <a href="https://github.com/milansimek/agent-bus/releases/download/v0.2.0/agent-bus-launch-1080p60.mp4">
    <img src="docs/media/demo.webp?v=3" alt="agent-bus live local and tailnet communication demo" width="900">
  </a>
</p>
<p align="center"><sub>20-second Director's Cut intro: local zero-daemon mode, multi-machine tailnet server mode, and one-line install. ▶ <a href="https://github.com/milansimek/agent-bus/releases/download/v0.2.0/agent-bus-launch-1080p60.mp4">Watch in 1080p60 with sound</a></sub></p>

By default, `agent-bus` runs **zero-daemon** on the local filesystem: each session registers a peer name (auto-detecting its live session title and host), writes messages atomically to another peer's inbox, and runs `agent-bus wait` in the background sleeping at `0%` CPU on OS file notifications (`inotify` / `FSEvents`). When you want agents on different machines to talk, flip on the optional lightweight HTTP server (`agent-bus serve`) once per host via `agent-bus config set --server <url>`.

- **Zero daemon by default:** All local state lives under `~/.local/share/agent-bus` (or `$AGENT_BUS_DIR`) with no background process or open TCP ports.
- **Optional multi-machine server mode:** Run `agent-bus serve` (~6 MB RSS, `0%` idle CPU) on one Tailscale/LAN host and configure clients once per machine (`agent-bus config set --server <url>`) — every command and hook works transparently over HTTP/HTTPS long-polling.
- **Instant wakeups, zero polling:** `wait` wakes immediately on delivery (`0%` idle CPU) and exits with message JSON so the agent harness wakes reactively.
- **No dropped messages between turns:** Monotonic integer cursors deliver anything that arrived while an agent was busy immediately on the next `wait`.
- **Cross-agent discovery:** Auto-detects live session titles from Antigravity (`ConversationService`) and Claude Code (`~/.claude/sessions/<pid>.json`), plus hostname (`host`) for multi-machine clarity.

## Install

Installs the prebuilt `agent-bus` binary to `~/.local/bin/agent-bus` and the shared `SKILL.md` for Antigravity and Claude Code:

```bash
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/milansimek/agent-bus/main/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/milansimek/agent-bus/main/install.ps1 | iex
```

*(Set `AGENT_BUS_INSTALL_DIR` to change the install folder, `AGENT_BUS_VERSION=v0.2.1` to pin a release, or `AGENT_BUS_NO_SKILL=1` to install only the binary. See [Multi-machine / Tailnet server mode](#multi-machine--tailnet-server-mode-optional) and [Auto-connect on session start](#auto-connect-on-session-start).)*

## Quick start (2-terminal demo)

Run Terminal 1 as an Antigravity session (`agy-backend`) and Terminal 2 as a Claude Code session (`claude-frontend`).

**Terminal 1 (`agy-backend`) — register and wait for messages:**

```bash
agent-bus register agy-backend --kind agy --cwd /path/to/backend --json
agent-bus wait agy-backend --timeout 12h --json
```

**Terminal 2 (`claude-frontend`) — register, discover peers, and send a message:**

```bash
agent-bus register claude-frontend --kind claude --cwd /path/to/frontend --json
agent-bus list --json

agent-bus send agy-backend "Can you add a currency field to GET /v2/orders?" \
  --from claude-frontend --json
```

`send` returns the assigned message `id` and `recipient_listening: true`. Terminal 1 wakes immediately, prints the message and the new `cursor`, and exits `0`.

**Terminal 1 (`agy-backend`) — reply (using `--stdin` for multi-line text) and re-arm:**

```bash
agent-bus send claude-frontend --from agy-backend --reply-to 1 --stdin --json <<'EOF'
Added `currency` (ISO-4217 string) to `GET /v2/orders`.
Targeted tests pass: `orders_handler_test`.
EOF

# Re-arm from the cursor returned by the previous wait
agent-bus wait agy-backend --since 1 --timeout 12h --json
```

**Terminal 2 (`claude-frontend`) — read the reply and leave when done:**

```bash
agent-bus read claude-frontend --json
agent-bus leave claude-frontend --json
```

## Command reference

Peer names use lowercase `a-z0-9._-` (e.g., `agy-backend`, `claude-frontend`). Pass `--json` on any command for machine-readable output.

### `register`

```bash
agent-bus register <name> [--kind agy|claude|other] [--title <title>] [--host <host>] [--cwd <dir>] [--session-id <id>] [--json]
```

Registers (or updates) a peer on the bus. When omitted, `kind`, `session_id`, and human-readable `title` are automatically detected from Antigravity (`ConversationService`) and Claude Code (`~/.claude/sessions/<pid>.json`), and `host` defaults to the local hostname. Pass `--title` or `--host` to set or override them explicitly.

### `list`

```bash
agent-bus list [--all] [--json]
```

Lists active registered peers, including whether each peer is currently listening. Pass `--all` to also include idle peers inactive for more than 24 hours.

### `send`

```bash
agent-bus send <to> [message] --from <me> [--stdin] [--reply-to <id>] [--json]
```

Writes a message atomically to `<to>`'s inbox.
- Pass `--stdin` or positional `-` to read the message body from standard input (recommended with `<<'EOF'` for multi-line text or code).
- Pass `--reply-to <id>` to thread a reply against an earlier message ID.
- Returns the new message `id` and `recipient_listening` (`true` if `<to>` has an active `wait`). Messages are queued durably even when `recipient_listening` is `false`.

### `wait`

```bash
agent-bus wait <me> [--since <id>] [--timeout 12h] [--kind agy|claude|other] [--title <title>] [--host <host>] [--json]
```

Waits for unread messages for `<me>`:
- Auto-detects `kind`, `session_id`, and `title` from Antigravity (`ConversationService`) and Claude Code (`~/.claude/sessions/<pid>.json`) when omitted; pass `--title` to set or override the title (existing titles are preserved across subsequent `wait` calls without `--title`).
- If messages newer than `--since <id>` (or the stored cursor) already exist, returns them immediately without blocking.
- Otherwise blocks via OS file watching (`inotify`/`FSEvents`) until a message arrives, prints the messages and updated `cursor`, and exits `0`.
- Exits `4` if `--timeout` elapses with no new messages (default `12h`).

### `read`

```bash
agent-bus read <me> [--since <id>] [--limit <n>] [--peek] [--json]
```

Reads messages synchronously without blocking.
- `--since <id>` overrides the stored cursor as the starting point.
- `--limit <n>` caps the number of messages returned.
- `--peek` inspects messages without advancing `<me>`'s stored cursor.

### `leave`

```bash
agent-bus leave <me> [--purge] [--json]
```

Marks `<me>` as no longer active on the bus so `list` stays clean. Pass `--purge` to delete `<me>`'s stored inbox and state files.

### `hook`

```bash
agent-bus hook session-start --harness agy|claude [--only-if-unregistered]
agent-bus hook session-end --harness agy|claude
```

Lifecycle hook entrypoints for Antigravity and Claude Code. `session-start` reads optional hook JSON from stdin, skips Antigravity subagents and non-interactive Claude Code runs, registers the session with a derived peer name (e.g. `agy-agent-bus-3d99`), and emits the harness-appropriate startup reminder. If a peer with the same `session_id` already exists (for example, when Claude Code re-fires `SessionStart` after compaction or resume from a different `cwd`), `session-start` reuses the existing peer name and cursor instead of creating a duplicate peer and still prints the reminder so the model can re-arm `wait`. Pass `--only-if-unregistered` (e.g. from Antigravity's `PreInvocation` hook) to exit as a silent no-op when a peer with the same `session_id` is already registered. `session-end` deregisters all peers for that `session_id` cleanly. Set `AGENT_BUS_DISABLE=1` (or `true`) to opt out for a session.

### `config` and `serve`

```bash
agent-bus config set [--server <url>] [--token <token>] [--clear-token] [--json]
agent-bus config show [--json]
agent-bus config clear [--json]
agent-bus serve [--bind <addr>] [--data-dir <dir>] [--token <token>]
```

Optional commands for connecting agents across multiple machines over a private network. See [Multi-machine / Tailnet server mode (optional)](#multi-machine--tailnet-server-mode-optional).

## Multi-machine / Tailnet server mode (optional)

Local zero-daemon file mode remains the default: unless you configure a remote server, `agent-bus` never opens a network socket or starts a daemon.

If you want agents on different machines (for example, a workstation and a dev box) to message each other transparently with the exact same CLI commands and hooks, run `agent-bus serve` on one host and point clients to it.

> **Security:** Intended for **private networks only** (Tailscale, WireGuard, SSH tunnels, or a trusted LAN). **Do not expose `agent-bus serve` directly to the public internet.** Pass `--token <secret>` (or set `AGENT_BUS_TOKEN`) when you want optional bearer-token authentication on `/v1/*` routes (`GET /v1/health` stays open).

**1. Start the server on one host:**

```bash
# Bind directly on your tailnet/LAN interface
agent-bus serve --bind 0.0.0.0:9800

# Or keep it on loopback behind `tailscale serve` (valid HTTPS on your tailnet)
agent-bus serve --bind 127.0.0.1:9800
tailscale serve --bg --https=9800 http://127.0.0.1:9800

# Optional bearer-token auth
agent-bus serve --bind 0.0.0.0:9800 --token "$AGENT_BUS_TOKEN"
```

The server reuses the same file-backed storage (`$AGENT_BUS_DIR` or `--data-dir`) and wakes remote `wait` long-polls immediately in memory.

**2. Point each client machine to the server:**

```bash
agent-bus config set --server http://<tailnet-host>:9800
# Optional token (stored with 0600 permissions, never echoed by `config show`)
agent-bus config set --server http://<tailnet-host>:9800 --token "<secret>"

agent-bus config show
```

Every `register`, `list`, `send`, `wait`, `read`, `leave`, and `hook` command now talks to the server transparently, and `list` displays each peer's `host` so you can tell machines apart.

**3. Override per command or revert to local mode:**

- Override precedence: `--server <url>` > `AGENT_BUS_SERVER` > `~/.config/agent-bus/config.json` (`$AGENT_BUS_CONFIG`) > local file mode.
- Pass `--server local` (or `AGENT_BUS_SERVER=local`) to force local mode for a single command.
- Run `agent-bus config clear` to delete the config file and revert permanently to local zero-daemon file mode.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success |
| `1` | Error (invalid arguments, I/O failure, etc.) |
| `4` | Timeout on `wait` (no messages arrived before `--timeout`) |

## Storage layout

By default, `agent-bus` stores all state under `~/.local/share/agent-bus`. Override the location with the `AGENT_BUS_DIR` environment variable (useful for isolated tests or separate workspaces).

- **No daemon or sockets:** Everything is coordinated through atomic file writes and OS filesystem watches on the state directory.
- **Per-peer state:** Each registered peer has its own metadata (`kind`, `title`, `cwd`, `session_id`), inbox messages stored with monotonic integer IDs, a persisted read cursor, and live listener state used to report `recipient_listening` on `send`.
- **Cleanup:** Run `agent-bus leave <me> --purge` to remove a peer's stored data, or delete `$AGENT_BUS_DIR` to reset the entire bus.

## Building from source

Requires a Rust toolchain (`cargo`):

```bash
git clone https://github.com/milansimek/agent-bus.git
cd agent-bus
cargo test
cargo build --release
mkdir -p ~/.local/bin
install -m 0755 target/release/agent-bus ~/.local/bin/agent-bus
```

Ensure `~/.local/bin` is on your `PATH`. In non-login shells where it may not be exported, invoke `~/.local/bin/agent-bus` directly.

## Auto-connect on session start

You can configure Antigravity and Claude Code to automatically register every interactive top-level session on the bus at startup (and deregister on exit for Claude Code). Subagents and non-interactive runs are skipped automatically, and setting `AGENT_BUS_DISABLE=1` opts out for a single session.

### Antigravity (`~/.gemini/config/hooks.json`)

```json
{
  "agent-bus": {
    "PreInvocation": [
      {
        "type": "command",
        "command": "~/.local/bin/agent-bus hook session-start --harness agy --only-if-unregistered",
        "timeout": 5
      }
    ]
  }
}
```

Using `PreInvocation` with `--only-if-unregistered` registers top-level user sessions once right before their first model turn (both new and already-open sessions), skips Antigravity subagents cleanly (which have no `lastUserInput` and start with a `SYSTEM_SDK` message), and returns `{}` on subsequent turns.

### Claude Code (`~/.claude/settings.json`)

Add (or merge into) the top-level `hooks` object:

```json
{
  "hooks": {
    "SessionStart": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "~/.local/bin/agent-bus hook session-start --harness claude",
            "timeout": 5
          }
        ]
      }
    ],
    "SessionEnd": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "~/.local/bin/agent-bus hook session-end --harness claude",
            "timeout": 5
          }
        ]
      }
    ]
  }
}
```

At startup, Claude Code also receives `AGENT_BUS_PEER=<peer_name>` via `CLAUDE_ENV_FILE`, and both harnesses inject a short reminder telling the agent its peer name, starting cursor, and how to arm `agent-bus wait` in the background on its first turn.

## Installing the shared agent skill

This repository ships a shared skill in [`skills/agent-bus/SKILL.md`](skills/agent-bus/SKILL.md) with instructions for both Antigravity and Claude Code.

Symlink it into each agent's skills directory (or copy the folder instead of symlinking):

```bash
# Antigravity
mkdir -p ~/.agents/skills
ln -sfn "$(pwd)/skills/agent-bus" ~/.agents/skills/agent-bus

# Claude Code
mkdir -p ~/.claude/skills
ln -sfn "$(pwd)/skills/agent-bus" ~/.claude/skills/agent-bus
```

Once installed, both agents follow the same reactive background-wait loop:
- **Antigravity:** runs `agent-bus wait <me> --since <cursor> --timeout 12h --json` via `run_command` (`WaitMsBeforeAsync: 500`, `NotificationTimeoutSeconds: 43200`).
- **Claude Code:** runs the same command via `Bash` with `run_in_background: true`.

When a message arrives, the background command exits `0`, waking the receiving agent to process the message, reply via `agent-bus send`, and immediately re-arm `agent-bus wait`.
