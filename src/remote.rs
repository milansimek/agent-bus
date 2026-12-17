use crate::bus::PeerKind;
use crate::cli::{
    LeaveOutput, ListOutput, MessagesOutput, RegisterOutput, RegisterRequest, SendOutput,
    SendRequest, WaitResponse,
};
use crate::config::RemoteEndpoint;
use reqwest::StatusCode;
use reqwest::blocking::{Client, RequestBuilder, Response};
use serde::de::DeserializeOwned;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const RPC_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_CLIENT_WAIT_SLICE_MS: u64 = 25_000;
const WAIT_HTTP_OVERHEAD: Duration = Duration::from_secs(15);
const BACKOFF_MS: &[u64] = &[500, 1_000, 2_000, 5_000];

#[derive(Debug)]
enum RemoteError {
    Fatal(String),
    Transient(String),
}

impl RemoteError {
    fn into_message(self) -> String {
        match self {
            RemoteError::Fatal(m) | RemoteError::Transient(m) => m,
        }
    }
}

pub struct RemoteWaitParams {
    pub name: String,
    pub since: Option<u64>,
    pub timeout: Duration,
    pub kind: Option<PeerKind>,
    pub title: Option<String>,
    pub host: Option<String>,
    pub cwd: Option<String>,
    pub session_id: Option<String>,
}

pub enum RemoteWaitOutcome {
    Messages(WaitResponse),
    TimedOut { cursor: u64 },
    Interrupted,
}

enum WaitSignal {
    SliceDone(Result<WaitResponse, RemoteError>),
    Interrupted,
}

#[derive(Clone)]
pub struct RemoteClient {
    client: Client,
    base_url: String,
    token: Option<String>,
}

impl RemoteClient {
    pub fn new(endpoint: RemoteEndpoint) -> Result<Self, String> {
        let client = Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .map_err(|e| format!("failed to initialize HTTP client: {e}"))?;
        Ok(Self {
            client,
            base_url: endpoint.server,
            token: endpoint.token,
        })
    }

    fn apply_auth(&self, req: RequestBuilder) -> RequestBuilder {
        match &self.token {
            Some(tok) => req.bearer_auth(tok),
            None => req,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    fn send_json<T: DeserializeOwned>(&self, req: RequestBuilder) -> Result<T, RemoteError> {
        let resp = req.send().map_err(|e| {
            if e.is_builder() {
                RemoteError::Fatal(format!("invalid HTTP request: {e}"))
            } else {
                RemoteError::Transient(format!("request to {} failed: {e}", self.base_url))
            }
        })?;
        parse_response(resp)
    }

    pub fn register(&self, req: &RegisterRequest) -> Result<RegisterOutput, String> {
        let builder = self
            .apply_auth(self.client.post(self.url("/v1/peers/register")))
            .timeout(RPC_TIMEOUT)
            .json(req);
        self.send_json(builder).map_err(RemoteError::into_message)
    }

    pub fn list(&self, all: bool) -> Result<ListOutput, String> {
        let mut builder = self
            .apply_auth(self.client.get(self.url("/v1/peers")))
            .timeout(RPC_TIMEOUT);
        if all {
            builder = builder.query(&[("all", "true")]);
        }
        self.send_json(builder).map_err(RemoteError::into_message)
    }

    pub fn send(&self, req: &SendRequest) -> Result<SendOutput, String> {
        let builder = self
            .apply_auth(self.client.post(self.url("/v1/messages")))
            .timeout(RPC_TIMEOUT)
            .json(req);
        self.send_json(builder).map_err(RemoteError::into_message)
    }

    pub fn read(
        &self,
        name: &str,
        since: Option<u64>,
        limit: Option<usize>,
        peek: bool,
    ) -> Result<MessagesOutput, String> {
        let mut query: Vec<(&str, String)> = Vec::new();
        if let Some(s) = since {
            query.push(("since", s.to_string()));
        }
        if let Some(l) = limit {
            query.push(("limit", l.to_string()));
        }
        if peek {
            query.push(("peek", "true".to_string()));
        }
        let builder = self
            .apply_auth(self.client.get(self.url(&format!("/v1/messages/{name}"))))
            .timeout(RPC_TIMEOUT)
            .query(&query);
        self.send_json(builder).map_err(RemoteError::into_message)
    }

    pub fn leave(&self, name: &str, purge: bool) -> Result<LeaveOutput, String> {
        let mut builder = self
            .apply_auth(self.client.delete(self.url(&format!("/v1/peers/{name}"))))
            .timeout(RPC_TIMEOUT);
        if purge {
            builder = builder.query(&[("purge", "true")]);
        }
        self.send_json(builder).map_err(RemoteError::into_message)
    }

    fn wait_slice(
        &self,
        params: &RemoteWaitParams,
        since: Option<u64>,
        slice_ms: u64,
    ) -> Result<WaitResponse, RemoteError> {
        let mut query: Vec<(&str, String)> = Vec::new();
        if let Some(s) = since {
            query.push(("since", s.to_string()));
        }
        query.push(("timeout_ms", slice_ms.to_string()));
        if let Some(k) = params.kind {
            query.push(("kind", k.as_str().to_string()));
        }
        if let Some(ref t) = params.title {
            query.push(("title", t.clone()));
        }
        if let Some(ref h) = params.host {
            query.push(("host", h.clone()));
        }
        if let Some(ref c) = params.cwd {
            query.push(("cwd", c.clone()));
        }
        if let Some(ref sid) = params.session_id {
            query.push(("session_id", sid.clone()));
        }

        let builder = self
            .apply_auth(
                self.client
                    .get(self.url(&format!("/v1/wait/{}", params.name))),
            )
            .timeout(Duration::from_millis(slice_ms) + WAIT_HTTP_OVERHEAD)
            .query(&query);
        self.send_json(builder)
    }

    pub fn wait(&self, params: RemoteWaitParams) -> Result<RemoteWaitOutcome, String> {
        let (tx, rx) = mpsc::channel::<WaitSignal>();
        let interrupted = Arc::new(AtomicBool::new(false));
        {
            let tx_sig = tx.clone();
            let flag = Arc::clone(&interrupted);
            ctrlc::set_handler(move || {
                flag.store(true, Ordering::SeqCst);
                let _ = tx_sig.send(WaitSignal::Interrupted);
            })
            .map_err(|e| format!("failed to install signal handler: {e}"))?;
        }

        let params = Arc::new(params);
        let deadline = Instant::now() + params.timeout;
        let mut effective_since = params.since;
        let mut last_cursor = params.since.unwrap_or(0);
        let mut backoff_idx = 0usize;
        let mut attempted_once = false;
        let mut ever_connected = false;

        loop {
            if interrupted.load(Ordering::SeqCst) {
                return Ok(RemoteWaitOutcome::Interrupted);
            }

            let remaining = deadline.saturating_duration_since(Instant::now());
            if attempted_once && remaining.is_zero() {
                return Ok(RemoteWaitOutcome::TimedOut {
                    cursor: last_cursor,
                });
            }
            attempted_once = true;

            let slice_ms = (remaining.as_millis() as u64).min(MAX_CLIENT_WAIT_SLICE_MS);
            let client_clone = self.clone();
            let params_clone = Arc::clone(&params);
            let tx_slice = tx.clone();
            thread::spawn(move || {
                let res = client_clone.wait_slice(&params_clone, effective_since, slice_ms);
                let _ = tx_slice.send(WaitSignal::SliceDone(res));
            });

            let slice_result = match rx.recv() {
                Ok(WaitSignal::Interrupted) => return Ok(RemoteWaitOutcome::Interrupted),
                Ok(WaitSignal::SliceDone(res)) => res,
                Err(_) => return Err("wait channel disconnected unexpectedly".to_string()),
            };

            match slice_result {
                Ok(resp) => {
                    ever_connected = true;
                    backoff_idx = 0;
                    last_cursor = resp.cursor;
                    if effective_since.is_none() {
                        effective_since = Some(resp.cursor);
                    }
                    if !resp.messages.is_empty() {
                        return Ok(RemoteWaitOutcome::Messages(resp));
                    }
                    if deadline.saturating_duration_since(Instant::now()).is_zero() {
                        return Ok(RemoteWaitOutcome::TimedOut {
                            cursor: last_cursor,
                        });
                    }
                }
                Err(RemoteError::Fatal(msg)) => return Err(msg),
                Err(RemoteError::Transient(msg)) => {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        if ever_connected {
                            return Ok(RemoteWaitOutcome::TimedOut {
                                cursor: last_cursor,
                            });
                        }
                        return Err(msg);
                    }
                    let delay_ms = BACKOFF_MS[backoff_idx.min(BACKOFF_MS.len() - 1)];
                    backoff_idx = (backoff_idx + 1).min(BACKOFF_MS.len() - 1);
                    let sleep_dur = Duration::from_millis(delay_ms).min(remaining);
                    match rx.recv_timeout(sleep_dur) {
                        Ok(WaitSignal::Interrupted) => return Ok(RemoteWaitOutcome::Interrupted),
                        Ok(WaitSignal::SliceDone(_)) | Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => {
                            return Err("wait channel disconnected unexpectedly".to_string());
                        }
                    }
                }
            }
        }
    }
}

fn parse_response<T: DeserializeOwned>(resp: Response) -> Result<T, RemoteError> {
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| RemoteError::Transient(format!("failed to read server response: {e}")))?;

    if status.is_success() {
        return serde_json::from_str(&body)
            .map_err(|e| RemoteError::Fatal(format!("invalid JSON from server: {e}")));
    }

    let detail = extract_error_detail(&body);
    let msg = match detail {
        Some(d) => format!("{d} (HTTP {})", status.as_u16()),
        None => format!("server returned HTTP {}", status.as_u16()),
    };

    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return Err(RemoteError::Fatal(format!("authentication failed: {msg}")));
    }
    if status.is_client_error() {
        return Err(RemoteError::Fatal(msg));
    }
    Err(RemoteError::Transient(msg))
}

fn extract_error_detail(body: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(body).ok()?;
    val.get("error")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}
