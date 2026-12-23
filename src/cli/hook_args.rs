//! CLI arguments for the `hook` subcommand family.

use clap::{Args, Subcommand};

/// Arguments for `pako hook`.
#[derive(Debug, Clone, Args)]
pub struct HookArgs {
    #[command(subcommand)]
    pub command: HookCommand,
}

/// Available `pako hook` subcommands.
#[derive(Debug, Clone, Subcommand)]
pub enum HookCommand {
    /// List loaded Lua hooks and their triggers.
    List,
    /// Scan watch_libs across hooks for missing shared libraries.
    Check(HookCheckArgs),
    /// Manually run a hook by name.
    Run(HookRunArgs),
    /// Create a starter ~/.config/pako/hooks.lua file.
    Init(HookInitArgs),
}

/// Arguments for `pako hook check`.
#[derive(Debug, Clone, Args)]
pub struct HookCheckArgs {
    /// Optional hook name to check (checks all hooks if omitted).
    pub name: Option<String>,
}

/// Arguments for `pako hook run`.
#[derive(Debug, Clone, Args)]
pub struct HookRunArgs {
    /// Registered hook name to execute.
    pub name: String,
    /// Event name to simulate (default: post_upgrade).
    #[arg(long, default_value = "post_upgrade")]
    pub event: String,
}

/// Arguments for `pako hook init`.
#[derive(Debug, Clone, Args)]
pub struct HookInitArgs {
    /// Overwrite existing hooks.lua if it already exists.
    #[arg(short = 'f', long)]
    pub force: bool,
}
