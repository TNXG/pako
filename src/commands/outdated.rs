//! `pako outdated` implementation.

use std::ffi::OsString;

use owo_colors::{OwoColorize, Stream, Style};

use crate::cli::OutdatedArgs;
use crate::error::Result;
use crate::executor::privilege::print_command_preview;
use crate::executor::{CapturedOutput, Executor};
use crate::i18n::{catalog, format_msg};
use crate::planner::{ExecutionPlan, Privilege};

/// Classification of an `-Qu` query result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutdatedStatus {
    UpToDate,
    UpdatesAvailable(String),
    Error { code: i32, stderr: String },
}

/// Classify the captured output of `pacman/paru/yay -Qu`.
///
/// Only an empty result with exit code `0` or `1` counts as up to date. Any
/// other non-zero exit code, or exit code `1` carrying stderr, is an error.
pub fn classify_outdated(output: &CapturedOutput) -> OutdatedStatus {
    if output.exit_code == 0 {
        if output.stdout.trim().is_empty() {
            OutdatedStatus::UpToDate
        } else {
            OutdatedStatus::UpdatesAvailable(output.stdout.clone())
        }
    } else if output.exit_code == 1
        && output.stdout.trim().is_empty()
        && output.stderr.trim().is_empty()
    {
        OutdatedStatus::UpToDate
    } else {
        OutdatedStatus::Error {
            code: output.exit_code,
            stderr: output.stderr.clone(),
        }
    }
}

/// Show packages with available updates.
pub fn run(args: &OutdatedArgs, executor: &Executor) -> Result<i32> {
    let mut argv = Vec::with_capacity(1 + args.extra.len());
    argv.push(OsString::from("-Qu"));
    argv.extend(args.extra.iter().cloned());
    let plan = ExecutionPlan::new(executor.backend.path.clone(), argv, Privilege::None);

    if executor.dry_run {
        return executor.run_plan(&plan);
    }
    if executor.show_command {
        print_command_preview(&executor.resolve(&plan), false, None);
    }

    let output = executor.capture_plan(&plan)?;
    match classify_outdated(&output) {
        OutdatedStatus::UpToDate => {
            println!(
                "{}",
                catalog()
                    .outdated_up_to_date
                    .if_supports_color(Stream::Stdout, |t| t.style(Style::new().green().bold()))
            );
            Ok(0)
        }
        OutdatedStatus::UpdatesAvailable(list) => {
            print!("{list}");
            if !list.ends_with('\n') {
                println!();
            }
            Ok(0)
        }
        OutdatedStatus::Error { code, stderr } => {
            if !stderr.is_empty() {
                eprint!("{stderr}");
                if !stderr.ends_with('\n') {
                    eprintln!();
                }
            } else {
                let code_str = code.to_string();
                let msg = format_msg(catalog().outdated_failed, &[("code", code_str.as_str())]);
                eprintln!(
                    "{}",
                    msg.if_supports_color(Stream::Stderr, |t| t.red())
                );
            }
            Ok(if code == 0 { 1 } else { code })
        }
    }
}
