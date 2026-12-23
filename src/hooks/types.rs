use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HookEvent {
    PreUpgrade, PostUpgrade, PreAdd, PostAdd, PreUpdate, PostUpdate,
    PreRemove, PostRemove, PrePrune, PostPrune, PreSync, PostSync, PreRaw, PostRaw,
}

impl HookEvent {
    pub fn parse(raw: &str) -> Option<Self> {
        Some(match raw.trim() {
            "pre_upgrade" => Self::PreUpgrade,
            "post_upgrade" => Self::PostUpgrade,
            "pre_add" => Self::PreAdd,
            "post_add" => Self::PostAdd,
            "pre_update" => Self::PreUpdate,
            "post_update" => Self::PostUpdate,
            "pre_remove" => Self::PreRemove,
            "post_remove" => Self::PostRemove,
            "pre_prune" => Self::PrePrune,
            "post_prune" => Self::PostPrune,
            "pre_sync" => Self::PreSync,
            "post_sync" => Self::PostSync,
            "pre_raw" => Self::PreRaw,
            "post_raw" => Self::PostRaw,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PreUpgrade => "pre_upgrade", Self::PostUpgrade => "post_upgrade",
            Self::PreAdd => "pre_add", Self::PostAdd => "post_add",
            Self::PreUpdate => "pre_update", Self::PostUpdate => "post_update",
            Self::PreRemove => "pre_remove", Self::PostRemove => "post_remove",
            Self::PrePrune => "pre_prune", Self::PostPrune => "post_prune",
            Self::PreSync => "pre_sync", Self::PostSync => "post_sync",
            Self::PreRaw => "pre_raw", Self::PostRaw => "post_raw",
        }
    }
    pub fn is_pre(self) -> bool {
        matches!(self, Self::PreUpgrade | Self::PreAdd | Self::PreUpdate | Self::PreRemove
            | Self::PrePrune | Self::PreSync | Self::PreRaw)
    }
    pub fn is_post(self) -> bool {
        !self.is_pre()
    }
    pub fn command_name(self) -> &'static str {
        match self {
            Self::PreUpgrade | Self::PostUpgrade => "upgrade",
            Self::PreAdd | Self::PostAdd => "add",
            Self::PreUpdate | Self::PostUpdate => "update",
            Self::PreRemove | Self::PostRemove => "remove",
            Self::PrePrune | Self::PostPrune => "prune",
            Self::PreSync | Self::PostSync => "sync",
            Self::PreRaw | Self::PostRaw => "raw",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HookMatchMode {
    #[default]
    Any,
    All,
    Always,
}

impl HookMatchMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "any" => Some(Self::Any),
            "all" => Some(Self::All),
            "always" => Some(Self::Always),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "any", Self::All => "all", Self::Always => "always",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookErrorPolicy {
    Warn,
    Abort,
}

impl HookErrorPolicy {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "warn" => Some(Self::Warn),
            "abort" => Some(Self::Abort),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Warn => "warn", Self::Abort => "abort",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookSpec {
    pub name: String,
    pub description: Option<String>,
    pub source: PathBuf,
    pub priority: bool,
    pub events: Vec<HookEvent>,
    pub packages: Vec<String>,
    pub watch_libs: Vec<String>,
    pub match_mode: HookMatchMode,
    pub on_error: Option<HookErrorPolicy>,
    pub run_on_failure: bool,
    pub enabled: bool,
}

impl HookSpec {
    pub fn effective_error_policy(&self, event: HookEvent) -> HookErrorPolicy {
        self.on_error.unwrap_or(if event.is_pre() {
            HookErrorPolicy::Abort
        } else {
            HookErrorPolicy::Warn
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageChange { pub name: String, pub version: String }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageVersionChange { pub name: String, pub old_version: String, pub new_version: String }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransactionDiff {
    pub installed: Vec<PackageChange>,
    pub upgraded: Vec<PackageVersionChange>,
    pub downgraded: Vec<PackageVersionChange>,
    pub removed: Vec<PackageChange>,
}

impl TransactionDiff {
    pub fn changed_names(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut names = Vec::new();
        let all = self
            .installed
            .iter()
            .map(|c| c.name.as_str())
            .chain(self.upgraded.iter().map(|c| c.name.as_str()))
            .chain(self.downgraded.iter().map(|c| c.name.as_str()))
            .chain(self.removed.iter().map(|c| c.name.as_str()));
        for name in all {
            if seen.insert(name) {
                names.push(name.to_string());
            }
        }
        names
    }

    pub fn has_changed(&self, pattern: &str) -> bool {
        self.has_installed(pattern)
            || self.has_upgraded(pattern)
            || self.has_downgraded(pattern)
            || self.has_removed(pattern)
    }

    pub fn has_upgraded(&self, pattern: &str) -> bool {
        self.upgraded.iter().any(|c| glob_match(pattern, &c.name))
    }

    pub fn has_installed(&self, pattern: &str) -> bool {
        self.installed.iter().any(|c| glob_match(pattern, &c.name))
    }

    pub fn has_removed(&self, pattern: &str) -> bool {
        self.removed.iter().any(|c| glob_match(pattern, &c.name))
    }

    pub fn has_downgraded(&self, pattern: &str) -> bool {
        self.downgraded.iter().any(|c| glob_match(pattern, &c.name))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenBinary { pub binary: PathBuf, pub missing: Vec<String> }

#[derive(Debug, Clone)]
pub struct HookRunContext {
    pub event: HookEvent,
    pub command: String,
    pub exit_code: Option<i32>,
    pub dry_run: bool,
    pub yes: bool,
    pub quiet: bool,
    pub sudo_cmd: String,
    pub args: Vec<String>,
    pub diff: TransactionDiff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookRunStatus { Ran, Skipped, Failed(String) }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookOutcome { pub name: String, pub status: HookRunStatus }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HookDispatchResult { pub outcomes: Vec<HookOutcome>, pub aborted: bool }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookLoadError { pub path: PathBuf, pub message: String }

/// Wildcard glob matcher supporting `*` (0+ chars) and `?` (single char).
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut star_ti = 0usize;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Expand leading `~` or `~/...` using `dirs::home_dir()`.
pub fn expand_tilde(path: &str) -> PathBuf {
    if path == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from(path));
    }
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(path)
}
