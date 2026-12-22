//! Argument structs and enums for every `pako` subcommand.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

#[derive(Debug, Clone, Args)]
pub struct AddArgs {
    #[arg(required = true, num_args = 1..)]
    pub packages: Vec<OsString>,
    #[arg(short = 'D', long)]
    pub asdeps: bool,
    #[arg(short = 'E', long, conflicts_with = "asdeps")]
    pub asexplicit: bool,
    #[arg(long)]
    pub needed: bool,
    #[arg(long)]
    pub aur: bool,
    #[arg(long, conflicts_with = "aur")]
    pub repo: bool,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct RemoveArgs {
    #[arg(required = true, num_args = 1..)]
    pub packages: Vec<OsString>,
    #[arg(long, conflicts_with_all = ["purge", "cascade"])]
    pub no_deps: bool,
    /// Purge pacman `.pacsave` backup config files (does not touch user home configs).
    #[arg(long)]
    pub purge: bool,
    #[arg(long)]
    pub cascade: bool,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct SyncArgs {
    #[arg(short = 'f', long, conflicts_with = "files")]
    pub force: bool,
    #[arg(long, conflicts_with = "force")]
    pub files: bool,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct UpgradeArgs {
    #[arg(long)]
    pub refresh: bool,
    #[arg(long)]
    pub devel: bool,
    #[arg(long, conflicts_with = "repo")]
    pub aur: bool,
    #[arg(long, conflicts_with = "aur")]
    pub repo: bool,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

/// Upgrades specified packages; official repos run a full system upgrade
/// (`-Syu`) to prevent partial upgrades, while `--aur` upgrades specified AUR
/// packages only.
#[derive(Debug, Clone, Args)]
pub struct UpdateArgs {
    #[arg(required = true, num_args = 1..)]
    pub packages: Vec<OsString>,
    #[arg(long, conflicts_with = "aur")]
    pub refresh: bool,
    #[arg(long)]
    pub devel: bool,
    #[arg(long)]
    pub aur: bool,
    #[arg(long, conflicts_with = "aur")]
    pub repo: bool,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct SearchArgs {
    #[arg(required = true, num_args = 1..)]
    pub query: Vec<OsString>,
    #[arg(short = 'l', long, conflicts_with_all = ["aur", "repo"])]
    pub local: bool,
    #[arg(long)]
    pub aur: bool,
    #[arg(long, conflicts_with = "aur")]
    pub repo: bool,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct ListArgs {
    pub filter: Option<String>,
    #[arg(short = 'a', long, group = "mode")]
    pub all: bool,
    #[arg(short = 'd', long, group = "mode")]
    pub deps: bool,
    #[arg(long, visible_alias = "foreign", group = "mode")]
    pub aur: bool,
    #[arg(long, visible_alias = "repo", group = "mode")]
    pub native: bool,
    #[arg(long, group = "mode")]
    pub orphans: bool,
    #[arg(long, group = "mode")]
    pub outdated: bool,
}

#[derive(Debug, Clone, Args)]
pub struct OutdatedArgs {
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct InfoArgs {
    pub package: OsString,
    #[arg(long)]
    pub local: bool,
    #[arg(long, conflicts_with = "local")]
    pub remote: bool,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct GraphArgs {
    pub package: OsString,
    #[arg(short = 'r', long)]
    pub reverse: bool,
    #[arg(short = 'd', long)]
    pub depth: Option<u32>,
    #[arg(short = 'u', long)]
    pub unique: bool,
}

#[derive(Debug, Clone, Args)]
pub struct WhyArgs {
    pub package: OsString,
    #[arg(short = 'd', long)]
    pub depth: Option<u32>,
}

#[derive(Debug, Clone, Args)]
pub struct FilesArgs {
    pub package: OsString,
    #[arg(long)]
    pub remote: bool,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct WhichArgs {
    #[arg(value_hint = clap::ValueHint::AnyPath)]
    pub path: OsString,
    #[arg(long)]
    pub remote: bool,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct VerifyArgs {
    pub packages: Vec<OsString>,
    #[arg(short = 'k', long)]
    pub thorough: bool,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum HistoryAction {
    All,
    Installed,
    Upgraded,
    Removed,
}

impl std::fmt::Display for HistoryAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::All => "all",
            Self::Installed => "installed",
            Self::Upgraded => "upgraded",
            Self::Removed => "removed",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, Args)]
pub struct HistoryArgs {
    pub filter: Option<String>,
    #[arg(short = 'l', long, default_value_t = 30)]
    pub limit: usize,
    #[arg(long, value_enum, default_value_t = HistoryAction::All)]
    pub action: HistoryAction,
    #[arg(long, value_hint = clap::ValueHint::FilePath)]
    pub log_file: Option<PathBuf>,
}

#[derive(Debug, Clone, Args)]
pub struct PruneArgs {
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct StoreArgs {
    #[command(subcommand)]
    pub command: StoreCommand,
}

#[derive(Debug, Clone, Subcommand)]
pub enum StoreCommand {
    Prune(StorePruneArgs),
    Status,
}

#[derive(Debug, Clone, Args)]
pub struct StorePruneArgs {
    #[arg(long, conflicts_with = "keep")]
    pub all: bool,
    #[arg(long)]
    pub keep: Option<u32>,
    #[arg(last = true)]
    pub extra: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct RawArgs {
    #[arg(long)]
    pub sudo: bool,
    #[arg(long, conflicts_with = "sudo")]
    pub no_sudo: bool,
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
    pub args: Vec<OsString>,
}

#[derive(Debug, Clone, Args)]
pub struct CompletionArgs {
    #[arg(value_enum)]
    pub shell: clap_complete::Shell,
}

#[derive(Debug, Clone, Args)]
pub struct CompleteArgs {
    pub kind: String,
    pub prefix: Option<String>,
}
