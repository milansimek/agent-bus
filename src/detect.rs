use crate::bus::{PeerKind, non_empty_env};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::PathBuf;

const AGY_HTTP_TIMEOUT: Duration = Duration::from_millis(500);
const MAX_HTTP_RESPONSE_BYTES: u64 = 1024 * 1024;
const SUMMARY_MAX_CHARS: usize = 80;
const DIR_SLUG_MAX_CHARS: usize = 24;
#[cfg(target_os = "linux")]
const MAX_PROC_ANCESTOR_HOPS: usize = 16;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DetectedSession {
    pub kind: Option<PeerKind>,
    pub session_id: Option<String>,
    pub title: Option<String>,
    pub is_subagent: bool,
    pub agy_verified_top_level: bool,
    pub is_interactive: Option<bool>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct AntigravityInfo {
    title: Option<String>,
    is_subagent: bool,
}

pub fn local_hostname() -> Option<String> {
    #[cfg(unix)]
    {
        let mut buf = [0u8; 256];
        let rc = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
        if rc != 0 {
            return None;
        }
        let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        let s = String::from_utf8_lossy(&buf[..len]);
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }
    #[cfg(windows)]
    {
        non_empty_env("COMPUTERNAME").and_then(|s| {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        })
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

pub fn detect_session() -> DetectedSession {
    detect_session_with_agy_id(None)
}

pub fn detect_session_with_agy_id(agy_conv_id: Option<&str>) -> DetectedSession {
    let conv_id = agy_conv_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| non_empty_env("ANTIGRAVITY_CONVERSATION_ID"));

    if let Some(conv_id) = conv_id {
        let info = non_empty_env("ANTIGRAVITY_LS_ADDRESS").and_then(|addr| {
            let csrf = non_empty_env("ANTIGRAVITY_CSRF_TOKEN");
            fetch_antigravity_info(&addr, &conv_id, csrf.as_deref())
        });
        let agy_verified_top_level = info.as_ref().is_some_and(|i| !i.is_subagent);
        return DetectedSession {
            kind: Some(PeerKind::Agy),
            session_id: Some(conv_id),
            title: info.as_ref().and_then(|i| i.title.clone()),
            is_subagent: info.as_ref().is_some_and(|i| i.is_subagent),
            agy_verified_top_level,
            is_interactive: None,
        };
    }

    if let Some(claude_session) = detect_claude_from_proc() {
        return claude_session;
    }

    if non_empty_env("CLAUDECODE").is_some() || non_empty_env("CLAUDE_CODE_ENTRYPOINT").is_some() {
        return DetectedSession {
            kind: Some(PeerKind::Claude),
            session_id: None,
            title: None,
            is_subagent: false,
            agy_verified_top_level: false,
            is_interactive: None,
        };
    }

    DetectedSession::default()
}

pub fn derive_peer_name(kind: PeerKind, cwd: &str, session_id: Option<&str>) -> String {
    let prefix = kind.as_str();

    let basename = Path::new(cwd)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");

    let mut slug = String::new();
    let mut last_dash = false;
    for ch in basename.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() {
            slug.push(lower);
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.len() > DIR_SLUG_MAX_CHARS {
        slug.truncate(DIR_SLUG_MAX_CHARS);
        while slug.ends_with('-') {
            slug.pop();
        }
    }
    if slug.is_empty() {
        slug.push_str("session");
    }

    let short_id: Option<String> = session_id.and_then(|sid| {
        let id: String = sid
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(4)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if id.is_empty() { None } else { Some(id) }
    });

    match short_id {
        Some(id) => format!("{prefix}-{slug}-{id}"),
        None => format!("{prefix}-{slug}"),
    }
}

fn fetch_antigravity_info(
    raw_addr: &str,
    conversation_id: &str,
    csrf_token: Option<&str>,
) -> Option<AntigravityInfo> {
    let trimmed = raw_addr.trim();
    if trimmed.starts_with("https://") {
        return None;
    }
    let addr = trimmed
        .strip_prefix("http://")
        .unwrap_or(trimmed)
        .trim_end_matches('/');
    if addr.is_empty() {
        return None;
    }

    let addrs = addr.to_socket_addrs().ok()?;
    let mut stream = None;
    for sock_addr in addrs {
        if let Ok(s) = TcpStream::connect_timeout(&sock_addr, AGY_HTTP_TIMEOUT) {
            stream = Some(s);
            break;
        }
    }
    let mut stream = stream?;
    stream.set_read_timeout(Some(AGY_HTTP_TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(AGY_HTTP_TIMEOUT)).ok()?;

    let body = serde_json::json!({ "conversationId": conversation_id }).to_string();
    let mut req = format!(
        "POST /product.v1.ConversationService/GetConversation HTTP/1.1\r\n\
         Host: {addr}\r\n\
         Content-Type: application/json\r\n\
         Connect-Protocol-Version: 1\r\n"
    );
    if let Some(token) = csrf_token {
        req.push_str(&format!("x-antigravity-csrf-token: {token}\r\n"));
    }
    req.push_str(&format!(
        "Content-Length: {}\r\n\
         Connection: close\r\n\
         \r\n\
         {body}",
        body.len()
    ));

    stream.write_all(req.as_bytes()).ok()?;
    stream.flush().ok()?;

    let mut response = Vec::new();
    let read_res = stream
        .take(MAX_HTTP_RESPONSE_BYTES)
        .read_to_end(&mut response);
    if read_res.is_err() && response.is_empty() {
        return None;
    }

    parse_antigravity_http_response(&response)
}

fn parse_antigravity_http_response(response: &[u8]) -> Option<AntigravityInfo> {
    let header_end = response.windows(4).position(|w| w == b"\r\n\r\n")?;
    let header_str = std::str::from_utf8(&response[..header_end]).ok()?;
    let raw_body = &response[header_end + 4..];

    let mut lines = header_str.split("\r\n");
    let status_line = lines.next()?;
    let status_code: u16 = status_line.split_whitespace().nth(1)?.parse().ok()?;
    if status_code != 200 {
        return None;
    }

    let is_chunked = lines.any(|line| {
        line.split_once(':').is_some_and(|(k, v)| {
            k.trim().eq_ignore_ascii_case("transfer-encoding")
                && v.to_ascii_lowercase().contains("chunked")
        })
    });

    let body_bytes = if is_chunked {
        decode_chunked(raw_body)?
    } else {
        raw_body.to_vec()
    };

    let json: Value = serde_json::from_slice(&body_bytes).ok()?;
    let is_subagent = json
        .pointer("/metadata/parentConversationId")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());

    let title = json
        .pointer("/annotations/title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            json.pointer("/state/summary")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|summary| truncate_chars(summary, SUMMARY_MAX_CHARS))
        });

    Some(AntigravityInfo { title, is_subagent })
}

fn decode_chunked(mut input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let crlf = input.windows(2).position(|w| w == b"\r\n")?;
        let size_line = std::str::from_utf8(&input[..crlf]).ok()?;
        let size_hex = size_line.split(';').next()?.trim();
        let size = usize::from_str_radix(size_hex, 16).ok()?;
        input = &input[crlf + 2..];
        if size == 0 {
            break;
        }
        if input.len() < size + 2 || &input[size..size + 2] != b"\r\n" {
            return None;
        }
        out.extend_from_slice(&input[..size]);
        input = &input[size + 2..];
    }
    Some(out)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    if max_chars == 0 {
        return String::new();
    }
    let prefix: String = s.chars().take(max_chars - 1).collect();
    format!("{}…", prefix.trim_end())
}

#[cfg(target_os = "linux")]
fn claude_sessions_dir() -> Option<PathBuf> {
    if let Some(dir) = non_empty_env("AGENT_BUS_CLAUDE_SESSIONS_DIR") {
        return Some(PathBuf::from(dir));
    }
    non_empty_env("HOME").map(|home| PathBuf::from(home).join(".claude/sessions"))
}

#[cfg(target_os = "linux")]
fn detect_claude_from_proc() -> Option<DetectedSession> {
    let sessions_dir = claude_sessions_dir()?;
    if !sessions_dir.is_dir() {
        return None;
    }

    let mut pid = std::process::id();
    for _ in 0..MAX_PROC_ANCESTOR_HOPS {
        let ppid = read_ppid_from_proc(pid)?;
        if ppid <= 1 || ppid == pid {
            break;
        }
        if let Some(session) = read_claude_session_file(&sessions_dir, ppid) {
            return Some(session);
        }
        pid = ppid;
    }
    None
}

#[cfg(not(target_os = "linux"))]
fn detect_claude_from_proc() -> Option<DetectedSession> {
    None
}

#[cfg(target_os = "linux")]
fn read_ppid_from_proc(pid: u32) -> Option<u32> {
    let content = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    parse_ppid_from_proc_stat(&content)
}

#[cfg(target_os = "linux")]
fn parse_ppid_from_proc_stat(stat: &str) -> Option<u32> {
    let after_comm = stat.rsplit_once(')')?.1;
    let mut fields = after_comm.split_whitespace();
    let _state = fields.next()?;
    fields.next()?.parse::<u32>().ok()
}

#[cfg(target_os = "linux")]
fn read_claude_session_file(sessions_dir: &Path, pid: u32) -> Option<DetectedSession> {
    let path = sessions_dir.join(format!("{pid}.json"));
    let content = fs::read_to_string(&path).ok()?;
    let json: Value = serde_json::from_str(&content).ok()?;

    let session_id = json
        .get("sessionId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let title = json
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let is_interactive = json
        .get("kind")
        .and_then(Value::as_str)
        .map(|k| k.trim() == "interactive");

    Some(DetectedSession {
        kind: Some(PeerKind::Claude),
        session_id,
        title,
        is_subagent: false,
        agy_verified_top_level: false,
        is_interactive,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::validate_peer_name;

    #[test]
    fn chunked_response_and_summary_truncation_and_subagent_parse_cleanly() {
        let long_summary = "é".repeat(95);
        let body = serde_json::json!({
            "metadata": { "parentConversationId": "parent-conv-99" },
            "annotations": { "title": "   " },
            "state": { "summary": long_summary }
        })
        .to_string();
        let body_bytes = body.as_bytes();
        let mid = body_bytes.len() / 2;
        let mut chunked = Vec::new();
        chunked.extend_from_slice(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
        chunked.extend_from_slice(format!("{:x}\r\n", mid).as_bytes());
        chunked.extend_from_slice(&body_bytes[..mid]);
        chunked.extend_from_slice(format!("\r\n{:x}\r\n", body_bytes.len() - mid).as_bytes());
        chunked.extend_from_slice(&body_bytes[mid..]);
        chunked.extend_from_slice(b"\r\n0\r\n\r\n");
        let info = parse_antigravity_http_response(&chunked).expect("parsed info");
        assert!(info.is_subagent);
        let title = info.title.expect("parsed title");
        assert_eq!(title.chars().count(), 80);
        assert!(title.ends_with('…'));
    }

    #[test]
    fn derive_peer_name_formats_and_sanitizes_valid_names() {
        let cases = [
            (
                PeerKind::Agy,
                "/home/milans/Development/agent-bus",
                Some("3d99fc29-277b"),
                "agy-agent-bus-3d99",
            ),
            (
                PeerKind::Claude,
                "/tmp/Personal__Finance!!",
                Some("816E-abcd"),
                "claude-personal-finance-816e",
            ),
            (
                PeerKind::Claude,
                "/tmp/personal-finance-dashboard-extra",
                Some("816e0000"),
                "claude-personal-finance-dashboa-816e",
            ),
            (PeerKind::Other, "/", None, "other-session"),
            (PeerKind::Agy, "/tmp/---", Some("----"), "agy-session"),
            (
                PeerKind::Agy,
                "/tmp/abcdefghijklmnopqrstuvw-xyz",
                Some("A1b2C3"),
                "agy-abcdefghijklmnopqrstuvw-a1b2",
            ),
        ];

        for (kind, cwd, sid, expected) in cases {
            let name = derive_peer_name(kind, cwd, sid);
            assert_eq!(name, expected);
            assert!(
                validate_peer_name(&name).is_ok(),
                "derived name must be valid: {name}"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn proc_stat_parses_ppid_when_comm_has_spaces_and_parens() {
        let stat = "4242 (weird (proc) name) S 1337 4242 1337 0 -1 4194304";
        assert_eq!(parse_ppid_from_proc_stat(stat), Some(1337));
    }
}
