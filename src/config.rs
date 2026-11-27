use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct FileConfig {
    pub bind: Option<String>,
    pub proxy_key: Option<String>,
    pub ui_token: Option<String>,
    pub codex_cooldown_secs: Option<u64>,
    pub copilot_cooldown_secs: Option<u64>,
    pub claude_cooldown_secs: Option<u64>,
    pub claude_cooldown_ms: Option<u64>,
    pub copilot_cooldown_ms: Option<u64>,
    pub codex_cooldown_ms: Option<u64>,
    auto_codex_resets: Option<FileAutoCodexResets>,
    pub stats_retention_days: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: String,
    pub proxy_key: Option<String>,
    pub ui_token: Option<String>,
    pub codex_cooldown_ms: i64,
    pub auto_codex_resets: AutoCodexResets,
    pub copilot_cooldown_ms: i64,
    pub claude_cooldown_ms: i64,
    pub stats_retention_days: i64,
    pub data_dir: PathBuf,
    #[allow(dead_code)]
    pub config_dir: PathBuf,
}

pub const DEFAULT_COOLDOWN_MS: i64 = 30 * 60 * 1000;
pub const SYSTEM_MONITOR_SOCKET: &str = "/run/underclass/monitor.sock";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AutoCodexResets {
    #[default]
    Manual,
    Any,
    FiveHour,
    Weekly,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum FileAutoCodexResets {
    Flag(bool),
    Policy(String),
}

/// @cc [owner:edwrdc,label:config] codex-reset-policy-opt-in
/// An explicit environment value MUST override the file. Missing or unrecognized policy values
/// MUST leave automatic redemption off. Legacy booleans MUST map false to manual and true to any.
fn auto_codex_reset_policy(
    env: Option<&str>,
    file: Option<FileAutoCodexResets>,
) -> AutoCodexResets {
    use AutoCodexResets::*;
    let name = match (env, file.as_ref()) {
        (Some(name), _) => name,
        (None, Some(FileAutoCodexResets::Policy(name))) => name.as_str(),
        (None, Some(FileAutoCodexResets::Flag(true))) => return Any,
        _ => return Manual,
    };
    match name {
        "manual" | "false" => Manual,
        "any" | "true" => Any,
        "5h" => FiveHour,
        "weekly" => Weekly,
        _ => {
            eprintln!("warning: invalid auto_codex_resets policy; automatic redemption is off");
            Manual
        }
    }
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn default_data_dir() -> PathBuf {
    home_dir().join(".local/share/underclass")
}

pub fn default_config_dir() -> PathBuf {
    home_dir().join(".config/underclass")
}

impl Config {
    pub fn load() -> Self {
        let config_dir = std::env::var_os("UNDERCLASS_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(default_config_dir);
        let data_dir = std::env::var_os("UNDERCLASS_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(default_data_dir);

        let mut file_cfg = FileConfig::default();
        let config_path = config_dir.join("config.toml");
        if let Ok(text) = std::fs::read_to_string(&config_path) {
            if let Ok(parsed) = toml::from_str::<FileConfig>(&text) {
                file_cfg = parsed;
            } else {
                eprintln!(
                    "warning: could not parse {}, using defaults",
                    config_path.display()
                );
            }
        }

        let bind = std::env::var("UNDERCLASS_BIND")
            .ok()
            .or(file_cfg.bind)
            .unwrap_or_else(|| "127.0.0.1:8080".to_string());
        let proxy_key = std::env::var("UNDERCLASS_PROXY_KEY")
            .ok()
            .or(file_cfg.proxy_key);
        let ui_token = std::env::var("UNDERCLASS_UI_TOKEN")
            .ok()
            .or(file_cfg.ui_token);
        let codex_cooldown_ms = file_cfg
            .codex_cooldown_ms
            .or(file_cfg.codex_cooldown_secs.map(|s| s * 1000))
            .unwrap_or(DEFAULT_COOLDOWN_MS as u64) as i64;
        let copilot_cooldown_ms = file_cfg
            .copilot_cooldown_ms
            .or(file_cfg.copilot_cooldown_secs.map(|s| s * 1000))
            .unwrap_or(DEFAULT_COOLDOWN_MS as u64) as i64;
        let claude_cooldown_ms = file_cfg
            .claude_cooldown_ms
            .or(file_cfg.claude_cooldown_secs.map(|s| s * 1000))
            .unwrap_or(DEFAULT_COOLDOWN_MS as u64) as i64;

        let reset_env = std::env::var_os("UNDERCLASS_AUTO_CODEX_RESETS");
        let auto_codex_resets = auto_codex_reset_policy(
            reset_env
                .as_deref()
                .map(|value| value.to_str().unwrap_or("")),
            file_cfg.auto_codex_resets,
        );

        let stats_retention_days = std::env::var("UNDERCLASS_STATS_RETENTION_DAYS")
            .ok()
            .and_then(|value| value.parse::<i64>().ok())
            .or(file_cfg.stats_retention_days)
            .unwrap_or(crate::stats::DEFAULT_RETENTION_DAYS)
            .max(1);

        Self {
            bind,
            proxy_key,
            ui_token,
            codex_cooldown_ms,
            auto_codex_resets,
            copilot_cooldown_ms,
            claude_cooldown_ms,
            stats_retention_days,
            data_dir,
            config_dir,
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("pool.db")
    }

    /// @cc [owner:ghuntley,label:cli] monitor-socket-location
    /// The server MUST honor a nonempty `UNDERCLASS_MONITOR_SOCKET` and otherwise place its local
    /// monitor socket beside the SQLite database.
    pub fn monitor_socket_path(&self) -> PathBuf {
        std::env::var_os("UNDERCLASS_MONITOR_SOCKET")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.data_dir.join("monitor.sock"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_reset_policy_defaults_to_manual_and_env_takes_precedence() {
        use AutoCodexResets::*;
        let policy = |env, toml| {
            let file: FileConfig = toml::from_str(toml).unwrap();
            auto_codex_reset_policy(env, file.auto_codex_resets)
        };
        assert_eq!(policy(None, ""), Manual);
        assert_eq!(policy(None, "auto_codex_resets = true"), Any);
        assert_eq!(policy(None, "auto_codex_resets = false"), Manual);
        assert_eq!(policy(None, "auto_codex_resets = 'weekly'"), Weekly);
        assert_eq!(policy(Some("5h"), "auto_codex_resets = false"), FiveHour);
        assert_eq!(
            policy(Some("false"), "auto_codex_resets = 'weekly'"),
            Manual
        );
        assert_eq!(policy(Some("typo"), "auto_codex_resets = true"), Manual);
    }
}
