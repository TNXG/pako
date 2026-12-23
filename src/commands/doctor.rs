//! Environment and backend diagnostics (`pako doctor`).

use std::ffi::OsString;
use std::path::Path;

use owo_colors::{OwoColorize, Stream, Style};

use crate::backend::Backend;
use crate::commands::outdated::{classify_outdated, OutdatedStatus};
use crate::commands::prune::parse_orphans;
use crate::config::AppConfig;
use crate::error::Result;
use crate::executor::Executor;
use crate::hooks::{check_libs, HookEngine};
use crate::i18n::{catalog, current, format_msg};
use crate::planner::{ExecutionPlan, Privilege};
use crate::state::SyncState;

const LOCK_FILE: &str = "/var/lib/pacman/db.lck";

fn tag_ok() -> String {
    catalog()
        .doctor_tag_ok
        .if_supports_color(Stream::Stdout, |t| t.style(Style::new().green().bold()))
        .to_string()
}

fn tag_warn() -> String {
    catalog()
        .doctor_tag_warn
        .if_supports_color(Stream::Stdout, |t| t.style(Style::new().yellow().bold()))
        .to_string()
}

fn heading(title: &str) {
    println!(
        "\n{}",
        title.if_supports_color(Stream::Stdout, |t| t.style(Style::new().cyan().bold().underline()))
    );
}

fn line(label: &str, value: impl std::fmt::Display) {
    println!(
        "  {}{}",
        format!("{label}{}", catalog().colon_sep)
            .if_supports_color(Stream::Stdout, |t| t.bold()),
        value
    );
}

/// Print a colored diagnostic report and return success.
pub fn run(executor: &Executor, config: &AppConfig) -> Result<i32> {
    println!(
        "{}",
        catalog()
            .doctor_title
            .if_supports_color(Stream::Stdout, |t| t.style(Style::new().green().bold()))
    );

    heading(catalog().doctor_sec_env);
    line(
        catalog().doctor_label_backend,
        format!("{} ({})", executor.backend.kind, executor.backend.path.display()),
    );
    line(catalog().doctor_label_binary, executor.backend.path.display());
    line(catalog().doctor_label_sudo, &config.sudo);
    line(catalog().doctor_label_lang, current().code());

    match AppConfig::default_config_path() {
        Some(path) => {
            let status = if path.exists() {
                catalog().doctor_config_found
            } else {
                catalog().doctor_config_missing
            };
            line(catalog().doctor_label_config, format!("{} — {}", path.display(), status));
        }
        None => line(
            catalog().doctor_label_config,
            catalog().doctor_config_unavail,
        ),
    }

    heading(catalog().doctor_sec_lock);
    if Path::new(LOCK_FILE).exists() {
        println!(
            "  {} {}",
            tag_warn(),
            format_msg(catalog().doctor_lock_present, &[("path", LOCK_FILE)])
        );
    } else {
        println!(
            "  {} {}",
            tag_ok(),
            format_msg(catalog().doctor_lock_ok, &[("path", LOCK_FILE)])
        );
    }

    heading(catalog().doctor_sec_sync);
    let sync_state = config
        .resolved_state_path()
        .as_deref()
        .map(SyncState::load_from)
        .unwrap_or_default();
    if sync_state.sync_pending_upgrade {
        println!("  {} {}", tag_warn(), catalog().doctor_sync_dirty);
    } else {
        println!("  {} {}", tag_ok(), catalog().doctor_sync_clean);
    }

    heading(catalog().doctor_sec_packages);
    report_orphans(executor);
    report_outdated(executor);

    heading(catalog().doctor_sec_tools);
    for tool in ["pactree", "paccache"] {
        match Backend::check_tool(tool) {
            Some(path) => line(tool, format!("{} ({})", tag_ok(), path.display())),
            None => line(
                tool,
                format!("{} {}", tag_warn(), catalog().doctor_tool_missing),
            ),
        }
    }

    heading(catalog().doctor_sec_hooks);
    report_hooks(config);

    Ok(0)
}

fn report_hooks(config: &AppConfig) {
    let cat = catalog();
    let paths = if config.hooks_enabled {
        HookEngine::discover_paths(config)
    } else {
        None
    };
    let Some(paths) = paths else {
        line(cat.doctor_label_hooks, format!("{} {}", tag_warn(), cat.doctor_hooks_disabled));
        return;
    };
    let engine = HookEngine::load(&paths);
    line(cat.hook_label_priority_file, paths.priority_file.display());
    line(cat.hook_label_dir, paths.hooks_dir.display());
    let count = engine.specs().len().to_string();
    line(cat.doctor_label_hooks, format_msg(cat.doctor_hooks_loaded, &[("count", &count)]));
    for err in engine.load_errors() {
        let path = err.path.display().to_string();
        println!("  {} {}", tag_warn(), format_msg(cat.hook_load_error, &[("path", &path), ("err", &err.message)]));
    }
    let mut libs: Vec<String> = Vec::new();
    for spec in engine.specs().iter().filter(|s| s.enabled) {
        for lib in &spec.watch_libs {
            if !libs.contains(lib) {
                libs.push(lib.clone());
            }
        }
    }
    if libs.is_empty() {
        return;
    }
    let broken = check_libs(&libs);
    if broken.is_empty() {
        let count = libs.len().to_string();
        println!("  {} {}", tag_ok(), format_msg(cat.doctor_hooks_libs_ok, &[("count", &count)]));
        return;
    }
    for item in broken {
        let binary = item.binary.display().to_string();
        let missing = item.missing.join(", ");
        println!(
            "  {} {}",
            tag_warn(),
            format_msg(
                cat.doctor_hooks_libs_broken,
                &[("binary", &binary), ("missing", &missing)]
            )
        );
    }
}

fn report_orphans(executor: &Executor) {
    let plan = ExecutionPlan::new(
        executor.backend.path.clone(),
        vec![OsString::from("-Qdtq")],
        Privilege::None,
    );
    match executor.capture_plan(&plan) {
        Ok(output) if output.exit_code == 0 => {
            let count = parse_orphans(&output.stdout).len();
            line(catalog().doctor_label_orphans, count);
        }
        Ok(output) => {
            let detail = output.stderr.trim();
            let suffix = if detail.is_empty() {
                String::new()
            } else {
                format!("{}{detail}", catalog().colon_sep)
            };
            line(
                catalog().doctor_label_orphans,
                format!(
                    "{} {}{suffix}",
                    tag_warn(),
                    format_msg(
                        catalog().doctor_query_failed,
                        &[("code", &output.exit_code.to_string())],
                    )
                ),
            );
        }
        Err(err) => {
            let err = err.to_string();
            line(
                catalog().doctor_label_orphans,
                format!(
                    "{} {}",
                    tag_warn(),
                    format_msg(catalog().doctor_unavailable, &[("err", &err)])
                ),
            );
        }
    }
}

fn report_outdated(executor: &Executor) {
    let plan = ExecutionPlan::new(
        executor.backend.path.clone(),
        vec![OsString::from("-Qu")],
        Privilege::None,
    );
    let output = match executor.capture_plan(&plan) {
        Ok(output) => output,
        Err(err) => {
            let err = err.to_string();
            line(
                catalog().doctor_label_outdated,
                format!(
                    "{} {}",
                    tag_warn(),
                    format_msg(catalog().doctor_unavailable, &[("err", &err)])
                ),
            );
            return;
        }
    };

    match classify_outdated(&output) {
        OutdatedStatus::UpToDate => line(
            catalog().doctor_label_outdated,
            format!("{} {}", tag_ok(), catalog().doctor_up_to_date),
        ),
        OutdatedStatus::UpdatesAvailable(list) => {
            let count = list.lines().filter(|l| !l.trim().is_empty()).count();
            let count = count.to_string();
            line(
                catalog().doctor_label_outdated,
                format_msg(catalog().doctor_updates_avail, &[("count", &count)]),
            );
        }
        OutdatedStatus::Error { code, stderr } => {
            let detail = stderr.trim();
            let suffix = if detail.is_empty() {
                String::new()
            } else {
                format!("{}{detail}", catalog().colon_sep)
            };
            let code = code.to_string();
            line(
                catalog().doctor_label_outdated,
                format!(
                    "{} {}{suffix}",
                    tag_warn(),
                    format_msg(catalog().doctor_query_failed, &[("code", &code)])
                ),
            );
        }
    }
}
