//! Application configuration loading, defaults, and override merging.

use std::path::PathBuf;

use crate::error::{PakoError, Result};

/// User-tunable `pako` configuration loaded from `~/.config/pako/config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub backend: String,
    pub backend_order: Vec<String>,
    pub sudo: String,
    pub show_command: bool,
    pub default_needed: bool,
    pub pacman_log: PathBuf,
    pub lang: String,
    pub state_file: Option<PathBuf>,
    pub hooks_enabled: bool,
    pub hooks_file: Option<PathBuf>,
    pub hooks_dir: Option<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            backend: "auto".to_string(),
            backend_order: vec!["paru".into(), "yay".into(), "pacman".into()],
            sudo: "sudo".to_string(),
            show_command: true,
            default_needed: false,
            pacman_log: PathBuf::from("/var/log/pacman.log"),
            lang: "auto".to_string(),
            state_file: None,
            hooks_enabled: true,
            hooks_file: None,
            hooks_dir: None,
        }
    }
}

impl AppConfig {
    /// Path to the user configuration file, if a config directory is available.
    pub fn default_config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("pako").join("config.toml"))
    }

    /// Path to the persisted sync/upgrade state file.
    pub fn resolved_state_path(&self) -> Option<PathBuf> {
        self.state_file
            .clone()
            .or_else(crate::state::SyncState::default_path)
    }

    /// Path to the priority Lua hooks file, resolving the default when unset.
    pub fn resolved_hooks_file(&self) -> Option<PathBuf> {
        self.hooks_file.clone().or_else(|| {
            dirs::config_dir().map(|d| d.join("pako").join("hooks.lua"))
        })
    }

    /// Path to the Lua hooks directory, resolving the default when unset.
    pub fn resolved_hooks_dir(&self) -> Option<PathBuf> {
        self.hooks_dir.clone().or_else(|| {
            dirs::config_dir().map(|d| d.join("pako").join("hooks"))
        })
    }

    /// Merge hook-related environment variables and CLI overrides.
    pub fn merge_hook_overrides(mut self, cli_no_hooks: bool) -> Self {
        if let Ok(value) = std::env::var("PAKO_HOOKS_FILE") {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                self.hooks_file = Some(PathBuf::from(trimmed));
            }
        }
        if let Ok(value) = std::env::var("PAKO_HOOKS_DIR") {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                self.hooks_dir = Some(PathBuf::from(trimmed));
            }
        }
        if let Ok(value) = std::env::var("PAKO_NO_HOOKS") {
            let lowered = value.trim().to_ascii_lowercase();
            if matches!(lowered.as_str(), "1" | "true" | "yes") {
                self.hooks_enabled = false;
            }
        }
        if cli_no_hooks {
            self.hooks_enabled = false;
        }
        self
    }

    /// Load configuration from the default path, falling back to defaults when absent.
    pub fn load() -> Result<Self> {
        match Self::default_config_path() {
            Some(path) if path.exists() => Self::load_from(&path),
            _ => Ok(Self::default()),
        }
    }

    /// Load and deserialize configuration from an explicit file path.
    pub fn load_from(path: &std::path::Path) -> Result<Self> {
        let path_str = path.display().to_string();
        let contents = std::fs::read_to_string(path).map_err(|source| PakoError::ConfigLoad {
            path: path_str.clone(),
            source,
        })?;
        toml::from_str(&contents).map_err(|source| PakoError::ConfigParse {
            path: path_str,
            source,
        })
    }

    /// Apply environment variables and CLI overrides.
    ///
    /// Precedence is CLI > ENV > Config > Default. Empty or whitespace-only
    /// values are ignored.
    pub fn merge_overrides(
        mut self,
        cli_backend: Option<&str>,
        quiet: bool,
    ) -> Self {
        if let Ok(value) = std::env::var("PAKO_BACKEND") {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                self.backend = trimmed.to_string();
            }
        }
        if let Ok(value) = std::env::var("PAKO_SUDO") {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                self.sudo = trimmed.to_string();
            }
        }
        if let Some(value) = cli_backend {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                self.backend = trimmed.to_string();
            }
        }
        if quiet {
            self.show_command = false;
        }
        self
    }

    /// Merge the interface language override (CLI > PAKO_LANG > config).
    pub fn merge_lang(mut self, cli_lang: Option<&str>) -> Self {
        if let Ok(value) = std::env::var("PAKO_LANG") {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                self.lang = trimmed.to_string();
            }
        }
        if let Some(value) = cli_lang {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                self.lang = trimmed.to_string();
            }
        }
        self
    }
}
