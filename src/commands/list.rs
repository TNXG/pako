//! `pako list` implementation.

use std::ffi::OsString;

use crate::cli::ListArgs;
use crate::error::Result;
use crate::executor::{privilege::print_command_preview, Executor};
use crate::i18n::{catalog, format_msg};
use crate::planner::{ExecutionPlan, Privilege};

/// Case-insensitive substring filter over non-empty lines.
///
/// Empty and whitespace-only lines are skipped; matching lines preserve their
/// original text and casing.
pub fn filter_lines(output: &str, filter: &str) -> Vec<String> {
    let needle = filter.to_lowercase();
    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter(|line| line.to_lowercase().contains(needle.as_str()))
        .map(str::to_string)
        .collect()
}

fn mode_flag(args: &ListArgs) -> &'static str {
    if args.all {
        "-Q"
    } else if args.deps {
        "-Qd"
    } else if args.aur {
        "-Qm"
    } else if args.native {
        "-Qn"
    } else if args.orphans {
        "-Qdt"
    } else if args.outdated {
        "-Qu"
    } else {
        "-Qe"
    }
}

/// List installed packages, optionally filtered or restricted to a mode.
pub fn run(args: &ListArgs, executor: &Executor) -> Result<i32> {
    let flag = mode_flag(args);
    let plan = ExecutionPlan::new(
        executor.backend.path.clone(),
        vec![OsString::from(flag)],
        Privilege::None,
    );

    match &args.filter {
        None => {
            if executor.dry_run || !(args.outdated || args.orphans) {
                return executor.run_plan(&plan);
            }

            if executor.show_command {
                print_command_preview(&executor.resolve(&plan), false, None);
            }
            let out = executor.capture_plan(&plan)?;

            if out.exit_code == 1
                && out.stdout.trim().is_empty()
                && out.stderr.trim().is_empty()
            {
                return Ok(0);
            }
            if !out.stdout.is_empty() {
                print!("{}", out.stdout);
                if !out.stdout.ends_with('\n') {
                    println!();
                }
            }
            if !out.stderr.is_empty() {
                eprint!("{}", out.stderr);
            }
            Ok(out.exit_code)
        }
        Some(filter) => {
            let plan = plan.with_description(format_msg(
                catalog().list_filter_desc,
                &[("filter", filter.as_str())],
            ));

            if executor.dry_run {
                return executor.run_plan(&plan);
            }
            if executor.show_command {
                print_command_preview(
                    &executor.resolve(&plan),
                    false,
                    plan.description.as_deref(),
                );
            }
            let out = executor.capture_plan(&plan)?;

            if out.exit_code != 0 {
                if (args.outdated || args.orphans)
                    && out.exit_code == 1
                    && out.stdout.trim().is_empty()
                    && out.stderr.trim().is_empty()
                {
                    return Ok(0);
                }
                if !out.stderr.is_empty() {
                    eprint!("{}", out.stderr);
                }
                return Ok(out.exit_code);
            }

            for line in filter_lines(&out.stdout, filter) {
                println!("{line}");
            }
            Ok(0)
        }
    }
}
