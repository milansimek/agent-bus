use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::env;
use std::fmt;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PeerKind {
    Agy,
    Claude,
    Other,
}

impl PeerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            PeerKind::Agy => "agy",
            PeerKind::Claude => "claude",
            PeerKind::Other => "other",
        }
    }
}

impl fmt::Display for PeerKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerRecord {
    pub name: String,
    pub kind: PeerKind,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    pub cwd: String,
    pub session_id: Option<String>,
    pub wait_pid: Option<u32>,
    pub cursor: u64,
    pub registered_at: String,
    pub last_seen: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: u64,
    pub from: String,
    pub to: String,
    pub body: String,
    pub reply_to: Option<u64>,
    pub ts: String,
}

#[derive(Debug, Clone)]
pub struct Bus {
    root: PathBuf,
}

impl Bus {
    pub fn open_at(root: PathBuf) -> Result<Self, String> {
        let bus = Self { root };
        bus.ensure_base_dirs()?;
        Ok(bus)
    }

    pub fn open_default() -> Result<Self, String> {
        Self::open_at(resolve_data_dir()?)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn peers_dir(&self) -> PathBuf {
        self.root.join("peers")
    }

    pub fn inbox_root(&self) -> PathBuf {
        self.root.join("inbox")
    }

    pub fn peer_file(&self, name: &str) -> PathBuf {
        self.peers_dir().join(format!("{name}.json"))
    }

    pub fn peer_lock_file(&self, name: &str) -> PathBuf {
        self.peers_dir().join(format!("{name}.lock"))
    }

    pub fn inbox_dir(&self, name: &str) -> PathBuf {
        self.inbox_root().join(name)
    }

    pub fn inbox_lock_file(&self, name: &str) -> PathBuf {
        self.inbox_dir(name).join(".lock")
    }

    pub fn ensure_base_dirs(&self) -> Result<(), String> {
        create_dir_secure(&self.root)?;
        create_dir_secure(&self.peers_dir())?;
        create_dir_secure(&self.inbox_root())?;
        Ok(())
    }

    pub fn ensure_inbox(&self, name: &str) -> Result<PathBuf, String> {
        validate_peer_name(name)?;
        let dir = self.inbox_dir(name);
        create_dir_secure(&dir)?;
        Ok(dir)
    }

    pub fn read_peer(&self, name: &str) -> Result<Option<PeerRecord>, String> {
        validate_peer_name(name)?;
        let path = self.peer_file(name);
        match fs::read_to_string(&path) {
            Ok(content) => serde_json::from_str(&content)
                .map(Some)
                .map_err(|e| format!("failed to parse peer record {}: {e}", path.display())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("failed to read peer record {}: {e}", path.display())),
        }
    }

    pub fn update_peer<F, R>(&self, name: &str, f: F) -> Result<R, String>
    where
        F: FnOnce(Option<PeerRecord>) -> Result<(Option<PeerRecord>, R), String>,
    {
        validate_peer_name(name)?;
        self.ensure_base_dirs()?;
        let _lock = lock_exclusive(&self.peer_lock_file(name))?;
        let existing = self.read_peer(name)?;
        let (updated, result) = f(existing)?;
        if let Some(record) = updated {
            write_json_atomic(&self.peer_file(name), &record)?;
        }
        Ok(result)
    }

    pub fn register_peer(
        &self,
        name: &str,
        kind: PeerKind,
        cwd: Option<String>,
        host: Option<String>,
        session_id: Option<String>,
        title: Option<String>,
    ) -> Result<(PeerRecord, u64), String> {
        validate_peer_name(name)?;
        self.ensure_inbox(name)?;

        let now = now_iso8601();
        let resolved_cwd = match cwd {
            Some(c) => c,
            None => default_cwd(),
        };

        let record = self.update_peer(name, |existing| {
            let record = match existing {
                Some(mut prev) => {
                    prev.kind = kind;
                    prev.cwd = resolved_cwd;
                    if let Some(h) = host {
                        prev.host = Some(h);
                    }
                    if let Some(s) = session_id {
                        prev.session_id = Some(s);
                    }
                    if let Some(t) = title {
                        prev.title = Some(t);
                    }
                    prev.last_seen = now.clone();
                    if let Some(pid) = prev.wait_pid
                        && !is_pid_alive(pid)
                    {
                        prev.wait_pid = None;
                    }
                    prev
                }
                None => PeerRecord {
                    name: name.to_string(),
                    kind,
                    title,
                    host,
                    cwd: resolved_cwd,
                    session_id,
                    wait_pid: None,
                    cursor: 0,
                    registered_at: now.clone(),
                    last_seen: now.clone(),
                },
            };
            Ok((Some(record.clone()), record))
        })?;

        let latest_id = self.latest_message_id(name)?;
        Ok((record, latest_id))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn enter_wait(
        &self,
        name: &str,
        kind: Option<PeerKind>,
        cwd: Option<String>,
        host: Option<String>,
        session_id: Option<String>,
        title: Option<String>,
        my_pid: Option<u32>,
    ) -> Result<PeerRecord, String> {
        validate_peer_name(name)?;
        self.ensure_inbox(name)?;
        let now = now_iso8601();

        self.update_peer(name, |existing| {
            let record = match existing {
                Some(mut prev) => {
                    if let Some(k) = kind {
                        prev.kind = k;
                    }
                    if let Some(c) = cwd {
                        prev.cwd = c;
                    }
                    if let Some(h) = host {
                        prev.host = Some(h);
                    }
                    if let Some(s) = session_id {
                        prev.session_id = Some(s);
                    }
                    if let Some(t) = title {
                        prev.title = Some(t);
                    }
                    if let Some(pid) = my_pid {
                        prev.wait_pid = Some(pid);
                    }
                    prev.last_seen = now.clone();
                    prev
                }
                None => PeerRecord {
                    name: name.to_string(),
                    kind: kind.unwrap_or(PeerKind::Other),
                    title,
                    host,
                    cwd: cwd.unwrap_or_else(default_cwd),
                    session_id,
                    wait_pid: my_pid,
                    cursor: 0,
                    registered_at: now.clone(),
                    last_seen: now.clone(),
                },
            };
            Ok((Some(record.clone()), record))
        })
    }

    pub fn finish_wait(
        &self,
        name: &str,
        my_pid: u32,
        new_cursor: Option<u64>,
    ) -> Result<(), String> {
        let now = now_iso8601();
        self.update_peer(name, |existing| {
            let Some(mut prev) = existing else {
                return Ok((None, ()));
            };
            let mut changed = false;
            if prev.wait_pid == Some(my_pid) {
                prev.wait_pid = None;
                changed = true;
            }
            if let Some(cursor) = new_cursor {
                prev.cursor = cursor;
                changed = true;
            }
            if changed {
                prev.last_seen = now;
                Ok((Some(prev), ()))
            } else {
                Ok((None, ()))
            }
        })
    }

    pub fn clear_wait_pid(&self, name: &str, my_pid: u32) -> Result<(), String> {
        self.finish_wait(name, my_pid, None)
    }

    pub fn advance_cursor(&self, name: &str, new_cursor: u64) -> Result<(), String> {
        let now = now_iso8601();
        self.update_peer(name, |existing| {
            let record = match existing {
                Some(mut prev) => {
                    prev.cursor = new_cursor;
                    prev.last_seen = now.clone();
                    prev
                }
                None => {
                    let detected = crate::detect::detect_session();
                    PeerRecord {
                        name: name.to_string(),
                        kind: detected.kind.unwrap_or(PeerKind::Other),
                        title: detected.title,
                        host: crate::detect::local_hostname(),
                        cwd: default_cwd(),
                        session_id: detected.session_id,
                        wait_pid: None,
                        cursor: new_cursor,
                        registered_at: now.clone(),
                        last_seen: now.clone(),
                    }
                }
            };
            Ok((Some(record), ()))
        })
    }

    pub fn advance_cursor_remote(&self, name: &str, new_cursor: u64) -> Result<(), String> {
        let now = now_iso8601();
        self.update_peer(name, |existing| {
            let record = match existing {
                Some(mut prev) => {
                    prev.cursor = new_cursor;
                    prev.last_seen = now.clone();
                    prev
                }
                None => PeerRecord {
                    name: name.to_string(),
                    kind: PeerKind::Other,
                    title: None,
                    host: None,
                    cwd: String::new(),
                    session_id: None,
                    wait_pid: None,
                    cursor: new_cursor,
                    registered_at: now.clone(),
                    last_seen: now.clone(),
                },
            };
            Ok((Some(record), ()))
        })
    }

    pub fn touch_last_seen_if_exists(&self, name: &str) -> Result<(), String> {
        validate_peer_name(name)?;
        if !self.peer_file(name).exists() {
            return Ok(());
        }
        let now = now_iso8601();
        self.update_peer(name, |existing| match existing {
            Some(mut prev) => {
                prev.last_seen = now;
                Ok((Some(prev), ()))
            }
            None => Ok((None, ())),
        })
    }

    pub fn send_message(
        &self,
        from: &str,
        to: &str,
        body: String,
        reply_to: Option<u64>,
    ) -> Result<(Message, bool), String> {
        validate_peer_name(from)?;
        validate_peer_name(to)?;
        if body.is_empty() {
            return Err("message body cannot be empty".to_string());
        }

        let inbox = self.ensure_inbox(to)?;
        let message = {
            let _lock = lock_exclusive(&self.inbox_lock_file(to))?;
            let max_id = max_message_id_in_dir(&inbox)?;
            let next_id = max_id
                .checked_add(1)
                .ok_or_else(|| "message id overflow".to_string())?;
            let msg = Message {
                id: next_id,
                from: from.to_string(),
                to: to.to_string(),
                body,
                reply_to,
                ts: now_iso8601(),
            };
            let msg_path = inbox.join(format!("{next_id:020}.json"));
            write_json_atomic(&msg_path, &msg)?;
            msg
        };

        self.touch_last_seen_if_exists(from)?;

        let recipient_listening = self
            .read_peer(to)?
            .and_then(|p| p.wait_pid)
            .is_some_and(is_pid_alive);

        Ok((message, recipient_listening))
    }

    pub fn latest_message_id(&self, name: &str) -> Result<u64, String> {
        validate_peer_name(name)?;
        max_message_id_in_dir(&self.inbox_dir(name))
    }

    pub fn count_unread(&self, name: &str, cursor: u64) -> Result<u64, String> {
        let dir = self.inbox_dir(name);
        let ids = list_message_ids_in_dir(&dir)?;
        Ok(ids.into_iter().filter(|&id| id > cursor).count() as u64)
    }

    pub fn read_messages_since(&self, name: &str, since: u64) -> Result<Vec<Message>, String> {
        validate_peer_name(name)?;
        let dir = self.inbox_dir(name);
        let mut ids: Vec<u64> = list_message_ids_in_dir(&dir)?
            .into_iter()
            .filter(|&id| id > since)
            .collect();
        ids.sort_unstable();

        let mut messages = Vec::with_capacity(ids.len());
        for id in ids {
            let path = dir.join(format!("{id:020}.json"));
            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("failed to read message {}: {e}", path.display())),
            };
            let msg: Message = serde_json::from_str(&content)
                .map_err(|e| format!("failed to parse message {}: {e}", path.display()))?;
            messages.push(msg);
        }
        Ok(messages)
    }

    pub fn list_peers(&self) -> Result<Vec<PeerRecord>, String> {
        let dir = self.peers_dir();
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("failed to read peers dir {}: {e}", dir.display())),
        };

        let mut peers = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| format!("failed to read peer entry: {e}"))?;
            let fname = entry.file_name();
            let Some(fname_str) = fname.to_str() else {
                continue;
            };
            if fname_str.starts_with('.') || !fname_str.ends_with(".json") {
                continue;
            }
            let path = entry.path();
            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("failed to read {}: {e}", path.display())),
            };
            let record: PeerRecord = serde_json::from_str(&content)
                .map_err(|e| format!("failed to parse {}: {e}", path.display()))?;
            peers.push(record);
        }
        peers.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(peers)
    }

    pub fn leave_peer(&self, name: &str, purge: bool) -> Result<(bool, bool), String> {
        validate_peer_name(name)?;
        let peer_path = self.peer_file(name);
        let removed = match fs::remove_file(&peer_path) {
            Ok(()) => true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(format!("failed to remove {}: {e}", peer_path.display())),
        };
        let _ = fs::remove_file(self.peer_lock_file(name));

        let purged = if purge {
            let inbox = self.inbox_dir(name);
            match fs::remove_dir_all(&inbox) {
                Ok(()) => true,
                Err(e) if e.kind() == io::ErrorKind::NotFound => false,
                Err(e) => return Err(format!("failed to purge {}: {e}", inbox.display())),
            }
        } else {
            false
        };

        Ok((removed, purged))
    }
}

pub fn resolve_data_dir() -> Result<PathBuf, String> {
    if let Some(dir) = non_empty_env("AGENT_BUS_DIR") {
        return Ok(PathBuf::from(dir));
    }
    if let Some(xdg) = non_empty_env("XDG_DATA_HOME") {
        return Ok(PathBuf::from(xdg).join("agent-bus"));
    }
    if let Some(home) = non_empty_env("HOME").or_else(|| non_empty_env("USERPROFILE")) {
        return Ok(PathBuf::from(home).join(".local/share/agent-bus"));
    }
    Err("cannot determine data directory: set AGENT_BUS_DIR, XDG_DATA_HOME, or HOME".to_string())
}

pub fn validate_peer_name(name: &str) -> Result<(), String> {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return Err(format!(
            "invalid peer name '{name}': must be 1..=64 characters matching ^[a-z0-9][a-z0-9._-]{{0,63}}$"
        ));
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return Err(format!(
            "invalid peer name '{name}': must start with a-z or 0-9"
        ));
    }
    for &b in &bytes[1..] {
        if !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_' || b == b'-') {
            return Err(format!(
                "invalid peer name '{name}': allowed characters are a-z, 0-9, '.', '_', '-'"
            ));
        }
    }
    Ok(())
}

pub(crate) fn default_cwd() -> String {
    env::current_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| ".".to_string())
}

pub(crate) fn non_empty_env(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.is_empty())
}

pub(crate) fn create_dir_secure(path: &Path) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);
    builder
        .create(path)
        .map_err(|e| format!("failed to create directory {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn lock_exclusive(lock_path: &Path) -> Result<File, String> {
    let mut opts = OpenOptions::new();
    opts.create(true).read(true).write(true);
    #[cfg(unix)]
    opts.mode(0o600);
    let file = opts
        .open(lock_path)
        .map_err(|e| format!("failed to open lock file {}: {e}", lock_path.display()))?;
    file.lock()
        .map_err(|e| format!("failed to lock {}: {e}", lock_path.display()))?;
    Ok(file)
}

pub(crate) fn write_json_atomic<T: Serialize>(dest: &Path, value: &T) -> Result<(), String> {
    let parent = dest
        .parent()
        .ok_or_else(|| format!("destination has no parent dir: {}", dest.display()))?;
    let bytes =
        serde_json::to_vec_pretty(value).map_err(|e| format!("failed to serialize JSON: {e}"))?;

    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);

    let (tmp_path, mut tmp_file) = {
        let mut attempt = 0u32;
        loop {
            let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let candidate = parent.join(format!(".tmp-{pid}-{nanos:x}-{seq}"));
            let mut opts = OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            opts.mode(0o600);
            match opts.open(&candidate) {
                Ok(f) => break (candidate, f),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempt < 16 => {
                    attempt += 1;
                    continue;
                }
                Err(e) => {
                    return Err(format!(
                        "failed to create temp file {}: {e}",
                        candidate.display()
                    ));
                }
            }
        }
    };

    let write_res = (|| -> io::Result<()> {
        tmp_file.write_all(&bytes)?;
        tmp_file.write_all(b"\n")?;
        tmp_file.flush()?;
        Ok(())
    })();

    if let Err(e) = write_res {
        drop(tmp_file);
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("failed to write temp file {}: {e}", tmp_path.display()));
    }
    drop(tmp_file);

    if let Err(e) = fs::rename(&tmp_path, dest) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "failed to rename {} to {}: {e}",
            tmp_path.display(),
            dest.display()
        ));
    }
    Ok(())
}

fn parse_message_filename(name: &str) -> Option<u64> {
    if name.starts_with('.') {
        return None;
    }
    let stem = name.strip_suffix(".json")?;
    if stem.is_empty() || !stem.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    stem.parse::<u64>().ok()
}

fn list_message_ids_in_dir(dir: &Path) -> Result<Vec<u64>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("failed to read inbox {}: {e}", dir.display())),
    };
    let mut ids = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("failed to read inbox entry: {e}"))?;
        let fname = entry.file_name();
        if let Some(s) = fname.to_str()
            && let Some(id) = parse_message_filename(s)
        {
            ids.push(id);
        }
    }
    Ok(ids)
}

fn max_message_id_in_dir(dir: &Path) -> Result<u64, String> {
    Ok(list_message_ids_in_dir(dir)?.into_iter().max().unwrap_or(0))
}

#[cfg(unix)]
pub fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 || pid > i32::MAX as u32 {
        return false;
    }
    let ret = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if ret == 0 {
        true
    } else {
        io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

#[cfg(not(unix))]
pub fn is_pid_alive(_pid: u32) -> bool {
    false
}

pub fn peer_status(peer: &PeerRecord) -> (&'static str, Option<u32>) {
    match peer.wait_pid {
        Some(pid) if is_pid_alive(pid) => ("listening", Some(pid)),
        _ => ("idle", None),
    }
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn now_iso8601() -> String {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    format_unix_millis(dur.as_secs(), dur.subsec_millis())
}

fn format_unix_millis(secs: u64, millis: u32) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

pub fn parse_iso8601_unix_secs(ts: &str) -> Option<u64> {
    let s = ts.strip_suffix('Z')?;
    let (date, time) = s.split_once('T')?;
    let mut d_parts = date.split('-');
    let year: i64 = d_parts.next()?.parse().ok()?;
    let month: u32 = d_parts.next()?.parse().ok()?;
    let day: u32 = d_parts.next()?.parse().ok()?;
    if d_parts.next().is_some() {
        return None;
    }

    let time_whole = time.split('.').next()?;
    let mut t_parts = time_whole.split(':');
    let hour: u64 = t_parts.next()?.parse().ok()?;
    let minute: u64 = t_parts.next()?.parse().ok()?;
    let second: u64 = t_parts.next()?.parse().ok()?;
    if t_parts.next().is_some() {
        return None;
    }

    let days = days_from_civil(year, month, day);
    if days < 0 {
        return None;
    }
    Some((days as u64) * 86_400 + hour * 3_600 + minute * 60 + second)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let d = d as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

pub fn parse_duration(raw: &str) -> Result<Duration, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("timeout duration cannot be empty".to_string());
    }
    let (num_str, mult_ms): (&str, u64) = if let Some(n) = s.strip_suffix("ms") {
        (n, 1)
    } else if let Some(n) = s.strip_suffix('s') {
        (n, 1_000)
    } else if let Some(n) = s.strip_suffix('m') {
        (n, 60_000)
    } else if let Some(n) = s.strip_suffix('h') {
        (n, 3_600_000)
    } else if let Some(n) = s.strip_suffix('d') {
        (n, 86_400_000)
    } else {
        return Err(format!(
            "invalid duration '{raw}': expected <number><ms|s|m|h|d> (e.g. 500ms, 30s, 5m, 12h, 1d)"
        ));
    };

    let val: u64 = num_str.parse().map_err(|_| {
        format!(
            "invalid duration '{raw}': expected positive integer before unit"
        )
    })?;
    let total_ms = val
        .checked_mul(mult_ms)
        .ok_or_else(|| format!("duration '{raw}' is too large"))?;
    Ok(Duration::from_millis(total_ms))
}
