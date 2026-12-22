pub mod raw;
pub mod sync;

pub use raw::infer_raw_privilege;
pub use sync::{plan_sync, plan_update, plan_upgrade};

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::cli::*;
use crate::error::{PakoError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Privilege {
    None,
    Required,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionPlan {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub privilege: Privilege,
    pub description: Option<String>,
}

impl ExecutionPlan {
    pub fn new(program: impl Into<PathBuf>, args: Vec<OsString>, privilege: Privilege) -> Self {
        Self { program: program.into(), args, privilege, description: None }
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PlanContext<'a> {
    pub backend: &'a crate::backend::Backend,
    pub yes: bool,
    pub default_needed: bool,
    pub verbose: bool,
}

pub(crate) fn os(value: &str) -> OsString {
    OsString::from(value)
}

pub(crate) fn plan(ctx: &PlanContext<'_>, args: Vec<OsString>, privilege: Privilege) -> ExecutionPlan {
    ExecutionPlan::new(ctx.backend.path.clone(), args, privilege)
}

fn unsupported(ctx: &PlanContext<'_>, feature: &str, hint: &str) -> PakoError {
    PakoError::UnsupportedFeature {
        backend: ctx.backend.kind.to_string(),
        feature: feature.to_string(),
        hint: hint.to_string(),
    }
}

pub(crate) fn append_aur(args: &mut Vec<OsString>, ctx: &PlanContext<'_>) -> Result<()> {
    if ctx.backend.capabilities().supports_aur_filter {
        args.push(os("--aur"));
        Ok(())
    } else {
        Err(unsupported(
            ctx,
            "--aur",
            crate::i18n::catalog().hint_aur_backend,
        ))
    }
}

pub(crate) fn append_repo(args: &mut Vec<OsString>, ctx: &PlanContext<'_>) {
    if ctx.backend.capabilities().supports_repo_filter {
        args.push(os("--repo"));
    } else if ctx.verbose {
        let cat = crate::i18n::catalog();
        let backend = ctx.backend.kind.to_string();
        let msg = crate::i18n::format_msg(cat.note_repo_ignored, &[("backend", &backend)]);
        eprintln!("{}{}", cat.note_prefix, msg);
    }
}

pub(crate) fn append_devel(args: &mut Vec<OsString>, ctx: &PlanContext<'_>) -> Result<()> {
    if ctx.backend.capabilities().supports_devel_upgrade {
        args.push(os("--devel"));
        Ok(())
    } else {
        Err(unsupported(
            ctx,
            "--devel",
            crate::i18n::catalog().hint_devel_backend,
        ))
    }
}

pub fn is_local_package_arg(arg: &OsStr) -> bool {
    if Path::new(arg).is_file() {
        return true;
    }
    let text = arg.to_string_lossy();
    [".pkg.tar.zst", ".pkg.tar.xz", ".pkg.tar.gz", ".pkg.tar"]
        .iter()
        .any(|ext| text.ends_with(ext))
}

pub fn plan_add(args: &AddArgs, ctx: PlanContext<'_>) -> Result<ExecutionPlan> {
    let has_local = args.packages.iter().any(|p| is_local_package_arg(p));
    let has_repo = args.packages.iter().any(|p| !is_local_package_arg(p));
    if has_local && has_repo {
        return Err(PakoError::MixedPackageTargets);
    }

    let caps = ctx.backend.capabilities();
    let mut cmd: Vec<OsString> = Vec::new();
    if has_local {
        cmd.push(os("-U"));
        if args.aur && !caps.supports_aur_filter {
            return Err(unsupported(
                &ctx,
                "--aur",
                crate::i18n::catalog().hint_aur_backend,
            ));
        }
    } else {
        cmd.push(os("-S"));
        if args.aur {
            append_aur(&mut cmd, &ctx)?;
        }
        if args.repo {
            append_repo(&mut cmd, &ctx);
        }
    }
    if ctx.default_needed || args.needed { cmd.push(os("--needed")); }
    if args.asdeps { cmd.push(os("--asdeps")); }
    if args.asexplicit { cmd.push(os("--asexplicit")); }
    if ctx.yes { cmd.push(os("--noconfirm")); }
    cmd.extend(args.extra.iter().cloned());
    cmd.extend(args.packages.iter().cloned());
    Ok(plan(&ctx, cmd, Privilege::Required))
}

pub fn plan_remove(args: &RemoveArgs, ctx: PlanContext<'_>) -> Result<ExecutionPlan> {
    let flag = if args.no_deps {
        "-R"
    } else if args.purge && args.cascade {
        "-Rnsc"
    } else if args.purge {
        "-Rns"
    } else if args.cascade {
        "-Rsc"
    } else {
        "-Rs"
    };
    let mut cmd = vec![os(flag)];
    if ctx.yes { cmd.push(os("--noconfirm")); }
    cmd.extend(args.extra.iter().cloned());
    cmd.extend(args.packages.iter().cloned());
    Ok(plan(&ctx, cmd, Privilege::Required))
}

pub fn plan_search(args: &SearchArgs, ctx: PlanContext<'_>) -> Result<ExecutionPlan> {
    let mut cmd = Vec::new();
    if args.local {
        cmd.push(os("-Qs"));
    } else {
        cmd.push(os("-Ss"));
        if args.aur { append_aur(&mut cmd, &ctx)?; }
        if args.repo { append_repo(&mut cmd, &ctx); }
    }
    cmd.extend(args.extra.iter().cloned());
    cmd.extend(args.query.iter().cloned());
    Ok(plan(&ctx, cmd, Privilege::None))
}

pub fn plan_files(args: &FilesArgs, ctx: PlanContext<'_>) -> Result<ExecutionPlan> {
    let mut cmd = vec![os(if args.remote { "-Fl" } else { "-Ql" })];
    cmd.extend(args.extra.iter().cloned());
    cmd.push(args.package.clone());
    Ok(plan(&ctx, cmd, Privilege::None))
}

pub fn plan_which(args: &WhichArgs, ctx: PlanContext<'_>) -> Result<ExecutionPlan> {
    let mut cmd = vec![os(if args.remote { "-F" } else { "-Qo" })];
    cmd.extend(args.extra.iter().cloned());
    cmd.push(args.path.clone());
    Ok(plan(&ctx, cmd, Privilege::None))
}

pub fn plan_verify(args: &VerifyArgs, ctx: PlanContext<'_>) -> Result<ExecutionPlan> {
    let mut cmd = vec![os(if args.thorough { "-Qkk" } else { "-Qk" })];
    cmd.extend(args.extra.iter().cloned());
    cmd.extend(args.packages.iter().cloned());
    Ok(plan(&ctx, cmd, Privilege::None))
}

pub fn plan_graph(args: &GraphArgs, pactree_path: Option<PathBuf>) -> Result<ExecutionPlan> {
    let Some(program) = pactree_path else {
        return Err(PakoError::MissingTool {
            tool: "pactree".into(),
            hint: crate::i18n::catalog().hint_pactree.to_string(),
        });
    };
    let mut cmd = Vec::new();
    if args.reverse { cmd.push(os("-r")); }
    if args.unique { cmd.push(os("-u")); }
    if let Some(depth) = args.depth {
        cmd.push(os("-d"));
        cmd.push(OsString::from(depth.to_string()));
    }
    cmd.push(args.package.clone());
    Ok(ExecutionPlan::new(program, cmd, Privilege::None))
}

pub fn plan_why(
    args: &WhyArgs,
    ctx: PlanContext<'_>,
    pactree_path: Option<PathBuf>,
) -> Result<ExecutionPlan> {
    if let Some(program) = pactree_path {
        let mut cmd = vec![os("-r")];
        if let Some(depth) = args.depth {
            cmd.push(os("-d"));
            cmd.push(OsString::from(depth.to_string()));
        }
        cmd.push(args.package.clone());
        return Ok(ExecutionPlan::new(program, cmd, Privilege::None));
    }
    let cmd = vec![os("-Qi"), args.package.clone()];
    Ok(plan(&ctx, cmd, Privilege::None)
        .with_description(crate::i18n::catalog().desc_why_fallback))
}

pub fn plan_raw(args: &RawArgs, ctx: PlanContext<'_>) -> Result<ExecutionPlan> {
    let privilege = if args.sudo {
        Privilege::Required
    } else if args.no_sudo {
        Privilege::None
    } else {
        infer_raw_privilege(&args.args)
    };
    Ok(plan(&ctx, args.args.clone(), privilege))
}
