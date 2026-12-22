pub mod privilege;

pub use privilege::{format_command, is_root, print_command_preview};

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::backend::Backend;
use crate::cli::GlobalArgs;
use crate::config::AppConfig;
use crate::error::Result;
use crate::planner::{ExecutionPlan, Privilege};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCommand {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub escalated: bool,
}

#[derive(Debug, Clone)]
pub struct CapturedOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone)]
pub struct Executor {
    pub backend: Backend,
    pub sudo_cmd: String,
    pub dry_run: bool,
    pub show_command: bool,
    pub verbose: bool,
}

/// Pure privilege resolution: decides whether to prepend `sudo_cmd` and builds
/// the final program/argument list.
pub fn resolve_command(
    plan: &ExecutionPlan,
    backend: &Backend,
    is_root: bool,
    sudo_cmd: &str,
) -> ResolvedCommand {
    let needs_escalation = plan.privilege == Privilege::Required
        && !is_root
        && !(backend.capabilities().manages_own_privilege && plan.program == backend.path);

    if !needs_escalation {
        return ResolvedCommand {
            program: plan.program.clone(),
            args: plan.args.clone(),
            escalated: false,
        };
    }

    let mut args = Vec::with_capacity(plan.args.len() + 1);
    args.push(plan.program.as_os_str().to_os_string());
    args.extend(plan.args.iter().cloned());

    ResolvedCommand {
        program: PathBuf::from(sudo_cmd),
        args,
        escalated: true,
    }
}

impl Executor {
    pub fn new(backend: Backend, config: &AppConfig, global: &GlobalArgs) -> Self {
        Self {
            backend,
            sudo_cmd: config.sudo.clone(),
            dry_run: global.dry_run,
            show_command: (config.show_command || global.verbose) && !global.quiet,
            verbose: global.verbose,
        }
    }

    pub fn resolve(&self, plan: &ExecutionPlan) -> ResolvedCommand {
        resolve_command(plan, &self.backend, is_root(), &self.sudo_cmd)
    }

    /// Prints preview (if enabled or dry_run), skips execution on dry_run,
    /// otherwise runs with inherited TTY streams.
    pub fn run_plan(&self, plan: &ExecutionPlan) -> Result<i32> {
        let resolved = self.resolve(plan);

        if self.show_command || self.dry_run {
            print_command_preview(&resolved, self.dry_run, plan.description.as_deref());
        }

        if self.dry_run {
            return Ok(0);
        }

        let status = Command::new(&resolved.program)
            .args(&resolved.args)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()?;

        Ok(status.code().unwrap_or(130))
    }

    /// Runs a command and captures stdout/stderr/exit_code.
    pub fn capture_plan(&self, plan: &ExecutionPlan) -> Result<CapturedOutput> {
        let resolved = self.resolve(plan);

        if self.verbose {
            print_command_preview(&resolved, false, plan.description.as_deref());
        }

        let output = Command::new(&resolved.program)
            .args(&resolved.args)
            .output()?;

        Ok(CapturedOutput {
            exit_code: output.status.code().unwrap_or(130),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}
