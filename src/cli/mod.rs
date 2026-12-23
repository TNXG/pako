//! Command-line interface definitions for `pako`.

pub mod args;
pub mod hook_args;
pub use args::*;
pub use hook_args::*;

use clap::{Args, Parser, Subcommand};

/// A modern, intuitive CLI wrapper for paru, yay, and pacman on Arch Linux.
#[derive(Debug, Clone, Parser)]
#[command(
    name = "pako",
    version,
    about = "A modern, intuitive CLI wrapper for paru, yay, and pacman on Arch Linux"
)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalArgs,

    #[command(subcommand)]
    pub command: Commands,
}

/// Global flags accepted before or after any subcommand.
#[derive(Debug, Clone, Args)]
pub struct GlobalArgs {
    /// Package manager backend to use (auto, paru, yay, pacman).
    #[arg(long, global = true, env = "PAKO_BACKEND", value_name = "BACKEND")]
    pub backend: Option<String>,

    /// Interface language (auto, en, zh).
    #[arg(long, global = true, env = "PAKO_LANG", value_name = "LANG")]
    pub lang: Option<String>,

    /// Print commands without executing them.
    #[arg(short = 'n', long, global = true)]
    pub dry_run: bool,

    /// Suppress non-essential output.
    #[arg(short = 'q', long, global = true)]
    pub quiet: bool,

    /// Show extra detail, including underlying commands.
    #[arg(short = 'v', long, global = true)]
    pub verbose: bool,

    /// Assume yes for prompts.
    #[arg(short = 'y', long, global = true)]
    pub yes: bool,

    /// Skip running user Lua hooks for this invocation.
    #[arg(long, global = true)]
    pub no_hooks: bool,
}

/// Available `pako` subcommands.
#[derive(Debug, Clone, Subcommand)]
pub enum Commands {
    /// Install packages from repositories or the AUR.
    #[command(visible_aliases = ["a", "i", "install"])]
    Add(AddArgs),

    /// Remove installed packages.
    #[command(visible_aliases = ["rm", "un", "uninstall"])]
    Remove(RemoveArgs),

    /// Refresh package sync databases like `apt update`, or file databases with `--files`.
    Sync(SyncArgs),

    /// Perform a full rolling system upgrade (`-Syu`, no package arguments).
    #[command(visible_alias = "up")]
    Upgrade(UpgradeArgs),

    /// Upgrade specified packages (official repos run `-Syu` to prevent partial upgrades; `--aur` upgrades specified AUR packages only).
    Update(UpdateArgs),

    /// Search repositories and/or the AUR.
    #[command(visible_aliases = ["s", "find"])]
    Search(SearchArgs),

    /// List installed packages.
    #[command(visible_alias = "ls")]
    List(ListArgs),

    /// Show packages with available updates.
    #[command(visible_alias = "check")]
    Outdated(OutdatedArgs),

    /// Show details about a package.
    #[command(visible_aliases = ["show", "view"])]
    Info(InfoArgs),

    /// Display a package dependency graph.
    Graph(GraphArgs),

    /// Explain why a package is installed.
    Why(WhyArgs),

    /// List files owned by a package.
    Files(FilesArgs),

    /// Find which package owns a file.
    #[command(visible_alias = "owner")]
    Which(WhichArgs),

    /// Verify package file integrity.
    Verify(VerifyArgs),

    /// Show pacman transaction history.
    History(HistoryArgs),

    /// Remove orphaned packages.
    Prune(PruneArgs),

    /// Manage the package build cache.
    #[command(visible_alias = "cache")]
    Store(StoreArgs),

    /// Check environment health and backend availability.
    Doctor,

    /// Pass arguments directly to the underlying backend.
    Raw(RawArgs),

    /// Manage and run user Lua hooks.
    #[command(visible_alias = "hooks")]
    Hook(HookArgs),

    /// Generate shell completion scripts.
    Completion(CompletionArgs),

    #[command(name = "__complete", hide = true)]
    Complete(CompleteArgs),
}
