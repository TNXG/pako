use std::ffi::OsString;
use std::path::PathBuf;

use pako::backend::{Backend, BackendKind};
use pako::cli::GlobalArgs;
use pako::config::AppConfig;
use pako::executor::{format_command, resolve_command, Executor, ResolvedCommand};
use pako::planner::{ExecutionPlan, Privilege};

fn backend(kind: BackendKind) -> Backend {
    let path = match kind {
        BackendKind::Paru => "/usr/bin/paru",
        BackendKind::Yay => "/usr/bin/yay",
        BackendKind::Pacman => "/usr/bin/pacman",
    };
    Backend::new(kind, PathBuf::from(path))
}

fn plan(program: &str, args: &[&str], privilege: Privilege) -> ExecutionPlan {
    ExecutionPlan::new(
        PathBuf::from(program),
        args.iter().map(OsString::from).collect(),
        privilege,
    )
}

fn global(dry_run: bool, verbose: bool) -> GlobalArgs {
    GlobalArgs {
        backend: None,
        lang: None,
        dry_run,
        quiet: false,
        verbose,
        yes: false,
        no_hooks: false,
    }
}

#[test]
fn paru_and_yay_write_ops_are_not_escalated() {
    for (kind, path) in [
        (BackendKind::Paru, "/usr/bin/paru"),
        (BackendKind::Yay, "/usr/bin/yay"),
    ] {
        let b = backend(kind);
        let p = plan(path, &["-S", "neovim"], Privilege::Required);
        let r = resolve_command(&p, &b, false, "sudo");
        assert!(!r.escalated);
        assert_eq!(r.program, PathBuf::from(path));
        assert_eq!(r.args, vec![OsString::from("-S"), OsString::from("neovim")]);
    }
}

#[test]
fn pacman_write_op_escalates_only_for_non_root() {
    let b = backend(BackendKind::Pacman);
    let p = plan("/usr/bin/pacman", &["-S", "neovim"], Privilege::Required);

    let non_root = resolve_command(&p, &b, false, "sudo");
    assert!(non_root.escalated);
    assert_eq!(non_root.program, PathBuf::from("sudo"));
    assert_eq!(
        non_root.args,
        vec![
            OsString::from("/usr/bin/pacman"),
            OsString::from("-S"),
            OsString::from("neovim"),
        ]
    );

    let root = resolve_command(&p, &b, true, "sudo");
    assert!(!root.escalated);
    assert_eq!(root.program, PathBuf::from("/usr/bin/pacman"));
    assert_eq!(
        root.args,
        vec![OsString::from("-S"), OsString::from("neovim")]
    );
}

#[test]
fn pacman_read_op_never_escalates() {
    let b = backend(BackendKind::Pacman);
    let p = plan("/usr/bin/pacman", &["-Qs", "neovim"], Privilege::None);
    let r = resolve_command(&p, &b, false, "sudo");
    assert!(!r.escalated);
    assert_eq!(r.program, PathBuf::from("/usr/bin/pacman"));
    assert_eq!(
        r.args,
        vec![OsString::from("-Qs"), OsString::from("neovim")]
    );
}

#[test]
fn external_tool_under_paru_escalates_only_for_non_root() {
    let b = backend(BackendKind::Paru);
    let p = plan("paccache", &["-rk5"], Privilege::Required);

    let non_root = resolve_command(&p, &b, false, "sudo");
    assert!(non_root.escalated);
    assert_eq!(non_root.program, PathBuf::from("sudo"));
    assert_eq!(
        non_root.args,
        vec![OsString::from("paccache"), OsString::from("-rk5")]
    );

    let root = resolve_command(&p, &b, true, "sudo");
    assert!(!root.escalated);
    assert_eq!(root.program, PathBuf::from("paccache"));
    assert_eq!(root.args, vec![OsString::from("-rk5")]);
}

#[test]
fn custom_doas_escalation_is_used_as_program() {
    let b = backend(BackendKind::Pacman);
    let p = plan("/usr/bin/pacman", &["-Syu"], Privilege::Required);
    let r = resolve_command(&p, &b, false, "doas");
    assert!(r.escalated);
    assert_eq!(r.program, PathBuf::from("doas"));
    assert_eq!(
        r.args,
        vec![OsString::from("/usr/bin/pacman"), OsString::from("-Syu")]
    );
}

#[test]
fn format_command_leaves_simple_tokens_unquoted() {
    let cmd = ResolvedCommand {
        program: PathBuf::from("/usr/bin/paru"),
        args: vec![OsString::from("-S"), OsString::from("neovim")],
        escalated: false,
    };
    assert_eq!(format_command(&cmd), "/usr/bin/paru -S neovim");
}

#[test]
fn format_command_quotes_spaces_quotes_metachars_and_empty() {
    let cmd = ResolvedCommand {
        program: PathBuf::from("/tmp/my dir/tool"),
        args: vec![
            OsString::from("hello world"),
            OsString::from("it's"),
            OsString::from("$HOME;rm -rf /"),
            OsString::from(""),
        ],
        escalated: false,
    };
    assert_eq!(
        format_command(&cmd),
        "'/tmp/my dir/tool' 'hello world' 'it'\\''s' '$HOME;rm -rf /' ''"
    );
}

#[test]
fn run_plan_dry_run_does_not_spawn() {
    let exec = Executor::new(
        backend(BackendKind::Paru),
        &AppConfig::default(),
        &global(true, false),
    );
    let p = ExecutionPlan::new(
        PathBuf::from("/definitely/not/a/real/pako-test-binary"),
        vec![OsString::from("--flag")],
        Privilege::Required,
    )
    .with_description("dry run test");

    assert_eq!(exec.run_plan(&p).expect("dry-run should succeed"), 0);
}

#[test]
fn capture_plan_captures_stdout_and_exit_code() {
    let exec = Executor::new(
        backend(BackendKind::Pacman),
        &AppConfig::default(),
        &global(false, false),
    );
    let p = plan("echo", &["hello", "world"], Privilege::None);
    let out = exec.capture_plan(&p).expect("echo should run");
    assert_eq!(out.exit_code, 0);
    assert_eq!(out.stdout, "hello world\n");
    assert_eq!(out.stderr, "");
}

#[test]
fn executor_new_maps_config_and_global_fields() {
    let b = backend(BackendKind::Yay);
    let cfg = AppConfig {
        sudo: "doas".to_string(),
        show_command: true,
        ..Default::default()
    };

    let exec = Executor::new(b.clone(), &cfg, &global(false, true));
    assert_eq!(exec.backend, b);
    assert_eq!(exec.sudo_cmd, "doas");
    assert!(!exec.dry_run);
    assert!(exec.show_command);
    assert!(exec.verbose);
}
