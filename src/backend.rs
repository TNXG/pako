//! Backend discovery and capability descriptions for paru, yay, and pacman.

use std::path::PathBuf;

use crate::error::{PakoError, Result};

/// Supported package manager backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackendKind {
    Paru,
    Yay,
    Pacman,
}

impl BackendKind {
    /// Executable name for this backend.
    pub fn binary_name(self) -> &'static str {
        match self {
            BackendKind::Paru => "paru",
            BackendKind::Yay => "yay",
            BackendKind::Pacman => "pacman",
        }
    }

    /// Parse a backend name (trimmed, case-insensitive).
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "paru" => Some(BackendKind::Paru),
            "yay" => Some(BackendKind::Yay),
            "pacman" => Some(BackendKind::Pacman),
            _ => None,
        }
    }

    /// Feature capabilities exposed by this backend.
    pub fn capabilities(self) -> BackendCapabilities {
        match self {
            BackendKind::Paru | BackendKind::Yay => BackendCapabilities {
                manages_own_privilege: true,
                supports_aur_filter: true,
                supports_repo_filter: true,
                supports_devel_upgrade: true,
                supports_stats_flag: true,
            },
            BackendKind::Pacman => BackendCapabilities {
                manages_own_privilege: false,
                supports_aur_filter: false,
                supports_repo_filter: false,
                supports_devel_upgrade: false,
                supports_stats_flag: false,
            },
        }
    }
}

impl std::fmt::Display for BackendKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.binary_name())
    }
}

/// Capability flags describing what a backend can do natively.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendCapabilities {
    pub manages_own_privilege: bool,
    pub supports_aur_filter: bool,
    pub supports_repo_filter: bool,
    pub supports_devel_upgrade: bool,
    pub supports_stats_flag: bool,
}

/// A resolved backend kind paired with the path to its executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backend {
    pub kind: BackendKind,
    pub path: PathBuf,
}

impl Backend {
    /// Construct a backend from an explicit kind and executable path.
    pub fn new(kind: BackendKind, path: PathBuf) -> Self {
        Self { kind, path }
    }

    /// Capabilities for this backend.
    pub fn capabilities(&self) -> BackendCapabilities {
        self.kind.capabilities()
    }

    /// Detect a backend from a selector (`auto` or a specific name) and search order.
    pub fn detect(selector: &str, order: &[String]) -> Result<Self> {
        let trimmed = selector.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
            let default_order = ["paru", "yay", "pacman"];
            let candidates: Vec<&str> = if order.is_empty() {
                default_order.to_vec()
            } else {
                order.iter().map(String::as_str).collect()
            };

            let mut searched = Vec::new();
            for name in candidates {
                let kind = BackendKind::from_name(name)
                    .ok_or_else(|| PakoError::InvalidBackend(name.to_string()))?;
                let binary = kind.binary_name();
                searched.push(binary);
                if let Some(path) = Self::check_tool(binary) {
                    return Ok(Self::new(kind, path));
                }
            }

            return Err(PakoError::NoBackendFound {
                searched: searched.join(", "),
            });
        }

        let kind = BackendKind::from_name(trimmed)
            .ok_or_else(|| PakoError::InvalidBackend(selector.to_string()))?;
        match Self::check_tool(kind.binary_name()) {
            Some(path) => Ok(Self::new(kind, path)),
            None => Err(PakoError::BackendNotFound {
                backend: kind.binary_name().to_string(),
            }),
        }
    }

    /// Locate an executable on `PATH`.
    pub fn check_tool(name: &str) -> Option<PathBuf> {
        which::which(name).ok()
    }
}
