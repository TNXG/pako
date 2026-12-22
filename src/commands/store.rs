//! Package cache inspection and cleanup (`pako store`).

use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::Path;

use owo_colors::{OwoColorize, Stream, Style};

use crate::backend::Backend;
use crate::cli::{StoreArgs, StoreCommand};
use crate::error::{PakoError, Result};
use crate::executor::Executor;
use crate::i18n::{catalog, format_msg};
use crate::planner::{ExecutionPlan, Privilege};

const CACHE_DIR: &str = "/var/cache/pacman/pkg";

/// Format a byte count using binary units (`B`, `KiB`, `MiB`, `GiB`, `TiB`).
pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let units = ["KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64 / 1024.0;
    let mut idx = 0usize;
    while value >= 1024.0 && idx + 1 < units.len() {
        value /= 1024.0;
        idx += 1;
    }
    format!("{:.2} {}", value, units[idx])
}

/// Dispatch `pako store prune` and `pako store status`.
pub fn run(args: &StoreArgs, executor: &Executor, yes: bool) -> Result<i32> {
    match &args.command {
        StoreCommand::Prune(prune_args) => {
            if let Some(keep) = prune_args.keep {
                let paccache = Backend::check_tool("paccache").ok_or_else(|| {
                    PakoError::MissingTool {
                        tool: "paccache".to_string(),
                        hint: catalog().hint_paccache.to_string(),
                    }
                })?;
                let mut cmd_args = vec![OsString::from(format!("-rk{keep}"))];
                cmd_args.extend(prune_args.extra.iter().cloned());
                let plan = ExecutionPlan::new(paccache, cmd_args, Privilege::Required)
                    .with_description(format_msg(
                        catalog().store_keep_desc,
                        &[("keep", &keep.to_string())],
                    ));
                executor.run_plan(&plan)
            } else if prune_args.all {
                let mut cmd_args = vec![OsString::from("-Scc")];
                if yes {
                    cmd_args.push(OsString::from("--noconfirm"));
                }
                cmd_args.extend(prune_args.extra.iter().cloned());
                let plan = ExecutionPlan::new(
                    executor.backend.path.clone(),
                    cmd_args,
                    Privilege::Required,
                )
                .with_description(catalog().store_prune_all_desc);
                executor.run_plan(&plan)
            } else {
                let mut cmd_args = vec![OsString::from("-Sc")];
                if yes {
                    cmd_args.push(OsString::from("--noconfirm"));
                }
                cmd_args.extend(prune_args.extra.iter().cloned());
                let plan = ExecutionPlan::new(
                    executor.backend.path.clone(),
                    cmd_args,
                    Privilege::Required,
                )
                .with_description(catalog().store_prune_desc);
                executor.run_plan(&plan)
            }
        }
        StoreCommand::Status => {
            if executor.backend.capabilities().supports_stats_flag {
                let plan = ExecutionPlan::new(
                    executor.backend.path.clone(),
                    vec![OsString::from("-Ps")],
                    Privilege::None,
                )
                .with_description(catalog().store_stats_desc);
                return executor.run_plan(&plan);
            }
            show_cache_status()
        }
    }
}

fn show_cache_status() -> Result<i32> {
    let cache_dir = Path::new(CACHE_DIR);
    let entries = match std::fs::read_dir(cache_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            println!(
                "{}{}",
                catalog().warn_prefix.if_supports_color(Stream::Stdout, |t| t.style(Style::new().yellow().bold())),
                format_msg(
                    catalog().store_cache_missing,
                    &[("path", &cache_dir.display().to_string())],
                )
                .if_supports_color(Stream::Stdout, |t| t.style(Style::new().bold())),
            );
            return Ok(0);
        }
        Err(err) => return Err(PakoError::Io(err)),
    };

    let mut count: u64 = 0;
    let mut total_bytes: u64 = 0;
    for entry in entries {
        let entry = entry?;
        let metadata = entry.metadata()?;
        if metadata.is_file() {
            count += 1;
            total_bytes = total_bytes.saturating_add(metadata.len());
        }
    }

    println!(
        "{}{}",
        catalog().store_label_path.if_supports_color(Stream::Stdout, |t| t.style(Style::new().cyan().bold())),
        cache_dir.display()
    );
    println!(
        "{}{}",
        catalog().store_label_packages.if_supports_color(Stream::Stdout, |t| t.style(Style::new().cyan().bold())),
        count
    );
    println!(
        "{}{}",
        catalog().store_label_size.if_supports_color(Stream::Stdout, |t| t.style(Style::new().cyan().bold())),
        format_bytes(total_bytes).if_supports_color(Stream::Stdout, |t| t.style(Style::new().green().bold()))
    );
    Ok(0)
}
