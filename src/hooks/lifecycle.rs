//! Transactional command lifecycle wrapper that dispatches Lua hooks.

use crate::cli::GlobalArgs;
use crate::config::AppConfig;
use crate::error::Result;
use crate::hooks::diff::PacmanLogSnapshot;
use crate::hooks::runtime::HookEngine;
use crate::hooks::types::{HookEvent, HookRunContext, TransactionDiff};
use crate::i18n::{catalog, format_msg};

/// Execute a transactional pako command wrapped with pre/post Lua hooks and pacman.log diffing.
pub fn run_with_hooks<F>(
    config: &AppConfig,
    global: &GlobalArgs,
    pre_event: HookEvent,
    post_event: HookEvent,
    args: Vec<String>,
    action: F,
) -> Result<i32>
where
    F: FnOnce() -> Result<i32>,
{
    if !config.hooks_enabled {
        return action();
    }
    let Some(paths) = HookEngine::discover_paths(config) else {
        return action();
    };
    let engine = HookEngine::load(&paths);
    for err in engine.load_errors() {
        let path = err.path.to_string_lossy();
        let message = format_msg(
            catalog().hook_load_error,
            &[("path", path.as_ref()), ("err", &err.message)],
        );
        eprintln!("{}{}", catalog().warn_prefix, message);
    }
    let mut ctx = HookRunContext {
        event: pre_event,
        command: pre_event.command_name().to_string(),
        exit_code: None,
        dry_run: global.dry_run,
        yes: global.yes,
        quiet: global.quiet,
        sudo_cmd: config.sudo.clone(),
        args,
        diff: TransactionDiff::default(),
    };
    let pre = engine.dispatch(&ctx);
    if pre.aborted {
        return Ok(1);
    }
    let snapshot = PacmanLogSnapshot::capture(&config.pacman_log);
    let code = action()?;
    ctx.event = post_event;
    ctx.command = post_event.command_name().to_string();
    ctx.exit_code = Some(code);
    ctx.diff = if global.dry_run {
        TransactionDiff::default()
    } else {
        snapshot.diff_since()
    };
    let post = engine.dispatch(&ctx);
    if post.aborted && code == 0 {
        Ok(1)
    } else {
        Ok(code)
    }
}
