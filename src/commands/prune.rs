//! Remove orphaned packages (`pako prune`).

use std::ffi::OsString;

use crate::cli::PruneArgs;
use crate::error::{PakoError, Result};
use crate::executor::Executor;
use crate::i18n::{catalog, format_msg};
use crate::planner::{ExecutionPlan, Privilege};

/// Parse the output of `pacman -Qdtq` into a list of orphan package names.
pub fn parse_orphans(stdout: &str) -> Vec<OsString> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(OsString::from)
        .collect()
}

/// Query orphans, then remove them with `-Rns` (plus `--noconfirm` when `yes`).
pub fn run(args: &PruneArgs, executor: &Executor, yes: bool) -> Result<i32> {
    let query_plan = ExecutionPlan::new(
        executor.backend.path.clone(),
        vec![OsString::from("-Qdtq")],
        Privilege::None,
    )
    .with_description(catalog().prune_find_desc);

    let output = executor.capture_plan(&query_plan)?;

    if output.exit_code != 0 && !output.stderr.trim().is_empty() {
        eprint!("{}", output.stderr);
        return Err(PakoError::CommandFailed {
            command: format!("{} -Qdtq", executor.backend.kind),
            code: output.exit_code,
        });
    }

    let orphans = parse_orphans(&output.stdout);
    if orphans.is_empty() {
        println!("{}", catalog().prune_none);
        return Ok(0);
    }

    let mut cmd_args = Vec::with_capacity(orphans.len() + args.extra.len() + 2);
    cmd_args.push(OsString::from("-Rns"));
    if yes {
        cmd_args.push(OsString::from("--noconfirm"));
    }
    cmd_args.extend(orphans.iter().cloned());
    cmd_args.extend(args.extra.iter().cloned());

    let remove_plan = ExecutionPlan::new(
        executor.backend.path.clone(),
        cmd_args,
        Privilege::Required,
    )
    .with_description(format_msg(
        catalog().prune_remove_desc,
        &[("count", &orphans.len().to_string())],
    ));

    executor.run_plan(&remove_plan)
}
