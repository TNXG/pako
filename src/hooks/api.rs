//! Lua helper API exposed to user hooks via the global `pako` table.

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;

use mlua::{Lua, Table, Value};

use crate::executor::{is_root, print_command_preview, ResolvedCommand};
use crate::hooks::libs::check_libs;
use crate::hooks::types::{expand_tilde, BrokenBinary, HookRunContext, TransactionDiff};
use crate::i18n::catalog;

#[derive(Debug, Clone)]
pub struct RuntimeFlags {
    pub dry_run: bool,
    pub yes: bool,
    pub quiet: bool,
    pub sudo_cmd: String,
}

impl Default for RuntimeFlags {
    fn default() -> Self {
        Self { dry_run: false, yes: false, quiet: false, sudo_cmd: "sudo".into() }
    }
}

fn value_to_string(value: Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.to_string_lossy()),
        Value::Integer(i) => Some(i.to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

fn parse_exec_cmd(cmd: Value) -> mlua::Result<(String, Vec<String>)> {
    match cmd {
        Value::String(s) => Ok(("sh".into(), vec!["-c".into(), s.to_string_lossy()])),
        Value::Table(t) => {
            let mut parts = Vec::new();
            for item in t.sequence_values::<Value>() {
                match item? {
                    Value::String(s) => parts.push(s.to_string_lossy()),
                    other => return Err(mlua::Error::runtime(format!(
                        "pako.exec: cmd array entries must be strings (got {})", other.type_name()))),
                }
            }
            if parts.is_empty() {
                return Err(mlua::Error::runtime("pako.exec: cmd array must not be empty"));
            }
            let args = parts.split_off(1);
            Ok((expand_tilde(&parts[0]).to_string_lossy().into_owned(), args))
        }
        other => Err(mlua::Error::runtime(format!(
            "pako.exec: cmd must be a string or array table (got {})", other.type_name()))),
    }
}

fn exec_result(lua: &Lua, ok: bool, code: i32, stdout: &str, stderr: &str, dry_run: bool) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    table.raw_set("ok", ok)?;
    table.raw_set("code", code)?;
    table.raw_set("stdout", stdout)?;
    table.raw_set("stderr", stderr)?;
    table.raw_set("dry_run", dry_run)?;
    Ok(table)
}

fn run_exec(lua: &Lua, cmd: Value, opts: Option<Table>, flags: &RuntimeFlags) -> mlua::Result<Table> {
    let (mut program, mut args) = parse_exec_cmd(cmd)?;
    let mut sudo = false;
    let mut cwd = None;
    let mut env: Vec<(String, String)> = Vec::new();
    let mut capture = false;
    if let Some(opts) = opts {
        sudo = opts.get::<Option<bool>>("sudo")?.unwrap_or(false);
        cwd = opts.get::<Option<String>>("cwd")?;
        capture = opts.get::<Option<bool>>("capture")?.unwrap_or(false);
        if let Some(table) = opts.get::<Option<Table>>("env")? {
            for pair in table.pairs::<String, Value>() {
                let (key, value) = pair?;
                let text = value_to_string(value)
                    .ok_or_else(|| mlua::Error::runtime(format!("pako.exec: env value for '{key}' must be a string")))?;
                env.push((key, text));
            }
        }
    }
    let escalated = sudo && !is_root();
    if escalated {
        let mut full = vec![program];
        full.append(&mut args);
        program = flags.sudo_cmd.clone();
        args = full;
    }
    if flags.dry_run {
        if !flags.quiet {
            let preview = ResolvedCommand {
                program: PathBuf::from(&program),
                args: args.iter().map(OsString::from).collect(),
                escalated,
            };
            print_command_preview(&preview, true, None);
        }
        return exec_result(lua, true, 0, "", "", true);
    }
    if !capture && !flags.quiet {
        let preview = ResolvedCommand {
            program: PathBuf::from(&program),
            args: args.iter().map(OsString::from).collect(),
            escalated,
        };
        print_command_preview(&preview, false, None);
    }
    let mut command = Command::new(&program);
    command.args(&args);
    if let Some(dir) = cwd { command.current_dir(dir); }
    for (key, value) in env { command.env(key, value); }
    if capture {
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        match command.output() {
            Ok(out) => {
                let code = out.status.code().unwrap_or(-1);
                exec_result(lua, out.status.success(), code,
                    &String::from_utf8_lossy(&out.stdout), &String::from_utf8_lossy(&out.stderr), false)
            }
            Err(err) => exec_result(lua, false, 127, "", &err.to_string(), false),
        }
    } else {
        command.stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit());
        match command.status() {
            Ok(status) => exec_result(lua, status.success(), status.code().unwrap_or(-1), "", "", false),
            Err(err) => exec_result(lua, false, 127, "", &err.to_string(), false),
        }
    }
}

fn paths_from_value(value: Value) -> mlua::Result<Vec<String>> {
    match value {
        Value::String(s) => Ok(vec![s.to_string_lossy()]),
        Value::Table(t) => t.sequence_values::<String>().collect(),
        other => Err(mlua::Error::runtime(format!(
            "pako.check_libs: expected a path string or list of paths (got {})", other.type_name()))),
    }
}

fn broken_libs_table(lua: &Lua, broken_libs: &[BrokenBinary]) -> mlua::Result<Table> {
    let array = lua.create_table()?;
    for (index, broken) in broken_libs.iter().enumerate() {
        let row = lua.create_table()?;
        row.raw_set("binary", broken.binary.to_string_lossy().as_ref())?;
        row.raw_set("missing", broken.missing.clone())?;
        array.raw_set((index + 1) as i64, row)?;
    }
    Ok(array)
}

fn confirm(prompt: &str, opts: Option<&Table>, flags: &RuntimeFlags) -> mlua::Result<bool> {
    let force = match opts {
        Some(table) => table.get::<Option<bool>>("force")?.unwrap_or(false),
        None => false,
    };
    if flags.dry_run && !force {
        println!("{prompt}");
        return Ok(true);
    }
    if flags.yes && !force { return Ok(true); }
    print!("{prompt}");
    let _ = io::stdout().flush();
    let mut line = String::new();
    io::stdin().read_line(&mut line).map_err(|e| mlua::Error::runtime(e.to_string()))?;
    let answer = line.trim().to_ascii_lowercase();
    Ok(answer == "y" || answer == "yes")
}

fn set_printer(lua: &Lua, pako: &Table, name: &str, prefix: &'static str, quiet: Option<Rc<RefCell<RuntimeFlags>>>) -> mlua::Result<()> {
    let func = lua.create_function(move |_, msg: String| {
        if quiet.as_ref().map(|f| !f.borrow().quiet).unwrap_or(true) {
            eprintln!("{prefix}{msg}");
        }
        Ok(())
    })?;
    pako.set(name, func)
}

/// Populate helper functions on the `pako` Lua table.
pub fn register_helpers(lua: &Lua, pako_table: &Table, flags: Rc<RefCell<RuntimeFlags>>) -> mlua::Result<()> {
    let f = flags.clone();
    pako_table.set("exec", lua.create_function(move |lua, (cmd, opts): (Value, Option<Table>)| {
        let snapshot = f.borrow().clone();
        run_exec(lua, cmd, opts, &snapshot)
    })?)?;
    pako_table.set("check_libs", lua.create_function(|lua, input: Value| {
        let broken = check_libs(&paths_from_value(input)?);
        broken_libs_table(lua, &broken)
    })?)?;
    let f = flags.clone();
    pako_table.set("confirm", lua.create_function(move |_, (prompt, opts): (String, Option<Table>)| {
        confirm(&prompt, opts.as_ref(), &f.borrow())
    })?)?;
    pako_table.set("info", lua.create_function({
        let flags = flags.clone();
        move |_, msg: String| {
            if !flags.borrow().quiet { println!("{}{}", catalog().note_prefix, msg); }
            Ok(())
        }
    })?)?;
    set_printer(lua, pako_table, "warn", catalog().warn_prefix, None)?;
    set_printer(lua, pako_table, "error", catalog().err_prefix, None)?;
    pako_table.set("exists", lua.create_function(|_, path: String| Ok(expand_tilde(&path).exists()))?)?;
    pako_table.set("home", lua.create_function(|_, ()| {
        Ok(dirs::home_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())
    })?)?;
    pako_table.set("env", lua.create_function(|lua, key: String| match std::env::var(&key) {
        Ok(value) => Ok(Value::String(lua.create_string(&value)?)),
        Err(_) => Ok(Value::Nil),
    })?)?;
    Ok(())
}

/// Build the `ctx` Lua table passed to a hook's `run(ctx)` callback.
pub fn build_ctx_table(lua: &Lua, ctx: &HookRunContext, broken_libs: &[BrokenBinary]) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    table.raw_set("event", ctx.event.as_str())?;
    table.raw_set("command", ctx.command.as_str())?;
    table.raw_set("exit_code", ctx.exit_code)?;
    table.raw_set("dry_run", ctx.dry_run)?;
    table.raw_set("yes", ctx.yes)?;
    table.raw_set("args", ctx.args.clone())?;

    let pkg_rows = |items: &[(String, String)]| -> mlua::Result<Table> {
        let array = lua.create_table()?;
        for (index, (name, version)) in items.iter().enumerate() {
            let row = lua.create_table()?;
            row.raw_set("name", name.as_str())?;
            row.raw_set("version", version.as_str())?;
            array.raw_set((index + 1) as i64, row)?;
        }
        Ok(array)
    };
    let installed: Vec<_> = ctx.diff.installed.iter().map(|c| (c.name.clone(), c.version.clone())).collect();
    let removed: Vec<_> = ctx.diff.removed.iter().map(|c| (c.name.clone(), c.version.clone())).collect();
    table.raw_set("installed", pkg_rows(&installed)?)?;
    table.raw_set("removed", pkg_rows(&removed)?)?;

    let version_rows = |items: &[crate::hooks::types::PackageVersionChange]| -> mlua::Result<Table> {
        let array = lua.create_table()?;
        for (index, item) in items.iter().enumerate() {
            let row = lua.create_table()?;
            row.raw_set("name", item.name.as_str())?;
            row.raw_set("old_version", item.old_version.as_str())?;
            row.raw_set("new_version", item.new_version.as_str())?;
            array.raw_set((index + 1) as i64, row)?;
        }
        Ok(array)
    };
    table.raw_set("upgraded", version_rows(&ctx.diff.upgraded)?)?;
    table.raw_set("downgraded", version_rows(&ctx.diff.downgraded)?)?;
    table.raw_set("changed", ctx.diff.changed_names())?;
    table.raw_set("broken_libs", broken_libs_table(lua, broken_libs)?)?;

    macro_rules! set_predicate {
        ($name:literal, $method:ident) => {{
            let diff: TransactionDiff = ctx.diff.clone();
            let func = lua.create_function(move |_, pattern: String| Ok(diff.$method(&pattern)))?;
            table.raw_set($name, func)?;
        }};
    }
    set_predicate!("has_changed", has_changed);
    set_predicate!("has_upgraded", has_upgraded);
    set_predicate!("has_installed", has_installed);
    set_predicate!("has_removed", has_removed);
    set_predicate!("has_downgraded", has_downgraded);
    Ok(table)
}
