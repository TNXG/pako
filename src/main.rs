use std::path::Path;

use clap::{CommandFactory, FromArgMatches};
use owo_colors::{OwoColorize, Stream, Style};

use pako::backend::Backend;
use pako::cli::{Cli, Commands};
use pako::commands;
use pako::config::AppConfig;
use pako::error::Result;
use pako::executor::Executor;
use pako::hooks::{self, HookEvent};
use pako::i18n;
use pako::planner::{self, PlanContext};
use pako::state::{self, SyncState};

fn lossy_args(args: &[std::ffi::OsString]) -> Vec<String> {
    args.iter().map(|s| s.to_string_lossy().into_owned()).collect()
}

fn print_sync_db_warn() {
    let cat = i18n::catalog();
    eprintln!(
        "{}{}",
        cat.warn_prefix
            .if_supports_color(Stream::Stderr, |t| t.style(Style::new().yellow().bold())),
        cat.sync_db_warn
            .if_supports_color(Stream::Stderr, |t| t.style(Style::new().yellow().bold())),
    );
}

fn save_state(sync_state: &SyncState, path: Option<&Path>) -> Result<()> {
    if let Some(path) = path {
        sync_state.save_to(path)?;
    }
    Ok(())
}

fn main() {
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let code = match run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!(
                "{}{}",
                i18n::catalog()
                    .err_prefix
                    .if_supports_color(Stream::Stderr, |t| t.style(Style::new().red().bold())),
                err.if_supports_color(Stream::Stderr, |t| t.red()),
            );
            err.exit_code()
        }
    };
    std::process::exit(code);
}

fn run() -> Result<i32> {
    let pre_config = AppConfig::load().unwrap_or_default();
    let cli_lang_pre = i18n::extract_cli_lang_from_args(std::env::args());
    let pako_lang_env = std::env::var("PAKO_LANG").ok();
    let lc_all = std::env::var("LC_ALL").ok();
    let lc_messages = std::env::var("LC_MESSAGES").ok();
    let lang = std::env::var("LANG").ok();
    let initial_locale = i18n::resolve_locale(
        cli_lang_pre.as_deref(),
        pako_lang_env.as_deref(),
        Some(pre_config.lang.as_str()),
        lc_all.as_deref(),
        lc_messages.as_deref(),
        lang.as_deref(),
    )
    .unwrap_or_else(|_| {
        i18n::fallback_posix_locale(
            lc_all.as_deref(),
            lc_messages.as_deref(),
            lang.as_deref(),
        )
    });
    i18n::set_locale(initial_locale);

    let cmd = i18n::help::localize_command(Cli::command(), initial_locale);
    let matches = cmd.get_matches();

    if let Some(("help", sub_m)) = matches.subcommand() {
        let path: Vec<&str> = sub_m
            .get_many::<String>("subcommand")
            .map(|vals| vals.map(String::as_str).collect())
            .unwrap_or_default();
        let mut help_cmd = i18n::help::localize_command(Cli::command(), initial_locale);
        for name in &path {
            let Some(next) = help_cmd.find_subcommand(name).cloned() else {
                help_cmd = i18n::help::localize_command(Cli::command(), initial_locale);
                break;
            };
            help_cmd = next;
        }
        help_cmd.print_help()?;
        return Ok(0);
    }

    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|err| err.exit());

    if let Commands::Complete(args) = &cli.command {
        return Ok(pako::complete::run_complete(&args.kind, args.prefix.as_deref()));
    }

    let config = AppConfig::load()?
        .merge_overrides(cli.global.backend.as_deref(), cli.global.quiet)
        .merge_lang(cli.global.lang.as_deref())
        .merge_hook_overrides(cli.global.no_hooks);
    let locale = i18n::resolve_locale(
        cli.global.lang.as_deref(),
        pako_lang_env.as_deref(),
        Some(config.lang.as_str()),
        lc_all.as_deref(),
        lc_messages.as_deref(),
        lang.as_deref(),
    )?;
    i18n::set_locale(locale);

    if let Commands::Completion(args) = &cli.command {
        let mut command = i18n::help::localize_command(Cli::command(), locale);
        pako::complete::generate_completion(args.shell, &mut command, &mut std::io::stdout())?;
        return Ok(0);
    }

    if let Commands::History(args) = &cli.command {
        return commands::history::run(args, &config);
    }

    if let Commands::Hook(args) = &cli.command {
        return commands::hook::run(args, &config, &cli.global);
    }

    let state_path = config.resolved_state_path();
    let mut sync_state = state_path
        .as_deref()
        .map(SyncState::load_from)
        .unwrap_or_default();

    if state::command_requires_remote_guard(&cli.command)
        && !state::guard_remote_operation(&sync_state, cli.global.dry_run)?
    {
        return Ok(1);
    }

    let backend = Backend::detect(&config.backend, &config.backend_order)?;
    let executor = Executor::new(backend, &config, &cli.global);
    let ctx = PlanContext {
        backend: &executor.backend,
        yes: cli.global.yes,
        default_needed: config.default_needed,
        verbose: cli.global.verbose,
    };

    match cli.command {
        Commands::Add(args) => {
            let names = lossy_args(&args.packages);
            hooks::run_with_hooks(&config, &cli.global, HookEvent::PreAdd, HookEvent::PostAdd, names, || {
                let plan = planner::plan_add(&args, ctx)?;
                executor.run_plan(&plan)
            })
        }
        Commands::Remove(args) => {
            let names = lossy_args(&args.packages);
            hooks::run_with_hooks(&config, &cli.global, HookEvent::PreRemove, HookEvent::PostRemove, names, || {
                let plan = planner::plan_remove(&args, ctx)?;
                executor.run_plan(&plan)
            })
        }
        Commands::Update(args) => {
            let names = lossy_args(&args.packages);
            hooks::run_with_hooks(&config, &cli.global, HookEvent::PreUpdate, HookEvent::PostUpdate, names, || {
                let plan = planner::plan_update(&args, ctx)?;
                let code = executor.run_plan(&plan)?;
                if !cli.global.dry_run && code == 0 && !args.aur {
                    sync_state.mark_upgraded(state::now_unix_secs());
                    save_state(&sync_state, state_path.as_deref())?;
                }
                Ok(code)
            })
        }
        Commands::Sync(args) => {
            let extra = lossy_args(&args.extra);
            hooks::run_with_hooks(&config, &cli.global, HookEvent::PreSync, HookEvent::PostSync, extra, || {
                let plan = planner::plan_sync(&args, ctx)?;
                let code = executor.run_plan(&plan)?;
                if !cli.global.dry_run && code == 0 && !args.files {
                    sync_state.mark_synced(state::now_unix_secs());
                    save_state(&sync_state, state_path.as_deref())?;
                    print_sync_db_warn();
                }
                Ok(code)
            })
        }
        Commands::Upgrade(args) => {
            let extra = lossy_args(&args.extra);
            hooks::run_with_hooks(&config, &cli.global, HookEvent::PreUpgrade, HookEvent::PostUpgrade, extra, || {
                let plan = planner::plan_upgrade(&args, ctx)?;
                let code = executor.run_plan(&plan)?;
                if !cli.global.dry_run && code == 0 && !args.aur {
                    sync_state.mark_upgraded(state::now_unix_secs());
                    save_state(&sync_state, state_path.as_deref())?;
                }
                Ok(code)
            })
        }
        Commands::Search(args) => {
            let plan = planner::plan_search(&args, ctx)?;
            executor.run_plan(&plan)
        }
        Commands::List(args) => commands::list::run(&args, &executor),
        Commands::Outdated(args) => commands::outdated::run(&args, &executor),
        Commands::Info(args) => commands::info::run(&args, &executor, cli.global.yes),
        Commands::Graph(args) => {
            let plan = planner::plan_graph(&args, Backend::check_tool("pactree"))?;
            executor.run_plan(&plan)
        }
        Commands::Why(args) => {
            let plan = planner::plan_why(&args, ctx, Backend::check_tool("pactree"))?;
            executor.run_plan(&plan)
        }
        Commands::Files(args) => {
            let plan = planner::plan_files(&args, ctx)?;
            executor.run_plan(&plan)
        }
        Commands::Which(args) => {
            let plan = planner::plan_which(&args, ctx)?;
            executor.run_plan(&plan)
        }
        Commands::Verify(args) => {
            let plan = planner::plan_verify(&args, ctx)?;
            executor.run_plan(&plan)
        }
        Commands::Prune(args) => {
            let extra = lossy_args(&args.extra);
            hooks::run_with_hooks(&config, &cli.global, HookEvent::PrePrune, HookEvent::PostPrune, extra, || {
                commands::prune::run(&args, &executor, cli.global.yes)
            })
        }
        Commands::Store(args) => commands::store::run(&args, &executor, cli.global.yes),
        Commands::Doctor => commands::doctor::run(&executor, &config),
        Commands::Raw(args) => {
            let raw_args = lossy_args(&args.args);
            hooks::run_with_hooks(&config, &cli.global, HookEvent::PreRaw, HookEvent::PostRaw, raw_args, || {
                let plan = planner::plan_raw(&args, ctx)?;
                let code = executor.run_plan(&plan)?;
                if !cli.global.dry_run && code == 0 {
                    if planner::raw::is_raw_full_upgrade(&args.args) {
                        sync_state.mark_upgraded(state::now_unix_secs());
                        save_state(&sync_state, state_path.as_deref())?;
                    } else if planner::raw::is_raw_db_sync_only(&args.args) {
                        sync_state.mark_synced(state::now_unix_secs());
                        save_state(&sync_state, state_path.as_deref())?;
                        print_sync_db_warn();
                    }
                }
                Ok(code)
            })
        }
        Commands::History(_) | Commands::Hook(_) | Commands::Completion(_) | Commands::Complete(_) => Ok(0),
    }
}
