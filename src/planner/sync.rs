//! Planning for `sync`, `upgrade`, and `update` commands.

use crate::cli::{SyncArgs, UpdateArgs, UpgradeArgs};
use crate::error::Result;

use super::{
    append_aur, append_devel, append_repo, os, plan, ExecutionPlan, PlanContext, Privilege,
};

pub fn plan_sync(args: &SyncArgs, ctx: PlanContext<'_>) -> Result<ExecutionPlan> {
    let cat = crate::i18n::catalog();
    let (flag, desc) = if args.files {
        ("-Fy", cat.sync_files_desc)
    } else if args.force {
        ("-Syy", cat.sync_db_desc)
    } else {
        ("-Sy", cat.sync_db_desc)
    };
    let mut cmd = vec![os(flag)];
    if ctx.yes {
        cmd.push(os("--noconfirm"));
    }
    cmd.extend(args.extra.iter().cloned());
    Ok(plan(&ctx, cmd, Privilege::Required).with_description(desc))
}

pub fn plan_upgrade(args: &UpgradeArgs, ctx: PlanContext<'_>) -> Result<ExecutionPlan> {
    let mut cmd = vec![os(if args.refresh { "-Syyu" } else { "-Syu" })];
    if args.devel {
        append_devel(&mut cmd, &ctx)?;
    }
    if args.aur {
        append_aur(&mut cmd, &ctx)?;
    }
    if args.repo {
        append_repo(&mut cmd, &ctx);
    }
    if ctx.yes {
        cmd.push(os("--noconfirm"));
    }
    cmd.extend(args.extra.iter().cloned());
    Ok(plan(&ctx, cmd, Privilege::Required))
}

pub fn plan_update(args: &UpdateArgs, ctx: PlanContext<'_>) -> Result<ExecutionPlan> {
    let cat = crate::i18n::catalog();
    if args.aur {
        let mut cmd = vec![os("-S")];
        append_aur(&mut cmd, &ctx)?;
        if args.devel {
            append_devel(&mut cmd, &ctx)?;
        }
        if ctx.yes {
            cmd.push(os("--noconfirm"));
        }
        cmd.extend(args.extra.iter().cloned());
        cmd.extend(args.packages.iter().cloned());
        return Ok(plan(&ctx, cmd, Privilege::Required)
            .with_description(cat.update_aur_single_desc));
    }
    let mut cmd = vec![os(if args.refresh { "-Syyu" } else { "-Syu" })];
    if args.devel {
        append_devel(&mut cmd, &ctx)?;
    }
    if args.repo {
        append_repo(&mut cmd, &ctx);
    }
    if ctx.yes {
        cmd.push(os("--noconfirm"));
    }
    cmd.extend(args.extra.iter().cloned());
    cmd.extend(args.packages.iter().cloned());
    Ok(plan(&ctx, cmd, Privilege::Required)
        .with_description(cat.update_full_upgrade_note))
}
