//! Hook discovery, Lua execution engine, and trigger evaluation.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mlua::{Function, Lua, RegistryKey, Table, Value};

use crate::config::AppConfig;
use crate::hooks::api::{build_ctx_table, register_helpers, RuntimeFlags};
use crate::hooks::libs::check_libs;
use crate::hooks::types::{
    BrokenBinary, HookDispatchResult, HookErrorPolicy, HookEvent, HookLoadError, HookMatchMode,
    HookOutcome, HookRunContext, HookRunStatus, HookSpec, TransactionDiff,
};
use crate::i18n::{catalog, format_msg};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookPaths { pub priority_file: PathBuf, pub hooks_dir: PathBuf }

struct LoadState { source: PathBuf, priority: bool, specs: Vec<HookSpec>, runs: Vec<RegistryKey> }

pub struct HookEngine {
    lua: Lua, flags: Rc<RefCell<RuntimeFlags>>, specs: Vec<HookSpec>,
    runs: Vec<RegistryKey>, load_errors: Vec<HookLoadError>,
}

fn runtime_err(msg: impl Into<String>) -> mlua::Error { mlua::Error::runtime(msg.into()) }

fn field_err(what: &str, expected: &str, got: &Value) -> mlua::Error {
    runtime_err(format!("{what} must be {expected} (got {})", got.type_name()))
}

fn opt_string(tbl: &Table, key: &str) -> mlua::Result<Option<String>> {
    tbl.get::<Option<String>>(key)
}

fn opt_bool(tbl: &Table, key: &str, default: bool) -> mlua::Result<bool> {
    Ok(tbl.get::<Option<bool>>(key)?.unwrap_or(default))
}

fn string_or_list(tbl: &Table, key: &str) -> mlua::Result<Vec<String>> {
    let what = format!("hook field '{key}'");
    match tbl.raw_get::<Value>(key)? {
        Value::Nil => Ok(Vec::new()),
        Value::String(s) => Ok(vec![s.to_string_lossy()]),
        Value::Table(t) => t.sequence_values::<Value>().map(|item| match item? {
            Value::String(s) => Ok(s.to_string_lossy()),
            other => Err(field_err(&what, "a list of strings", &other)),
        }).collect(),
        other => Err(field_err(&what, "a string or list of strings", &other)),
    }
}

fn parse_events(tbl: &Table) -> mlua::Result<Vec<HookEvent>> {
    let raw = match tbl.raw_get::<Value>("on")? {
        Value::String(s) => vec![s.to_string_lossy()],
        Value::Table(t) => t.sequence_values::<Value>().map(|item| match item? {
            Value::String(s) => Ok(s.to_string_lossy()),
            _ => Err(runtime_err("hook field 'on' entries must be event strings")),
        }).collect::<mlua::Result<Vec<_>>>()?,
        _ => return Err(runtime_err("hook is missing required field 'on'")),
    };
    if raw.is_empty() { return Err(runtime_err("hook field 'on' must not be empty")); }
    let mut events = Vec::new();
    for value in raw {
        let event = HookEvent::parse(&value).ok_or_else(|| runtime_err(format!("hook field 'on' has invalid event '{value}'")))?;
        if !events.contains(&event) { events.push(event); }
    }
    Ok(events)
}

fn register_hook(lua: &Lua, tbl: &Table, state: &Rc<RefCell<LoadState>>) -> mlua::Result<()> {
    let name = match tbl.raw_get::<Value>("name")? {
        Value::String(s) => s.to_string_lossy(),
        _ => return Err(runtime_err("hook is missing required string field 'name'")),
    };
    if name.trim().is_empty() {
        return Err(runtime_err("hook field 'name' must be a non-empty string"));
    }
    let events = parse_events(tbl)?;
    let run = match tbl.raw_get::<Value>("run")? {
        Value::Function(f) => f,
        _ => return Err(runtime_err("hook field 'run' must be a function")),
    };
    let match_mode = match opt_string(tbl, "match")? {
        Some(raw) => HookMatchMode::parse(&raw).ok_or_else(|| runtime_err(format!("invalid hook match mode '{raw}'")))?,
        None => HookMatchMode::default(),
    };
    let on_error = match opt_string(tbl, "on_error")? {
        Some(raw) => Some(HookErrorPolicy::parse(&raw).ok_or_else(|| runtime_err(format!("invalid hook on_error policy '{raw}'")))?),
        None => None,
    };
    let mut state = state.borrow_mut();
    if state.specs.iter().any(|s| s.name == name) {
        eprintln!("{}duplicate hook '{name}' in {} ignored (keeping earlier registration)",
            catalog().warn_prefix, state.source.display());
        return Ok(());
    }
    let key = lua.create_registry_value(run)?;
    let source = state.source.clone();
    let priority = state.priority;
    state.specs.push(HookSpec {
        name,
        description: opt_string(tbl, "description")?,
        source,
        priority,
        events,
        packages: string_or_list(tbl, "packages")?,
        watch_libs: string_or_list(tbl, "watch_libs")?,
        match_mode,
        on_error,
        run_on_failure: opt_bool(tbl, "run_on_failure", false)?,
        enabled: opt_bool(tbl, "enabled", true)?,
    });
    state.runs.push(key);
    Ok(())
}

fn init_lua(lua: &Lua, flags: Rc<RefCell<RuntimeFlags>>, paths: &HookPaths,
    state: &Rc<RefCell<LoadState>>) -> mlua::Result<()> {
    let pako = lua.create_table()?;
    register_helpers(lua, &pako, flags)?;
    let hook_state = state.clone();
    let hook_fn = lua.create_function(move |lua, tbl: Table| register_hook(lua, &tbl, &hook_state))?;
    pako.set("hook", hook_fn)?;
    lua.globals().set("pako", pako)?;
    let package: Table = lua.globals().get("package")?;
    let mut path = package.get::<Option<String>>("path")?.unwrap_or_default();
    let parent = paths.priority_file.parent().unwrap_or_else(|| Path::new(""));
    path.insert_str(0, &format!("{}/?.lua;{}/?.lua;",
        paths.hooks_dir.to_string_lossy(), parent.to_string_lossy()));
    package.set("path", path)?;
    Ok(())
}

fn load_script(lua: &Lua, state: &Rc<RefCell<LoadState>>, path: &Path,
    priority: bool, errors: &mut Vec<HookLoadError>) {
    {
        let mut st = state.borrow_mut();
        st.source = path.to_path_buf();
        st.priority = priority;
    }
    let result = std::fs::read_to_string(path).map_err(|err| err.to_string())
        .and_then(|source| lua.load(source).set_name(path.to_string_lossy()).exec().map_err(|err| err.to_string()));
    if let Err(message) = result {
        errors.push(HookLoadError { path: path.to_path_buf(), message });
    }
}

impl HookEngine {
    pub fn discover_paths(config: &AppConfig) -> Option<HookPaths> {
        Some(HookPaths { priority_file: config.resolved_hooks_file()?,
            hooks_dir: config.resolved_hooks_dir()? })
    }

    pub fn load(paths: &HookPaths) -> Self {
        let lua = Lua::new();
        let flags = Rc::new(RefCell::new(RuntimeFlags::default()));
        let state = Rc::new(RefCell::new(LoadState {
            source: PathBuf::new(), priority: false, specs: Vec::new(), runs: Vec::new() }));
        let mut load_errors = Vec::new();
        if let Err(err) = init_lua(&lua, flags.clone(), paths, &state) {
            load_errors.push(HookLoadError {
                path: paths.priority_file.clone(), message: err.to_string() });
        }
        if paths.priority_file.is_file() {
            load_script(&lua, &state, &paths.priority_file, true, &mut load_errors);
        }
        let mut scripts: Vec<PathBuf> = std::fs::read_dir(&paths.hooks_dir)
            .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("lua"))
                .collect()).unwrap_or_default();
        scripts.sort();
        for path in scripts {
            load_script(&lua, &state, &path, false, &mut load_errors);
        }
        let mut state = state.borrow_mut();
        let specs = std::mem::take(&mut state.specs);
        let runs = std::mem::take(&mut state.runs);
        Self { lua, flags, specs, runs, load_errors }
    }

    pub fn specs(&self) -> &[HookSpec] { &self.specs }
    pub fn load_errors(&self) -> &[HookLoadError] { &self.load_errors }
    pub fn find_spec(&self, name: &str) -> Option<(usize, &HookSpec)> {
        self.specs.iter().enumerate().find(|(_, spec)| spec.name == name)
    }

    fn run_hook(&self, index: usize, ctx: &HookRunContext, broken_libs: &[BrokenBinary]) -> HookRunStatus {
        let spec = &self.specs[index];
        *self.flags.borrow_mut() = RuntimeFlags {
            dry_run: ctx.dry_run, yes: ctx.yes, quiet: ctx.quiet, sudo_cmd: ctx.sudo_cmd.clone(),
        };
        if !ctx.quiet {
            eprintln!("{}", format_msg(catalog().hook_running,
                &[("name", &spec.name), ("event", ctx.event.as_str())]));
        }
        let result = self.lua.registry_value::<Function>(&self.runs[index]).and_then(|func| {
            let table = build_ctx_table(&self.lua, ctx, broken_libs)?;
            func.call::<()>(table)
        });
        match result {
            Ok(()) => HookRunStatus::Ran,
            Err(err) => {
                let message = err.to_string();
                if !ctx.quiet {
                    eprintln!("{}{}", catalog().warn_prefix, format_msg(catalog().hook_failed,
                        &[("name", &spec.name), ("err", &message)]));
                }
                HookRunStatus::Failed(message)
            }
        }
    }

    pub fn dispatch(&self, ctx: &HookRunContext) -> HookDispatchResult {
        let mut result = HookDispatchResult::default();
        for (index, spec) in self.specs.iter().enumerate() {
            if !spec.enabled || !spec.events.contains(&ctx.event) { continue; }
            if ctx.event.is_post() && ctx.exit_code.unwrap_or(0) != 0 && !spec.run_on_failure { continue; }
            let broken_libs = if spec.watch_libs.is_empty() { Vec::new() } else { check_libs(&spec.watch_libs) };
            if !evaluate_trigger(spec, ctx.event, &ctx.diff, &broken_libs) { continue; }
            let status = self.run_hook(index, ctx, &broken_libs);
            let failed = matches!(status, HookRunStatus::Failed(_));
            result.outcomes.push(HookOutcome { name: spec.name.clone(), status });
            if failed && spec.effective_error_policy(ctx.event) == HookErrorPolicy::Abort {
                if !ctx.quiet {
                    eprintln!("{}{}", catalog().warn_prefix, format_msg(catalog().hook_aborted, &[("name", &spec.name)]));
                }
                result.aborted = true;
                break;
            }
        }
        result
    }

    pub fn run_named(&self, name: &str, ctx: &HookRunContext) -> crate::error::Result<HookRunStatus> {
        let Some((index, spec)) = self.find_spec(name) else {
            return Err(crate::error::PakoError::Message(format_msg(
                catalog().hook_not_found, &[("name", name)],
            )));
        };
        let broken_libs = if spec.watch_libs.is_empty() { Vec::new() } else { check_libs(&spec.watch_libs) };
        Ok(self.run_hook(index, ctx, &broken_libs))
    }
}

/// Pure trigger evaluation used by `HookEngine::dispatch` and unit tests.
pub fn evaluate_trigger(spec: &HookSpec, event: HookEvent, diff: &TransactionDiff,
    broken_libs: &[BrokenBinary]) -> bool {
    if !spec.enabled || !spec.events.contains(&event) { return false; }
    if event.is_pre() {
        return spec.watch_libs.is_empty() || spec.match_mode == HookMatchMode::Always
            || !broken_libs.is_empty();
    }
    if spec.match_mode == HookMatchMode::Always { return true; }
    if spec.packages.is_empty() && spec.watch_libs.is_empty() { return true; }
    let pkg_hit = spec.packages.iter().any(|p| diff.has_changed(p));
    let lib_hit = !broken_libs.is_empty();
    match (spec.packages.is_empty(), spec.watch_libs.is_empty()) {
        (false, true) => pkg_hit,
        (true, false) => lib_hit,
        (false, false) => match spec.match_mode {
            HookMatchMode::All => pkg_hit && lib_hit,
            _ => pkg_hit || lib_hit,
        },
        (true, true) => true,
    }
}
