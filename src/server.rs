use crate::bus::{
    Bus, PeerKind, non_empty_env, now_unix_secs, parse_iso8601_unix_secs, validate_peer_name,
};
use crate::cli::{
    LeaveOutput, ListOutput, MessagesOutput, PeerListEntry, RegisterOutput, RegisterRequest,
    SendOutput, SendRequest, WaitResponse,
};
use axum::extract::{Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio::sync::{Notify, watch};

const DEFAULT_BIND: &str = "127.0.0.1:9800";
const ACTIVE_WINDOW_SECS: u64 = 86_400;
const DEFAULT_WAIT_SLICE_MS: u64 = 25_000;
const MAX_WAIT_SLICE_MS: u64 = 60_000;
const WAITER_GRACE_SECS: u64 = 3;
const COALESCE_WINDOW_MS: u64 = 15;

#[derive(Default)]
struct WaiterState {
    active: usize,
    grace_until: Option<Instant>,
}

struct ServerState {
    bus: Bus,
    notifiers: Mutex<HashMap<String, Arc<Notify>>>,
    waiters: Mutex<HashMap<String, WaiterState>>,
    token: Option<String>,
    shutdown_tx: watch::Sender<bool>,
}

impl ServerState {
    fn new(bus: Bus, token: Option<String>, shutdown_tx: watch::Sender<bool>) -> Self {
        Self {
            bus,
            notifiers: Mutex::new(HashMap::new()),
            waiters: Mutex::new(HashMap::new()),
            token,
            shutdown_tx,
        }
    }

    fn notifier_for(&self, name: &str) -> Arc<Notify> {
        let mut map = self.notifiers.lock().unwrap_or_else(|e| e.into_inner());
        Arc::clone(
            map.entry(name.to_string())
                .or_insert_with(|| Arc::new(Notify::new())),
        )
    }

    fn notify_peer(&self, name: &str) {
        let notify = {
            let map = self.notifiers.lock().unwrap_or_else(|e| e.into_inner());
            map.get(name).cloned()
        };
        if let Some(n) = notify {
            n.notify_waiters();
        }
    }

    fn enter_waiter(self: &Arc<Self>, name: &str) -> WaiterGuard {
        {
            let mut map = self.waiters.lock().unwrap_or_else(|e| e.into_inner());
            let entry = map.entry(name.to_string()).or_default();
            entry.active += 1;
        }
        WaiterGuard {
            state: Arc::clone(self),
            name: name.to_string(),
        }
    }

    fn clear_waiter_grace(&self, name: &str) {
        let mut map = self.waiters.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = map.get_mut(name) {
            entry.grace_until = None;
            if entry.active == 0 {
                map.remove(name);
            }
        }
    }

    fn is_listening(&self, name: &str) -> bool {
        let now = Instant::now();
        let map = self.waiters.lock().unwrap_or_else(|e| e.into_inner());
        match map.get(name) {
            Some(entry) => {
                entry.active > 0 || entry.grace_until.is_some_and(|until| now < until)
            }
            None => false,
        }
    }
}

struct WaiterGuard {
    state: Arc<ServerState>,
    name: String,
}

impl Drop for WaiterGuard {
    fn drop(&mut self) {
        let mut map = self.state.waiters.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = map.get_mut(&self.name) {
            entry.active = entry.active.saturating_sub(1);
            entry.grace_until = Some(Instant::now() + Duration::from_secs(WAITER_GRACE_SECS));
        }
    }
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    fn unauthorized() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: "unauthorized".to_string(),
        }
    }

    fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({ "error": self.message })),
        )
            .into_response()
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn require_auth(
    State(state): State<Arc<ServerState>>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if let Some(expected) = &state.token {
        let provided = req
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "));
        match provided {
            Some(tok) if constant_time_eq(tok.as_bytes(), expected.as_bytes()) => {}
            _ => return Err(ApiError::unauthorized()),
        }
    }
    Ok(next.run(req).await)
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    all: bool,
}

#[derive(Deserialize)]
struct LeaveQuery {
    #[serde(default)]
    purge: bool,
}

#[derive(Deserialize)]
struct ReadQuery {
    since: Option<u64>,
    limit: Option<usize>,
    #[serde(default)]
    peek: bool,
}

#[derive(Deserialize)]
struct WaitQuery {
    since: Option<u64>,
    timeout_ms: Option<u64>,
    kind: Option<PeerKind>,
    title: Option<String>,
    host: Option<String>,
    cwd: Option<String>,
    session_id: Option<String>,
}

async fn handle_health() -> impl IntoResponse {
    Json(serde_json::json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

async fn handle_register(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<RegisterRequest>,
) -> Result<Json<RegisterOutput>, ApiError> {
    validate_peer_name(&req.name).map_err(ApiError::bad_request)?;
    let bus = state.bus.clone();
    let (record, latest_id) = tokio::task::spawn_blocking(move || {
        bus.register_peer(
            &req.name,
            req.kind,
            req.cwd,
            req.host,
            req.session_id,
            req.title,
        )
    })
    .await
    .map_err(|e| ApiError::internal(format!("task join error: {e}")))?
    .map_err(ApiError::internal)?;

    Ok(Json(RegisterOutput {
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
    }))
}

async fn handle_list(
    State(state): State<Arc<ServerState>>,
    Query(query): Query<ListQuery>,
) -> Result<Json<ListOutput>, ApiError> {
    let state_clone = Arc::clone(&state);
    let all = query.all;
    let entries = tokio::task::spawn_blocking(move || -> Result<Vec<PeerListEntry>, String> {
        let peers = state_clone.bus.list_peers()?;
        let cutoff = now_unix_secs().saturating_sub(ACTIVE_WINDOW_SECS);
        let mut entries = Vec::new();
        for peer in peers {
            let listening = state_clone.is_listening(&peer.name);
            let status = if listening { "listening" } else { "idle" };
            let recently_seen =
                parse_iso8601_unix_secs(&peer.last_seen).is_some_and(|ts| ts >= cutoff);
            if !all && !listening && !recently_seen {
                continue;
            }
            let unread = state_clone.bus.count_unread(&peer.name, peer.cursor)?;
            entries.push(PeerListEntry {
                name: peer.name,
                kind: peer.kind,
                title: peer.title,
                host: peer.host,
                status: status.to_string(),
                wait_pid: None,
                cwd: peer.cwd,
                session_id: peer.session_id,
                cursor: peer.cursor,
                unread,
                last_seen: peer.last_seen,
            });
        }
        Ok(entries)
    })
    .await
    .map_err(|e| ApiError::internal(format!("task join error: {e}")))?
    .map_err(ApiError::internal)?;

    Ok(Json(ListOutput { peers: entries }))
}

async fn handle_leave(
    State(state): State<Arc<ServerState>>,
    Path(name): Path<String>,
    Query(query): Query<LeaveQuery>,
) -> Result<Json<LeaveOutput>, ApiError> {
    validate_peer_name(&name).map_err(ApiError::bad_request)?;
    state.clear_waiter_grace(&name);

    let bus = state.bus.clone();
    let peer_name = name.clone();
    let purge = query.purge;
    let (removed, purged) =
        tokio::task::spawn_blocking(move || bus.leave_peer(&peer_name, purge))
            .await
            .map_err(|e| ApiError::internal(format!("task join error: {e}")))?
            .map_err(ApiError::internal)?;

    Ok(Json(LeaveOutput {
        name,
        removed,
        purged,
    }))
}

async fn handle_send(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<SendRequest>,
) -> Result<Json<SendOutput>, ApiError> {
    validate_peer_name(&req.from).map_err(ApiError::bad_request)?;
    validate_peer_name(&req.to).map_err(ApiError::bad_request)?;
    if req.body.is_empty() {
        return Err(ApiError::bad_request("message body cannot be empty"));
    }

    let to_for_notify = req.to.clone();
    let bus = state.bus.clone();
    let (msg, _) = tokio::task::spawn_blocking(move || {
        bus.send_message(&req.from, &req.to, req.body, req.reply_to)
    })
    .await
    .map_err(|e| ApiError::internal(format!("task join error: {e}")))?
    .map_err(ApiError::internal)?;

    let recipient_listening = state.is_listening(&to_for_notify);
    state.notify_peer(&to_for_notify);

    Ok(Json(SendOutput {
        id: msg.id,
        from: msg.from,
        to: msg.to,
        body: msg.body,
        reply_to: msg.reply_to,
        ts: msg.ts,
        recipient_listening,
    }))
}

async fn handle_read(
    State(state): State<Arc<ServerState>>,
    Path(name): Path<String>,
    Query(query): Query<ReadQuery>,
) -> Result<Json<MessagesOutput>, ApiError> {
    validate_peer_name(&name).map_err(ApiError::bad_request)?;

    let bus = state.bus.clone();
    let peer_name = name.clone();
    let output = tokio::task::spawn_blocking(move || -> Result<MessagesOutput, String> {
        let stored_cursor = bus.read_peer(&peer_name)?.map(|p| p.cursor).unwrap_or(0);
        let effective_cursor = query.since.unwrap_or(stored_cursor);
        let mut messages = bus.read_messages_since(&peer_name, effective_cursor)?;
        if let Some(limit) = query.limit {
            messages.truncate(limit);
        }
        let reported_cursor = if query.peek {
            stored_cursor
        } else if let Some(last) = messages.last() {
            bus.advance_cursor_remote(&peer_name, last.id)?;
            last.id
        } else {
            stored_cursor
        };
        Ok(MessagesOutput {
            peer: peer_name,
            cursor: reported_cursor,
            messages,
        })
    })
    .await
    .map_err(|e| ApiError::internal(format!("task join error: {e}")))?
    .map_err(ApiError::internal)?;

    Ok(Json(output))
}

async fn handle_wait(
    State(state): State<Arc<ServerState>>,
    Path(name): Path<String>,
    Query(query): Query<WaitQuery>,
) -> Result<Json<WaitResponse>, ApiError> {
    validate_peer_name(&name).map_err(ApiError::bad_request)?;
    let timeout_ms = query
        .timeout_ms
        .unwrap_or(DEFAULT_WAIT_SLICE_MS)
        .min(MAX_WAIT_SLICE_MS);

    let bus = state.bus.clone();
    let peer_name = name.clone();
    let peer = tokio::task::spawn_blocking(move || {
        bus.enter_wait(
            &peer_name,
            query.kind,
            query.cwd,
            query.host,
            query.session_id,
            query.title,
            None,
        )
    })
    .await
    .map_err(|e| ApiError::internal(format!("task join error: {e}")))?
    .map_err(ApiError::internal)?;

    let effective_cursor = query.since.unwrap_or(peer.cursor);
    let _waiter_guard = state.enter_waiter(&name);
    let notify = state.notifier_for(&name);
    let mut shutdown_rx = state.shutdown_tx.subscribe();
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);

    loop {
        // Arm the notification BEFORE scanning disk so no concurrent send can slip between scan and await.
        let notified = notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();

        let bus_scan = state.bus.clone();
        let scan_name = name.clone();
        let messages =
            tokio::task::spawn_blocking(move || bus_scan.read_messages_since(&scan_name, effective_cursor))
                .await
                .map_err(|e| ApiError::internal(format!("task join error: {e}")))?
                .map_err(ApiError::internal)?;

        if !messages.is_empty() {
            let max_id = messages.last().map(|m| m.id).unwrap_or(effective_cursor);
            let bus_adv = state.bus.clone();
            let adv_name = name.clone();
            tokio::task::spawn_blocking(move || bus_adv.advance_cursor_remote(&adv_name, max_id))
                .await
                .map_err(|e| ApiError::internal(format!("task join error: {e}")))?
                .map_err(ApiError::internal)?;

            return Ok(Json(WaitResponse {
                peer: name,
                cursor: max_id,
                messages,
                timed_out: false,
            }));
        }

        if *shutdown_rx.borrow() || tokio::time::Instant::now() >= deadline {
            return Ok(Json(WaitResponse {
                peer: name,
                cursor: effective_cursor,
                messages: Vec::new(),
                timed_out: true,
            }));
        }

        tokio::select! {
            _ = &mut notified => {
                // Brief coalesce window to batch back-to-back burst writes cleanly.
                let coalesce_until =
                    (tokio::time::Instant::now() + Duration::from_millis(COALESCE_WINDOW_MS))
                        .min(deadline);
                tokio::time::sleep_until(coalesce_until).await;
            }
            _ = tokio::time::sleep_until(deadline) => {
                let bus_final = state.bus.clone();
                let final_name = name.clone();
                let final_msgs = tokio::task::spawn_blocking(move || {
                    bus_final.read_messages_since(&final_name, effective_cursor)
                })
                .await
                .map_err(|e| ApiError::internal(format!("task join error: {e}")))?
                .map_err(ApiError::internal)?;

                if !final_msgs.is_empty() {
                    let max_id = final_msgs.last().map(|m| m.id).unwrap_or(effective_cursor);
                    let bus_adv = state.bus.clone();
                    let adv_name = name.clone();
                    tokio::task::spawn_blocking(move || {
                        bus_adv.advance_cursor_remote(&adv_name, max_id)
                    })
                    .await
                    .map_err(|e| ApiError::internal(format!("task join error: {e}")))?
                    .map_err(ApiError::internal)?;
                    return Ok(Json(WaitResponse {
                        peer: name,
                        cursor: max_id,
                        messages: final_msgs,
                        timed_out: false,
                    }));
                }

                return Ok(Json(WaitResponse {
                    peer: name,
                    cursor: effective_cursor,
                    messages: Vec::new(),
                    timed_out: true,
                }));
            }
            _ = shutdown_rx.changed() => {
                return Ok(Json(WaitResponse {
                    peer: name,
                    cursor: effective_cursor,
                    messages: Vec::new(),
                    timed_out: true,
                }));
            }
        }
    }
}

async fn shutdown_signal(shutdown_tx: watch::Sender<bool>) {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    let _ = shutdown_tx.send(true);
}

pub fn run_server(
    bind: Option<String>,
    data_dir: Option<PathBuf>,
    cli_token: Option<String>,
) -> Result<(), String> {
    let bind_addr = bind
        .or_else(|| non_empty_env("AGENT_BUS_BIND"))
        .unwrap_or_else(|| DEFAULT_BIND.to_string());

    let bus = match data_dir {
        Some(dir) => Bus::open_at(dir)?,
        None => Bus::open_default()?,
    };

    let token = cli_token
        .or_else(|| non_empty_env("AGENT_BUS_TOKEN"))
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("failed to initialize async runtime: {e}"))?;

    rt.block_on(async move {
        let listener = TcpListener::bind(&bind_addr)
            .await
            .map_err(|e| format!("failed to bind {bind_addr}: {e}"))?;
        let local_addr = listener
            .local_addr()
            .map_err(|e| format!("failed to read bound address: {e}"))?;

        let auth_desc = if token.is_some() {
            "bearer token"
        } else {
            "none — private network only (Tailscale / WireGuard / SSH tunnel)"
        };

        eprintln!("agent-bus server listening on http://{local_addr}");
        eprintln!("data dir: {}", bus.root().display());
        eprintln!("auth: {auth_desc}");

        let (shutdown_tx, _shutdown_rx) = watch::channel(false);
        let state = Arc::new(ServerState::new(bus, token, shutdown_tx.clone()));

        let protected = Router::new()
            .route("/v1/peers/register", post(handle_register))
            .route("/v1/peers", get(handle_list))
            .route("/v1/peers/{name}", delete(handle_leave))
            .route("/v1/messages", post(handle_send))
            .route("/v1/messages/{name}", get(handle_read))
            .route("/v1/wait/{name}", get(handle_wait))
            .route_layer(middleware::from_fn_with_state(
                Arc::clone(&state),
                require_auth,
            ));

        let app = Router::new()
            .route("/v1/health", get(handle_health))
            .merge(protected)
            .with_state(state);

        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal(shutdown_tx))
            .await
            .map_err(|e| format!("server error: {e}"))
    })
}
