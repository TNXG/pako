use std::cell::Cell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use pako::cli::{GlobalArgs, HookArgs, HookCheckArgs, HookCommand, HookInitArgs, HookRunArgs};
use pako::commands::hook;
use pako::config::AppConfig;
use pako::hooks::{run_with_hooks, HookEngine, HookEvent, HookPaths, HookRunContext, HookRunStatus, PackageChange, PackageVersionChange, TransactionDiff, STARTER_HOOKS_LUA};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct Env { dir: PathBuf, paths: HookPaths, config: AppConfig }

impl Env {
    fn new(tag: &str) -> Self {
        let id = SEQ.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("pako-hooks-{tag}-{}-{id}", std::process::id()));
        let hooks_dir = dir.join("hooks");
        std::fs::create_dir_all(&hooks_dir).unwrap();
        let paths = HookPaths { priority_file: dir.join("hooks.lua"), hooks_dir };
        let config = AppConfig {
            hooks_file: Some(paths.priority_file.clone()), hooks_dir: Some(paths.hooks_dir.clone()),
            pacman_log: dir.join("pacman.log"), ..AppConfig::default()
        };
        Self { dir, paths, config }
    }
    fn priority(&self, src: &str) { std::fs::write(&self.paths.priority_file, src).unwrap(); }
    fn script(&self, name: &str, src: &str) { std::fs::write(self.paths.hooks_dir.join(name), src).unwrap(); }
    fn file(&self, name: &str) -> PathBuf { self.dir.join(name) }
    fn read(&self, name: &str) -> String { std::fs::read_to_string(self.file(name)).unwrap_or_default() }
    fn mark(&self, name: &str) -> PathBuf { let p = self.file(name); std::fs::write(&p, "").unwrap(); p }
    fn engine(&self) -> HookEngine { HookEngine::load(&self.paths) }
}

impl Drop for Env {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); }
}

fn global(dry_run: bool) -> GlobalArgs { GlobalArgs { backend: None, lang: None, dry_run, quiet: true, verbose: false, yes: false, no_hooks: false } }
fn ctx(event: HookEvent, diff: TransactionDiff, exit_code: Option<i32>) -> HookRunContext {
    HookRunContext { event, command: event.command_name().into(), exit_code, dry_run: false, yes: false,
        quiet: true, sudo_cmd: "sudo".into(), args: vec![], diff }
}

fn render(src: &str, env: &Env, mark: &Path) -> String {
    format!("local function mark(s) local f = assert(io.open(\"{}\", \"a\")); f:write(s .. \"\\n\"); f:close() end\n{}", mark.to_string_lossy(), src.replace("{DIR}", env.dir.to_string_lossy().as_ref()))
}

#[test]
fn priority_file_loads_and_executes_before_hooks_dir() {
    let env = Env::new("order");
    let m = env.mark("order.txt");
    env.priority(&render(r#"
pako.hook { name = "prio", on = "post_upgrade", priority = true, run = function() mark("priority") end }
pako.hook { name = "prio2", on = "post_upgrade", run = function() mark("priority-2") end }
"#, &env, &m));
    env.script("10-dir.lua", &render(
        r#"pako.hook { name = "dir", on = "post_upgrade", run = function() mark("dir") end }"#, &env, &m));
    let engine = env.engine();
    let names: Vec<&str> = engine.specs().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["prio", "prio2", "dir"]);
    assert!(!engine.dispatch(&ctx(HookEvent::PostUpgrade, TransactionDiff::default(), Some(0))).aborted);
    assert_eq!(env.read("order.txt"), "priority\npriority-2\ndir\n");
}

#[test]
fn duplicate_hook_name_keeps_priority_definition() {
    let env = Env::new("dup");
    let m = env.mark("dup.txt");
    env.priority(&render(r#"pako.hook { name = "dup", on = "post_upgrade", run = function() mark("high") end }"#, &env, &m));
    env.script("10-dup.lua", &render(r#"pako.hook { name = "dup", on = "post_upgrade", run = function() mark("low") end }"#, &env, &m));
    let engine = env.engine();
    assert_eq!(engine.specs().len(), 1);
    assert!(engine.specs()[0].priority);
    assert_eq!(engine.specs()[0].source, env.paths.priority_file);
    engine.dispatch(&ctx(HookEvent::PostUpgrade, TransactionDiff::default(), Some(0)));
    assert_eq!(env.read("dup.txt"), "high\n");
}

#[test]
fn local_require_loads_module_from_hooks_dir() {
    let env = Env::new("require");
    let m = env.mark("mod.txt");
    env.script("helper.lua", "return { tag = \"from-helper\" }\n");
    env.priority(&render(r#"
local helper = require("helper")
pako.hook { name = "mod", on = "post_upgrade", run = function() mark(helper.tag) end }
"#, &env, &m));
    env.engine().dispatch(&ctx(HookEvent::PostUpgrade, TransactionDiff::default(), Some(0)));
    assert_eq!(env.read("mod.txt"), "from-helper\n");
}

#[test]
fn invalid_syntax_records_load_error_and_valid_scripts_still_load() {
    let env = Env::new("badsyntax");
    let m = env.mark("good.txt");
    env.script("00-bad.lua", "pako.hook { name = \n");
    env.script("10-good.lua", &render(
        r#"pako.hook { name = "good", on = "post_upgrade", run = function() mark("good") end }"#, &env, &m));
    let engine = env.engine();
    assert_eq!(engine.load_errors().len(), 1);
    assert!(engine.load_errors()[0].path.ends_with("00-bad.lua"));
    assert!(!engine.load_errors()[0].message.is_empty());
    assert_eq!(engine.specs().len(), 1);
    let res = engine.dispatch(&ctx(HookEvent::PostUpgrade, TransactionDiff::default(), Some(0)));
    assert_eq!(res.outcomes[0].status, HookRunStatus::Ran);
    assert_eq!(env.read("good.txt"), "good\n");
}

#[test]
fn pako_exec_shell_array_capture_cwd_env_and_failure() {
    let env = Env::new("exec");
    let m = env.mark("exec.txt");
    env.priority(&render(r#"
pako.hook { name = "exec", on = "post_upgrade", run = function()
  local a = pako.exec("printf 'hello'", { capture = true })
  mark("str:" .. tostring(a.ok) .. ":" .. a.code .. ":" .. a.stdout .. ":" .. tostring(a.dry_run))
  local b = pako.exec({ "printf", "%s", "arr" }, { capture = true })
  mark("arr:" .. tostring(b.ok) .. ":" .. b.code .. ":" .. b.stdout)
  local c = pako.exec({ "sh", "-c", "printf %s \"$MYVAR\"" }, { env = { MYVAR = "val42" }, capture = true })
  mark("env:" .. c.stdout)
  local d = pako.exec({ "pwd" }, { cwd = "{DIR}", capture = true })
  mark("cwd:" .. ((d.stdout:gsub("\n$", "") == "{DIR}") and "yes" or "no"))
  local e = pako.exec("exit 7")
  mark("fail:" .. tostring(e.ok) .. ":" .. e.code)
end }
"#, &env, &m));
    let res = env.engine().dispatch(&ctx(HookEvent::PostUpgrade, TransactionDiff::default(), Some(0)));
    assert_eq!(res.outcomes[0].status, HookRunStatus::Ran);
    assert_eq!(env.read("exec.txt"), "str:true:0:hello:false\narr:true:0:arr\nenv:val42\ncwd:yes\nfail:false:7\n");
}

#[test]
fn pako_exec_dry_run_does_not_run_command() {
    let env = Env::new("dryexec");
    let m = env.mark("dry.txt");
    let executed = env.file("executed.txt");
    let src = r#"
pako.hook { name = "dry", on = "post_upgrade", run = function()
  mark("hook-ran")
  local r = pako.exec({ "sh", "-c", "echo bad > '{EXEC}'" })
  mark("result:" .. tostring(r.dry_run) .. ":" .. tostring(r.ok) .. ":" .. r.code .. ":" .. r.stdout)
end }
"#.replace("{EXEC}", executed.to_string_lossy().as_ref());
    env.priority(&render(&src, &env, &m));
    let mut c = ctx(HookEvent::PostUpgrade, TransactionDiff::default(), Some(0));
    c.dry_run = true;
    let res = env.engine().dispatch(&c);
    assert_eq!(res.outcomes[0].status, HookRunStatus::Ran);
    assert!(!executed.exists());
    assert_eq!(env.read("dry.txt"), "hook-ran\nresult:true:true:0:\n");
}

#[test]
fn ctx_exposes_events_diff_tables_predicates_and_args() {
    let env = Env::new("ctx");
    env.priority(r#"
pako.hook { name = "ctx", on = "post_upgrade", run_on_failure = true, run = function(c)
  assert(c.event == "post_upgrade" and c.command == "upgrade" and c.exit_code == 3)
  assert(#c.args == 2 and c.args[1] == "pkg-a" and c.args[2] == "pkg-b")
  assert(c.installed[1].name == "qt6-base" and c.installed[1].version == "6.8-1")
  assert(c.upgraded[1].name == "protobuf" and c.upgraded[1].old_version == "37.0-1" and c.upgraded[1].new_version == "37.1-1")
  assert(c.downgraded[1].name == "foo" and c.downgraded[1].old_version == "2.0" and c.downgraded[1].new_version == "1.0")
  assert(c.removed[1].name == "old" and c.removed[1].version == "0.1")
  assert(#c.changed == 4 and c.has_upgraded("proto*") and not c.has_upgraded("qt6-*"))
  assert(c.has_changed("qt6-*") and c.has_installed("qt6-*") and c.has_removed("old") and c.has_downgraded("f*"))
end }
"#);
    let diff = TransactionDiff {
        installed: vec![PackageChange { name: "qt6-base".into(), version: "6.8-1".into() }],
        upgraded: vec![PackageVersionChange { name: "protobuf".into(), old_version: "37.0-1".into(), new_version: "37.1-1".into() }],
        downgraded: vec![PackageVersionChange { name: "foo".into(), old_version: "2.0".into(), new_version: "1.0".into() }],
        removed: vec![PackageChange { name: "old".into(), version: "0.1".into() }],
    };
    let mut c = ctx(HookEvent::PostUpgrade, diff, Some(3));
    c.args = vec!["pkg-a".into(), "pkg-b".into()];
    assert_eq!(env.engine().dispatch(&c).outcomes[0].status, HookRunStatus::Ran);
}

#[test]
fn error_policies_abort_pre_and_warn_post_continues() {
    let env = Env::new("abort");
    env.priority(r#"pako.hook { name = "boom", on = "pre_upgrade", run = function() error("kaboom") end }"#);
    let res = env.engine().dispatch(&ctx(HookEvent::PreUpgrade, TransactionDiff::default(), None));
    assert!(res.aborted);
    assert_eq!(res.outcomes.len(), 1);
    assert!(matches!(res.outcomes[0].status, HookRunStatus::Failed(_)));
    let ran = Cell::new(false);
    let code = run_with_hooks(&env.config, &global(false), HookEvent::PreUpgrade, HookEvent::PostUpgrade, vec![], || {
        ran.set(true);
        Ok(0)
    }).unwrap();
    assert_eq!(code, 1);
    assert!(!ran.get());

    let env = Env::new("warn");
    let m = env.mark("warn.txt");
    env.priority(&render(r#"
pako.hook { name = "bad", on = "post_upgrade", on_error = "warn", run = function() error("oops") end }
pako.hook { name = "after", on = "post_upgrade", run = function() mark("after") end }
"#, &env, &m));
    let res = env.engine().dispatch(&ctx(HookEvent::PostUpgrade, TransactionDiff::default(), Some(0)));
    assert!(!res.aborted);
    assert_eq!(res.outcomes.len(), 2);
    assert!(matches!(res.outcomes[0].status, HookRunStatus::Failed(_)));
    assert_eq!(res.outcomes[1].status, HookRunStatus::Ran);
    assert_eq!(env.read("warn.txt"), "after\n");
}

#[test]
fn run_on_failure_controls_post_hooks_on_nonzero_exit() {
    let env = Env::new("onfailure");
    let m = env.mark("failure.txt");
    env.priority(&render(r#"
pako.hook { name = "skip", on = "post_upgrade", run = function() mark("skip") end }
pako.hook { name = "force", on = "post_upgrade", run_on_failure = true, run = function() mark("force") end }
"#, &env, &m));
    let res = env.engine().dispatch(&ctx(HookEvent::PostUpgrade, TransactionDiff::default(), Some(2)));
    assert_eq!(res.outcomes.len(), 1);
    assert_eq!(res.outcomes[0].name, "force");
    assert_eq!(res.outcomes[0].status, HookRunStatus::Ran);
    assert_eq!(env.read("failure.txt"), "force\n");
}

#[test]
fn run_with_hooks_detects_action_log_upgrade_for_lua_ctx() {
    let env = Env::new("e2e");
    let m = env.mark("proto.txt");
    env.priority(&render(r#"
pako.hook { name = "proto", on = "post_upgrade", run = function(c)
  for _, u in ipairs(c.upgraded) do
    mark(u.name .. "|" .. u.old_version .. "|" .. u.new_version)
  end
end }
"#, &env, &m));
    let log = env.config.pacman_log.clone();
    let code = run_with_hooks(
        &env.config, &global(false), HookEvent::PreUpgrade, HookEvent::PostUpgrade,
        vec!["upgrade".into()], move || {
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&log)?;
            f.write_all(b"[ALPM] upgraded protobuf (37.0-1 -> 37.1-1)\n")?;
            Ok(0)
        },
    ).unwrap();
    assert_eq!(code, 0);
    assert_eq!(env.read("proto.txt"), "protobuf|37.0-1|37.1-1\n");
}

#[test]
fn hook_init_creates_refuses_overwrite_and_honors_force() {
    let env = Env::new("init");
    let g = global(false);
    let init = |force| HookArgs { command: HookCommand::Init(HookInitArgs { force }) };
    let content = || std::fs::read_to_string(&env.paths.priority_file).unwrap();
    assert_eq!(hook::run(&init(false), &env.config, &g).unwrap(), 0);
    assert_eq!(content(), STARTER_HOOKS_LUA);
    assert!(hook::run(&init(false), &env.config, &g).is_err());
    std::fs::write(&env.paths.priority_file, "-- custom\n").unwrap();
    assert_eq!(hook::run(&init(true), &env.config, &g).unwrap(), 0);
    assert_eq!(content(), STARTER_HOOKS_LUA);
}

#[test]
fn hook_commands_list_check_and_run_dry_run() {
    let env = Env::new("cmd");
    let ran = env.mark("ran.txt");
    let result = env.mark("result.txt");
    let executed = env.file("executed.txt");
    let src = r#"
pako.hook { name = "demo", on = "post_upgrade", match = "always", watch_libs = { "/nonexistent/pako-watch" }, run = function()
  local f = assert(io.open("{RAN}", "a")); f:write("ran\n"); f:close()
  local r = pako.exec({ "sh", "-c", "echo bad > '{EXEC}'" })
  local g = assert(io.open("{RESULT}", "a")); g:write(tostring(r.dry_run) .. ":" .. tostring(r.ok) .. "\n"); g:close()
end }
"#.replace("{EXEC}", executed.to_string_lossy().as_ref());
    env.priority(&render(&src, &env, &ran).replace("{RAN}", ran.to_string_lossy().as_ref()).replace("{RESULT}", result.to_string_lossy().as_ref()));
    let g = global(true);
    assert_eq!(hook::run(&HookArgs { command: HookCommand::List }, &env.config, &g).unwrap(), 0);
    assert_eq!(hook::run(&HookArgs { command: HookCommand::Check(HookCheckArgs { name: None }) }, &env.config, &g).unwrap(), 0);
    assert_eq!(hook::run(&HookArgs { command: HookCommand::Check(HookCheckArgs { name: Some("demo".into()) }) }, &env.config, &g).unwrap(), 0);
    assert!(hook::run(&HookArgs { command: HookCommand::Check(HookCheckArgs { name: Some("nope".into()) }) }, &env.config, &g).is_err());
    let run = HookArgs { command: HookCommand::Run(HookRunArgs { name: "demo".into(), event: "post_upgrade".into() }) };
    assert_eq!(hook::run(&run, &env.config, &g).unwrap(), 0);
    assert_eq!(env.read("ran.txt"), "ran\n");
    assert_eq!(env.read("result.txt"), "true:true\n");
    assert!(!executed.exists());
}
