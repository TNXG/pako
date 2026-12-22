use std::ffi::OsString;

use super::Privilege;

#[derive(Default)]
struct RawFlags {
    op: Option<char>,
    refresh: bool,
    sysupgrade: bool,
    aur: bool,
    clean: bool,
    search: bool,
    info: bool,
    groups: bool,
    list: bool,
    print: bool,
    check: bool,
    asdeps: bool,
    asexplicit: bool,
    help: bool,
    version: bool,
}

fn apply_long(flags: &mut RawFlags, name: &str) {
    match name {
        "help" => flags.help = true,
        "version" => flags.version = true,
        "sync" => flags.op = flags.op.or(Some('S')),
        "query" => flags.op = flags.op.or(Some('Q')),
        "remove" => flags.op = flags.op.or(Some('R')),
        "upgrade" => flags.op = flags.op.or(Some('U')),
        "database" => flags.op = flags.op.or(Some('D')),
        "files" => flags.op = flags.op.or(Some('F')),
        "deptest" => flags.op = flags.op.or(Some('T')),
        "refresh" => flags.refresh = true,
        "sysupgrade" => {
            flags.op = flags.op.or(Some('S'));
            flags.sysupgrade = true;
        }
        "aur" => flags.aur = true,
        "clean" => flags.clean = true,
        "search" => flags.search = true,
        "info" => flags.info = true,
        "groups" => flags.groups = true,
        "list" => flags.list = true,
        "print" => flags.print = true,
        "check" => flags.check = true,
        "asdeps" => flags.asdeps = true,
        "asexplicit" => flags.asexplicit = true,
        _ => {}
    }
}

fn apply_short(flags: &mut RawFlags, chars: &str) {
    for (idx, ch) in chars.chars().enumerate() {
        match ch {
            'h' => flags.help = true,
            'V' => flags.version = true,
            'S' | 'Q' | 'R' | 'U' | 'D' | 'F' | 'T' if idx == 0 => {
                flags.op = flags.op.or(Some(ch));
            }
            'y' => flags.refresh = true,
            'u' => flags.sysupgrade = true,
            'c' => flags.clean = true,
            's' => flags.search = true,
            'i' => flags.info = true,
            'g' => flags.groups = true,
            'l' => flags.list = true,
            'p' => flags.print = true,
            'k' => flags.check = true,
            _ => {}
        }
    }
}

fn parse_flags(args: &[OsString]) -> RawFlags {
    let mut flags = RawFlags::default();
    for arg in args {
        let text = arg.to_string_lossy();
        if text == "--" {
            break;
        }
        if let Some(long) = text.strip_prefix("--") {
            let name = long.split('=').next().unwrap_or(long);
            apply_long(&mut flags, name);
        } else if text.starts_with('-') && text.len() > 1 {
            apply_short(&mut flags, &text[1..]);
        }
    }
    flags
}

/// True for `-Su` / `-Syu` style full system upgrades (including `--sysupgrade`),
/// excluding AUR-only upgrades (`--aur`) that skip official repositories.
pub fn is_raw_full_upgrade(args: &[OsString]) -> bool {
    let flags = parse_flags(args);
    flags.op == Some('S') && flags.sysupgrade && !flags.aur
}

/// True when the raw command only refreshes sync databases (`-Sy`), without
/// upgrading and without being a read-only query mode.
pub fn is_raw_db_sync_only(args: &[OsString]) -> bool {
    let flags = parse_flags(args);
    flags.op == Some('S')
        && flags.refresh
        && !flags.sysupgrade
        && !(flags.search || flags.info || flags.groups || flags.list || flags.print)
}

/// True for remote `-S*` / `-U*` / `-F*` operations, excluding full-system
/// upgrades (`-Su` / `-Syu`) and cache cleaning (`-Sc` / `-Scc`).
pub fn is_raw_remote_non_upgrade(args: &[OsString]) -> bool {
    let flags = parse_flags(args);
    if flags.help || flags.version {
        return false;
    }
    match flags.op {
        Some('U') | Some('F') => true,
        Some('S') => !flags.clean && !is_raw_full_upgrade(args),
        _ => false,
    }
}

pub fn infer_raw_privilege(args: &[OsString]) -> Privilege {
    let flags = parse_flags(args);

    if flags.help || flags.version {
        return Privilege::None;
    }

    match flags.op {
        Some('Q') | Some('T') => Privilege::None,
        Some('R') | Some('U') => Privilege::Required,
        Some('F') => {
            if flags.refresh {
                Privilege::Required
            } else {
                Privilege::None
            }
        }
        Some('D') => {
            if flags.check && !flags.asdeps && !flags.asexplicit {
                Privilege::None
            } else {
                Privilege::Required
            }
        }
        Some('S') => {
            if flags.refresh || flags.clean {
                Privilege::Required
            } else if flags.search
                || flags.info
                || flags.groups
                || flags.list
                || flags.print
            {
                Privilege::None
            } else {
                Privilege::Required
            }
        }
        _ => Privilege::None,
    }
}
