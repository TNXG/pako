//! `pako info` implementation.

use std::ffi::OsString;

use crate::cli::InfoArgs;
use crate::error::Result;
use crate::executor::Executor;
use crate::i18n::catalog;
use crate::planner::{ExecutionPlan, Privilege};

fn build_plan(executor: &Executor, flag: &str, args: &InfoArgs) -> ExecutionPlan {
    let mut argv = Vec::with_capacity(2 + args.extra.len());
    argv.push(OsString::from(flag));
    argv.push(args.package.clone());
    argv.extend(args.extra.iter().cloned());
    ExecutionPlan::new(executor.backend.path.clone(), argv, Privilege::None)
}

/// Show information about a package.
pub fn run(args: &InfoArgs, executor: &Executor, _yes: bool) -> Result<i32> {
    if args.local {
        let plan = build_plan(executor, "-Qi", args);
        return executor.run_plan(&plan);
    }

    if args.remote {
        let plan = build_plan(executor, "-Si", args);
        return executor.run_plan(&plan);
    }

    // Auto-detect: probe whether the package is installed locally.
    let probe = ExecutionPlan::new(
        executor.backend.path.clone(),
        vec![OsString::from("-Q"), args.package.clone()],
        Privilege::None,
    );

    match executor.capture_plan(&probe) {
        Ok(output) if output.exit_code == 0 => {
            let plan = build_plan(executor, "-Qi", args);
            executor.run_plan(&plan)
        }
        Ok(_) => {
            let plan = build_plan(executor, "-Si", args);
            executor.run_plan(&plan)
        }
        Err(err) => {
            if executor.dry_run {
                let plan = build_plan(executor, "-Qi", args)
                    .with_description(catalog().info_auto_detect_desc);
                executor.run_plan(&plan)
            } else {
                Err(err)
            }
        }
    }
}
