//! Persistent sync/upgrade state and the partial-upgrade safety guardrail.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use owo_colors::{OwoColorize, Stream, Style};

use crate::cli::Commands;
use crate::error::{PakoError, Result};
use crate::i18n::catalog;

/// State persisted between `pako` invocations in `state.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SyncState {
    pub sync_pending_upgrade: bool,
    pub last_sync_unix: Option<u64>,
    pub last_upgrade_unix: Option<u64>,
}

impl SyncState {
    /// Default state file location under the user's state or local data directory.
    pub fn default_path() -> Option<PathBuf> {
        dirs::state_dir()
            .or_else(dirs::data_local_dir)
            .map(|dir| dir.join("pako").join("state.toml"))
    }

    /// Load state from `path`, returning defaults when missing or unreadable.
    pub fn load_from(path: &Path) -> Self {
        let Ok(contents) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        toml::from_str(&contents).unwrap_or_default()
    }

    /// Create parent directories and persist state as TOML.
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let contents = toml::to_string(self)
            .map_err(|err| PakoError::StateSerialize(err.to_string()))?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    /// Record that a main database sync completed without an upgrade.
    pub fn mark_synced(&mut self, now_unix: u64) {
        self.sync_pending_upgrade = true;
        self.last_sync_unix = Some(now_unix);
    }

    /// Record that a full system upgrade completed, clearing the guard.
    pub fn mark_upgraded(&mut self, now_unix: u64) {
        self.sync_pending_upgrade = false;
        self.last_upgrade_unix = Some(now_unix);
    }
}

/// Current wall-clock time in seconds since the Unix epoch.
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|dur| dur.as_secs())
        .unwrap_or(0)
}

/// Write the warning and confirmation prompt to `out`, then read one answer line.
///
/// Accepts only `y` or `yes` (ASCII case-insensitive, trimmed); everything
/// else — including empty input, `n`, and EOF — is treated as a refusal.
pub fn prompt_confirm<R: BufRead, W: Write>(
    input: &mut R,
    out: &mut W,
) -> std::io::Result<bool> {
    let cat = catalog();
    let warn = cat
        .warn_prefix
        .if_supports_color(Stream::Stderr, |t| t.style(Style::new().yellow().bold()));
    let detail = cat
        .guard_dirty_warn
        .if_supports_color(Stream::Stderr, |t| t.style(Style::new().yellow().bold()));
    writeln!(out, "{warn}{detail}")?;
    writeln!(out, "{}", cat.guard_confirm_prompt)?;
    out.flush()?;

    let mut line = String::new();
    input.read_line(&mut line)?;
    let answer = line.trim();
    Ok(answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes"))
}

/// Guard remote operations while a `sync` is pending an `upgrade`.
///
/// `-y/--yes` never bypasses this confirmation. In dry-run mode the warning is
/// printed and the operation is allowed to proceed for planning purposes.
pub fn guard_remote_operation(state: &SyncState, dry_run: bool) -> Result<bool> {
    if !state.sync_pending_upgrade {
        return Ok(true);
    }

    let cat = catalog();
    if dry_run {
        let warn = cat
            .warn_prefix
            .if_supports_color(Stream::Stderr, |t| t.style(Style::new().yellow().bold()));
        let detail = cat
            .guard_dirty_warn
            .if_supports_color(Stream::Stderr, |t| t.style(Style::new().yellow().bold()));
        let note = cat
            .guard_dry_run_note
            .if_supports_color(Stream::Stderr, |t| t.style(Style::new().yellow()));
        eprintln!("{warn}{detail}");
        eprintln!("{note}");
        return Ok(true);
    }

    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let stderr = std::io::stderr();
    let mut out = stderr.lock();
    if prompt_confirm(&mut input, &mut out)? {
        return Ok(true);
    }

    let aborted = cat
        .guard_aborted
        .if_supports_color(Stream::Stderr, |t| t.style(Style::new().red().bold()));
    eprintln!("{aborted}");
    Ok(false)
}

/// Whether a subcommand is a remote operation that may hit a stale sync DB.
pub fn command_requires_remote_guard(cmd: &Commands) -> bool {
    match cmd {
        Commands::Add(_) => true,
        Commands::Update(args) => args.aur,
        Commands::Search(args) => !args.local,
        Commands::Info(args) => !args.local,
        Commands::Files(args) => args.remote,
        Commands::Which(args) => args.remote,
        Commands::Raw(args) => crate::planner::raw::is_raw_remote_non_upgrade(&args.args),
        Commands::Upgrade(_)
        | Commands::Sync(_)
        | Commands::Remove(_)
        | Commands::List(_)
        | Commands::Outdated(_)
        | Commands::Graph(_)
        | Commands::Why(_)
        | Commands::Verify(_)
        | Commands::History(_)
        | Commands::Prune(_)
        | Commands::Store(_)
        | Commands::Doctor
        | Commands::Hook(_)
        | Commands::Completion(_)
        | Commands::Complete(_) => false,
    }
}
