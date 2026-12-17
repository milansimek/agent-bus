use crate::bus::{create_dir_secure, non_empty_env, write_json_atomic};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteEndpoint {
    pub server: String,
    pub token: Option<String>,
}

pub fn resolve_config_path() -> Result<PathBuf, String> {
    if let Some(path) = non_empty_env("AGENT_BUS_CONFIG") {
        return Ok(PathBuf::from(path));
    }
    #[cfg(windows)]
    {
        if let Some(appdata) = non_empty_env("APPDATA") {
            return Ok(PathBuf::from(appdata).join("agent-bus").join("config.json"));
        }
        if let Some(home) = non_empty_env("USERPROFILE").or_else(|| non_empty_env("HOME")) {
            return Ok(PathBuf::from(home)
                .join(".config")
                .join("agent-bus")
                .join("config.json"));
        }
        Err("cannot determine config path: set AGENT_BUS_CONFIG, APPDATA, or USERPROFILE"
            .to_string())
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = non_empty_env("XDG_CONFIG_HOME") {
            return Ok(PathBuf::from(xdg).join("agent-bus").join("config.json"));
        }
        if let Some(home) = non_empty_env("HOME") {
            return Ok(PathBuf::from(home)
                .join(".config")
                .join("agent-bus")
                .join("config.json"));
        }
        Err("cannot determine config path: set AGENT_BUS_CONFIG, XDG_CONFIG_HOME, or HOME"
            .to_string())
    }
}

pub fn normalize_server_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("server URL cannot be empty".to_string());
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or_else(|| {
            format!("invalid server URL '{raw}': must start with http:// or https://")
        })?;
    if rest.is_empty() || rest.starts_with('/') {
        return Err(format!("invalid server URL '{raw}': missing host"));
    }
    Ok(trimmed.to_string())
}

pub fn load_config_at(path: &Path) -> Result<ClientConfig, String> {
    match fs::read_to_string(path) {
        Ok(content) => serde_json::from_str(&content)
            .map_err(|e| format!("failed to parse config {}: {e}", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(ClientConfig::default()),
        Err(e) => Err(format!("failed to read config {}: {e}", path.display())),
    }
}

pub fn load_config() -> Result<(PathBuf, ClientConfig), String> {
    let path = resolve_config_path()?;
    let cfg = load_config_at(&path)?;
    Ok((path, cfg))
}

pub fn save_config(cfg: &ClientConfig) -> Result<PathBuf, String> {
    let path = resolve_config_path()?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        create_dir_secure(parent)?;
    }
    write_json_atomic(&path, cfg)?;
    Ok(path)
}

pub fn clear_config() -> Result<(PathBuf, bool), String> {
    let path = resolve_config_path()?;
    let removed = match fs::remove_file(&path) {
        Ok(()) => true,
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(format!("failed to remove config {}: {e}", path.display())),
    };
    Ok((path, removed))
}

fn non_empty_trimmed(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn load_optional_config() -> Result<ClientConfig, String> {
    match resolve_config_path() {
        Ok(path) => load_config_at(&path),
        Err(_) => Ok(ClientConfig::default()),
    }
}

pub fn resolve_endpoint(
    cli_server: Option<&str>,
    cli_token: Option<&str>,
) -> Result<Option<RemoteEndpoint>, String> {
    let mut loaded_cfg: Option<ClientConfig> = None;

    let server_raw = if let Some(s) = non_empty_trimmed(cli_server) {
        Some(s)
    } else if let Some(s) = non_empty_env("AGENT_BUS_SERVER") {
        let trimmed = s.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    } else {
        let cfg = load_optional_config()?;
        let srv = cfg.server.clone();
        loaded_cfg = Some(cfg);
        srv
    };

    let Some(raw_server) = server_raw else {
        return Ok(None);
    };

    if raw_server.eq_ignore_ascii_case("local") {
        return Ok(None);
    }

    let server = normalize_server_url(&raw_server)?;

    let token = if let Some(t) = non_empty_trimmed(cli_token) {
        Some(t)
    } else if let Some(t) = non_empty_env("AGENT_BUS_TOKEN") {
        non_empty_trimmed(Some(&t))
    } else {
        let cfg = match loaded_cfg {
            Some(c) => c,
            None => load_optional_config()?,
        };
        non_empty_trimmed(cfg.token.as_deref())
    };

    Ok(Some(RemoteEndpoint { server, token }))
}
