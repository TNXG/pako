use std::ffi::OsString;
use std::path::PathBuf;

use pako::backend::{Backend, BackendKind};
use pako::cli::*;
use pako::error::PakoError;
use pako::planner::*;
use pako::planner::raw::{is_raw_db_sync_only, is_raw_full_upgrade, is_raw_remote_non_upgrade};

#[test]
fn cli_short_flags_do_not_collide() {
    use clap::{CommandFactory, Parser};

    Cli::command().debug_assert();

    let cli = Cli::try_parse_from(["pako", "history", "-l", "5"]).unwrap();
    assert!(!cli.global.dry_run);
    match cli.command {
        Commands::History(args) => {
            assert_eq!(args.limit, 5);
            assert_eq!(args.filter, None);
        }
        other => panic!("expected history subcommand, got {other:?}"),
    }
}

fn backend(kind: BackendKind) -> Backend {
    Backend::new(kind, PathBuf::from(kind.binary_name()))
}

fn ctx(b: &Backend, yes: bool, default_needed: bool, verbose: bool) -> PlanContext<'_> {
    PlanContext { backend: b, yes, default_needed, verbose }
}

fn os(v: &str) -> OsString { OsString::from(v) }
fn sv(v: &[&str]) -> Vec<OsString> { v.iter().map(|s| os(s)).collect() }
fn lossy(v: &[OsString]) -> Vec<String> {
    v.iter().map(|s| s.to_string_lossy().into_owned()).collect()
}

fn add_args(pkgs: &[&str], asdeps: bool, asexp: bool, needed: bool, aur: bool, repo: bool, extra: &[&str]) -> AddArgs {
    AddArgs { packages: sv(pkgs), asdeps, asexplicit: asexp, needed, aur, repo, extra: sv(extra) }
}
fn remove_args(pkgs: &[&str], no_deps: bool, purge: bool, cascade: bool, extra: &[&str]) -> RemoveArgs {
    RemoveArgs { packages: sv(pkgs), no_deps, purge, cascade, extra: sv(extra) }
}
fn update_args(pkgs: &[&str], refresh: bool, devel: bool, aur: bool, repo: bool, extra: &[&str]) -> UpdateArgs { UpdateArgs { packages: sv(pkgs), refresh, devel, aur, repo, extra: sv(extra) } }
fn sync_args(force: bool, files: bool, extra: &[&str]) -> SyncArgs { SyncArgs { force, files, extra: sv(extra) } }
fn upgrade_args(refresh: bool, devel: bool, aur: bool, repo: bool, extra: &[&str]) -> UpgradeArgs { UpgradeArgs { refresh, devel, aur, repo, extra: sv(extra) } }
fn search_args(q: &[&str], local: bool, aur: bool, repo: bool, extra: &[&str]) -> SearchArgs {
    SearchArgs { query: sv(q), local, aur, repo, extra: sv(extra) }
}
fn files_args(pkg: &str, remote: bool, extra: &[&str]) -> FilesArgs {
    FilesArgs { package: os(pkg), remote, extra: sv(extra) }
}
fn which_args(path: &str, remote: bool, extra: &[&str]) -> WhichArgs {
    WhichArgs { path: os(path), remote, extra: sv(extra) }
}
fn verify_args(pkgs: &[&str], thorough: bool, extra: &[&str]) -> VerifyArgs {
    VerifyArgs { packages: sv(pkgs), thorough, extra: sv(extra) }
}
fn graph_args(pkg: &str, reverse: bool, depth: Option<u32>, unique: bool) -> GraphArgs {
    GraphArgs { package: os(pkg), reverse, depth, unique }
}
fn why_args(pkg: &str, depth: Option<u32>) -> WhyArgs {
    WhyArgs { package: os(pkg), depth }
}
fn raw_args(sudo: bool, no_sudo: bool, args: &[&str]) -> RawArgs {
    RawArgs { sudo, no_sudo, args: sv(args) }
}

#[test]
fn plan_add_repo_and_options() {
    let paru = backend(BackendKind::Paru);
    let p = plan_add(&add_args(&["ripgrep"], true, false, true, false, false, &["--foo"]), ctx(&paru, true, false, false)).unwrap();
    assert_eq!(p.program, PathBuf::from("paru"));
    assert_eq!(lossy(&p.args), ["-S", "--needed", "--asdeps", "--noconfirm", "--foo", "ripgrep"]);
    assert_eq!(p.privilege, Privilege::Required);

    let p = plan_add(&add_args(&["git"], false, true, false, false, false, &[]), ctx(&paru, false, true, false)).unwrap();
    assert_eq!(lossy(&p.args), ["-S", "--needed", "--asexplicit", "git"]);
}

#[test]
fn plan_add_local_and_mixed() {
    let paru = backend(BackendKind::Paru);
    let p = plan_add(&add_args(&["foo.pkg.tar.zst"], false, false, false, false, false, &[]), ctx(&paru, false, false, false)).unwrap();
    assert_eq!(lossy(&p.args), ["-U", "foo.pkg.tar.zst"]);
    assert_eq!(p.privilege, Privilege::Required);

    let err = plan_add(&add_args(&["ripgrep", "foo.pkg.tar.zst"], false, false, false, false, false, &[]), ctx(&paru, false, false, false)).unwrap_err();
    assert!(matches!(err, PakoError::MixedPackageTargets));
}

#[test]
fn plan_add_capability_filters() {
    let paru = backend(BackendKind::Paru);
    let pacman = backend(BackendKind::Pacman);
    let p = plan_add(&add_args(&["x"], false, false, false, true, false, &[]), ctx(&paru, false, false, false)).unwrap();
    assert_eq!(lossy(&p.args), ["-S", "--aur", "x"]);
    let p = plan_add(&add_args(&["x"], false, false, false, false, true, &[]), ctx(&paru, false, false, false)).unwrap();
    assert_eq!(lossy(&p.args), ["-S", "--repo", "x"]);

    let err = plan_add(&add_args(&["x"], false, false, false, true, false, &[]), ctx(&pacman, false, false, false)).unwrap_err();
    assert!(matches!(err, PakoError::UnsupportedFeature { ref feature, .. } if feature == "--aur"));
    let p = plan_add(&add_args(&["x"], false, false, false, false, true, &[]), ctx(&pacman, false, false, true)).unwrap();
    assert_eq!(lossy(&p.args), ["-S", "x"]);
    let err = plan_add(&add_args(&["x.pkg.tar.zst"], false, false, false, true, false, &[]), ctx(&pacman, false, false, false)).unwrap_err();
    assert!(matches!(err, PakoError::UnsupportedFeature { .. }));
}

#[test]
fn plan_remove_all_flag_combos() {
    let b = backend(BackendKind::Pacman);
    let c = ctx(&b, false, false, false);
    let cases = [
        (remove_args(&["p"], false, false, false, &[]), "-Rs"),
        (remove_args(&["p"], true, false, false, &[]), "-R"),
        (remove_args(&["p"], false, true, false, &[]), "-Rns"),
        (remove_args(&["p"], false, false, true, &[]), "-Rsc"),
        (remove_args(&["p"], false, true, true, &[]), "-Rnsc"),
    ];
    for (a, flag) in cases {
        let p = plan_remove(&a, c).unwrap();
        assert_eq!(lossy(&p.args), [flag, "p"]);
        assert_eq!(p.privilege, Privilege::Required);
    }
    let p = plan_remove(&remove_args(&["p"], false, false, false, &["--zap"]), ctx(&b, true, false, false)).unwrap();
    assert_eq!(lossy(&p.args), ["-Rs", "--noconfirm", "--zap", "p"]);
}

#[test]
fn plan_update_packages_and_aur() {
    let paru = backend(BackendKind::Paru);
    let c = ctx(&paru, false, false, false);
    let p = plan_update(&update_args(&["foo"], false, false, false, false, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Syu", "foo"]);
    assert_eq!(p.description.as_deref(), Some(pako::i18n::catalog().update_full_upgrade_note));
    assert_eq!(p.privilege, Privilege::Required);
    let p = plan_update(&update_args(&["foo"], true, false, false, false, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Syyu", "foo"]);
    let p = plan_update(&update_args(&["a", "b"], false, true, false, false, &["--zap"]), ctx(&paru, true, false, false)).unwrap();
    assert_eq!(lossy(&p.args), ["-Syu", "--devel", "--noconfirm", "--zap", "a", "b"]);
    let p = plan_update(&update_args(&["foo"], false, false, false, true, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Syu", "--repo", "foo"]);
    let p = plan_update(&update_args(&["foo"], false, false, true, false, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-S", "--aur", "foo"]);
    assert_eq!(p.description.as_deref(), Some(pako::i18n::catalog().update_aur_single_desc));
    let p = plan_update(&update_args(&["foo"], false, true, true, false, &["--zap"]), ctx(&paru, true, false, false)).unwrap();
    assert_eq!(lossy(&p.args), ["-S", "--aur", "--devel", "--noconfirm", "--zap", "foo"]);
    let pacman = backend(BackendKind::Pacman);
    let err = plan_update(&update_args(&["foo"], false, true, false, false, &[]), ctx(&pacman, false, false, false)).unwrap_err();
    assert!(matches!(err, PakoError::UnsupportedFeature { ref feature, .. } if feature == "--devel"));
    let err = plan_update(&update_args(&["foo"], false, false, true, false, &[]), ctx(&pacman, false, false, false)).unwrap_err();
    assert!(matches!(err, PakoError::UnsupportedFeature { ref feature, .. } if feature == "--aur"));
    let p = plan_update(&update_args(&["foo"], false, false, false, true, &[]), ctx(&pacman, false, false, false)).unwrap();
    assert_eq!(lossy(&p.args), ["-Syu", "foo"]);
}

#[test]
fn plan_sync_and_upgrade() {
    let paru = backend(BackendKind::Paru);
    let c = ctx(&paru, false, false, false);
    let cat = pako::i18n::catalog();
    let p = plan_sync(&sync_args(false, false, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Sy"]);
    assert_eq!(p.description.as_deref(), Some(cat.sync_db_desc));
    assert_eq!(p.privilege, Privilege::Required);
    let p = plan_sync(&sync_args(true, false, &["--zap"]), ctx(&paru, true, false, false)).unwrap();
    assert_eq!(lossy(&p.args), ["-Syy", "--noconfirm", "--zap"]);
    let p = plan_sync(&sync_args(false, true, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Fy"]);
    assert_eq!(p.description.as_deref(), Some(cat.sync_files_desc));
    let p = plan_upgrade(&upgrade_args(false, false, false, false, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Syu"]); assert_eq!(p.privilege, Privilege::Required);
    let p = plan_upgrade(&upgrade_args(true, true, false, false, &["--zap"]), ctx(&paru, true, false, false)).unwrap();
    assert_eq!(lossy(&p.args), ["-Syyu", "--devel", "--noconfirm", "--zap"]);
    assert_eq!(lossy(&plan_upgrade(&upgrade_args(false, false, true, false, &[]), c).unwrap().args), ["-Syu", "--aur"]);
    assert_eq!(lossy(&plan_upgrade(&upgrade_args(false, false, false, true, &[]), c).unwrap().args), ["-Syu", "--repo"]);
    let pacman = backend(BackendKind::Pacman);
    let err = plan_upgrade(&upgrade_args(false, true, false, false, &[]), ctx(&pacman, false, false, false)).unwrap_err();
    assert!(matches!(err, PakoError::UnsupportedFeature { ref feature, .. } if feature == "--devel"));
    let err = plan_upgrade(&upgrade_args(false, false, true, false, &[]), ctx(&pacman, false, false, false)).unwrap_err();
    assert!(matches!(err, PakoError::UnsupportedFeature { ref feature, .. } if feature == "--aur"));
}

#[test]
fn raw_command_classification() {
    let full: &[&[&str]] = &[&["-Syu"], &["-Su"], &["-S", "--refresh", "--sysupgrade"], &["-Syyu"]];
    let not_full: &[&[&str]] = &[&["-Sy"], &["-S"], &["-Syu", "--aur"]];
    let db_sync: &[&[&str]] = &[&["-Sy"], &["-S", "--refresh"], &["-Syy"]];
    let not_db_sync: &[&[&str]] = &[&["-Syu"], &["-Ss", "x"], &["-Si", "pkg"], &["-S"]];
    let remote: &[&[&str]] = &[&["-S", "pkg"], &["-Sy"], &["-Ss", "x"], &["-U", "foo.pkg.tar.zst"], &["-Fy"], &["-Fl", "pkg"], &["-Syu", "--aur"]];
    let not_remote: &[&[&str]] = &[&["-Syu"], &["-Su"], &["-Sc"], &["-Scc"], &["-Q"], &["-Qi", "pkg"]];
    for a in full { assert!(is_raw_full_upgrade(&sv(a)), "{a:?}"); }
    for a in not_full { assert!(!is_raw_full_upgrade(&sv(a)), "{a:?}"); }
    for a in db_sync { assert!(is_raw_db_sync_only(&sv(a)), "{a:?}"); }
    for a in not_db_sync { assert!(!is_raw_db_sync_only(&sv(a)), "{a:?}"); }
    for a in remote { assert!(is_raw_remote_non_upgrade(&sv(a)), "{a:?}"); }
    for a in not_remote { assert!(!is_raw_remote_non_upgrade(&sv(a)), "{a:?}"); }
}

#[test]
fn plan_search_files_which_verify() {
    let b = backend(BackendKind::Paru);
    let c = ctx(&b, false, false, false);
    let p = plan_search(&search_args(&["foo"], false, true, false, &["-x"]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Ss", "--aur", "-x", "foo"]);
    assert_eq!(p.privilege, Privilege::None);
    let p = plan_search(&search_args(&["foo"], true, false, false, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Qs", "foo"]);
    let p = plan_search(&search_args(&["foo"], false, false, true, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Ss", "--repo", "foo"]);

    let p = plan_files(&files_args("pkg", false, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Ql", "pkg"]);
    let p = plan_files(&files_args("pkg", true, &["-x"]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Fl", "-x", "pkg"]);
    assert_eq!(p.privilege, Privilege::None);

    let p = plan_which(&which_args("/bin/ls", false, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Qo", "/bin/ls"]);
    let p = plan_which(&which_args("/bin/ls", true, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-F", "/bin/ls"]);

    let p = plan_verify(&verify_args(&["pkg"], false, &["-x"]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Qk", "-x", "pkg"]);
    let p = plan_verify(&verify_args(&["pkg"], true, &[]), c).unwrap();
    assert_eq!(lossy(&p.args), ["-Qkk", "pkg"]);
    assert_eq!(p.privilege, Privilege::None);
}

#[test]
fn plan_graph_and_why() {
    let pactree = Some(PathBuf::from("/usr/bin/pactree"));
    let p = plan_graph(&graph_args("bash", true, Some(2), true), pactree.clone()).unwrap();
    assert_eq!(p.program, PathBuf::from("/usr/bin/pactree"));
    assert_eq!(lossy(&p.args), ["-r", "-u", "-d", "2", "bash"]);
    assert_eq!(p.privilege, Privilege::None);
    let err = plan_graph(&graph_args("bash", false, None, false), None).unwrap_err();
    assert!(matches!(err, PakoError::MissingTool { ref tool, .. } if tool == "pactree"));

    let b = backend(BackendKind::Pacman);
    let p = plan_why(&why_args("bash", Some(3)), ctx(&b, false, false, false), pactree).unwrap();
    assert_eq!(p.program, PathBuf::from("/usr/bin/pactree"));
    assert_eq!(lossy(&p.args), ["-r", "-d", "3", "bash"]);

    let p = plan_why(&why_args("bash", None), ctx(&b, false, false, false), None).unwrap();
    assert_eq!(p.program, PathBuf::from("pacman"));
    assert_eq!(lossy(&p.args), ["-Qi", "bash"]);
    assert_eq!(p.privilege, Privilege::None);
    assert!(p.description.is_some());
}

#[test]
fn plan_raw_overrides_and_inference() {
    let b = backend(BackendKind::Paru);
    let c = ctx(&b, false, false, false);
    let p = plan_raw(&raw_args(true, false, &["-Q"]), c).unwrap();
    assert_eq!(p.privilege, Privilege::Required);
    assert_eq!(lossy(&p.args), ["-Q"]);
    let p = plan_raw(&raw_args(false, true, &["-S", "pkg"]), c).unwrap();
    assert_eq!(p.privilege, Privilege::None);
    let p = plan_raw(&raw_args(false, false, &["-S", "pkg"]), c).unwrap();
    assert_eq!(p.privilege, Privilege::Required);
    assert_eq!(p.program, PathBuf::from("paru"));
}

#[test]
fn infer_raw_privilege_matrix() {
    let required: &[&[&str]] = &[
        &["-S", "pkg"], &["-Su"], &["-Syu"], &["-Syyu"], &["-Sc"], &["-Scc"],
        &["-R", "pkg"], &["-Rns", "pkg"], &["-U", "foo.pkg.tar.zst"], &["-Fy"],
        &["-Fyy"], &["-D", "--asdeps", "pkg"], &["--sync", "--refresh"],
        &["--remove", "pkg"], &["--upgrade", "foo"], &["--sync", "--clean"],
    ];
    for args in required {
        assert_eq!(infer_raw_privilege(&sv(args)), Privilege::Required, "{args:?}");
    }
    let none: &[&[&str]] = &[
        &["-Q"], &["-Qi", "pkg"], &["-Qs", "foo"], &["-Ql", "pkg"], &["-Qo", "/bin/ls"],
        &["-Ss", "foo"], &["-Si", "pkg"], &["-Sg", "base"], &["-Sl", "core"],
        &["-Sp", "pkg"], &["-F", "foo"], &["-Fl", "pkg"], &["-Dk"], &["-Dkk"],
        &["-T", "pkg"], &["-V"], &["-h"], &["--sync", "--search", "foo"],
        &["--database", "--check"], &["--files", "--list", "pkg"], &["--help"],
        &["--version"], &[],
    ];
    for args in none {
        assert_eq!(infer_raw_privilege(&sv(args)), Privilege::None, "{args:?}");
    }
    assert_eq!(infer_raw_privilege(&sv(&["-S", "--", "--refresh"])), Privilege::Required);
    assert_eq!(infer_raw_privilege(&sv(&["--sync=yes", "--refresh=false"])), Privilege::Required);
    assert_eq!(infer_raw_privilege(&[os("--help=1"), os("-Syu")]), Privilege::None);
}

#[test]
fn local_package_arg_detection() {
    for f in ["a.pkg.tar.zst", "a.pkg.tar.xz", "a.pkg.tar.gz", "a.pkg.tar", "Cargo.toml"] { assert!(is_local_package_arg(&os(f))); }
    assert!(!is_local_package_arg(&os("ripgrep")));
}
