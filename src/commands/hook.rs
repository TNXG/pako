//! User Lua hook management commands (`pako hook`).

use owo_colors::{OwoColorize, Stream, Style};

use crate::cli::{GlobalArgs, HookArgs, HookCheckArgs, HookCommand, HookInitArgs, HookRunArgs};
use crate::config::AppConfig;
use crate::error::{PakoError, Result};
use crate::hooks::{
    check_libs, HookEngine, HookEvent, HookRunContext, HookRunStatus, HookSpec, TransactionDiff,
    STARTER_HOOKS_LUA,
};
use crate::i18n::{catalog, format_msg};

fn tag_ok() -> String {
    catalog()
        .doctor_tag_ok
        .if_supports_color(Stream::Stdout, |t| t.style(Style::new().green().bold()))
        .to_string()
}

fn tag_warn() -> String {
    catalog()
        .doctor_tag_warn
        .if_supports_color(Stream::Stdout, |t| t.style(Style::new().yellow().bold()))
        .to_string()
}

fn heading(title: &str) {
    println!(
        "{}",
        title.if_supports_color(Stream::Stdout, |t| t.style(Style::new().cyan().bold().underline()))
    );
}

fn print_load_errors(engine: &HookEngine) {
    let cat = catalog();
    for err in engine.load_errors() {
        let path = err.path.display().to_string();
        println!(
            "  {} {}",
            tag_warn(),
            format_msg(cat.hook_load_error, &[("path", path.as_str()), ("err", &err.message)])
        );
    }
}

fn print_hook(spec: &HookSpec) {
    let cat = catalog();
    let source = spec
        .source
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("?");
    let origin = if spec.priority {
        cat.hook_tag_priority
    } else {
        source
    };
    let mut tags = vec![origin];
    if !spec.enabled {
        tags.push(cat.hook_tag_disabled);
    }
    let events: Vec<&str> = spec.events.iter().map(|e| e.as_str()).collect();
    println!(
        "  {} [{}]",
        spec.name
            .if_supports_color(Stream::Stdout, |t| t.bold()),
        tags.join(", ")
    );
    println!("    {}", events.join(", "));
    if !spec.packages.is_empty() {
        println!("    packages: {}", spec.packages.join(", "));
    }
    if !spec.watch_libs.is_empty() {
        println!("    watch_libs: {}", spec.watch_libs.join(", "));
    }
    if let Some(desc) = &spec.description {
        println!("    {desc}");
    }
}

fn run_list(config: &AppConfig) -> Result<i32> {
    let cat = catalog();
    let Some(paths) = HookEngine::discover_paths(config) else {
        println!("{}", cat.hook_none_loaded);
        return Ok(0);
    };
    let engine = HookEngine::load(&paths);
    heading(cat.hook_list_header);
    println!(
        "  {}{}{}",
        cat.hook_label_priority_file,
        cat.colon_sep,
        paths.priority_file.display()
    );
    println!(
        "  {}{}{}",
        cat.hook_label_dir,
        cat.colon_sep,
        paths.hooks_dir.display()
    );
    print_load_errors(&engine);
    if engine.specs().is_empty() {
        println!("  {}", cat.hook_none_loaded);
        return Ok(0);
    }
    for spec in engine.specs() {
        print_hook(spec);
    }
    Ok(0)
}

fn run_check(args: &HookCheckArgs, config: &AppConfig) -> Result<i32> {
    let cat = catalog();
    let Some(paths) = HookEngine::discover_paths(config) else {
        println!("{}", cat.hook_none_loaded);
        return Ok(0);
    };
    let engine = HookEngine::load(&paths);
    print_load_errors(&engine);
    let specs: Vec<&HookSpec> = match &args.name {
        Some(name) => {
            let Some((_, spec)) = engine.find_spec(name) else {
                let msg = format_msg(cat.hook_not_found, &[("name", name.as_str())]);
                return Err(PakoError::Message(msg));
            };
            vec![spec]
        }
        None => engine
            .specs()
            .iter()
            .filter(|s| s.enabled && !s.watch_libs.is_empty())
            .collect(),
    };
    if specs.is_empty() {
        println!("  {}", cat.hook_check_none);
        return Ok(0);
    }
    let mut broken_any = false;
    for spec in specs {
        let broken = if spec.watch_libs.is_empty() {
            Vec::new()
        } else {
            check_libs(&spec.watch_libs)
        };
        if broken.is_empty() {
            println!(
                "  {} {}",
                tag_ok(),
                format_msg(cat.hook_check_ok, &[("name", spec.name.as_str())])
            );
        } else {
            broken_any = true;
            for item in broken {
                let binary = item.binary.display().to_string();
                let missing = item.missing.join(", ");
                println!(
                    "  {} {}",
                    tag_warn(),
                    format_msg(
                        cat.hook_check_broken,
                        &[("binary", binary.as_str()), ("missing", missing.as_str())]
                    )
                );
            }
        }
    }
    Ok(if broken_any { 1 } else { 0 })
}

fn run_one(args: &HookRunArgs, config: &AppConfig, global: &GlobalArgs) -> Result<i32> {
    let cat = catalog();
    let Some(event) = HookEvent::parse(&args.event) else {
        let msg = format_msg(cat.hook_invalid_event, &[("event", args.event.as_str())]);
        return Err(PakoError::Message(msg));
    };
    let Some(paths) = HookEngine::discover_paths(config) else {
        let msg = format_msg(cat.hook_not_found, &[("name", args.name.as_str())]);
        return Err(PakoError::Message(msg));
    };
    let engine = HookEngine::load(&paths);
    print_load_errors(&engine);
    if engine.find_spec(&args.name).is_none() {
        let msg = format_msg(cat.hook_not_found, &[("name", args.name.as_str())]);
        return Err(PakoError::Message(msg));
    }
    let ctx = HookRunContext {
        event,
        command: event.command_name().to_string(),
        exit_code: None,
        dry_run: global.dry_run,
        yes: global.yes,
        quiet: global.quiet,
        sudo_cmd: config.sudo.clone(),
        args: Vec::new(),
        diff: TransactionDiff::default(),
    };
    match engine.run_named(&args.name, &ctx)? {
        HookRunStatus::Ran | HookRunStatus::Skipped => Ok(0),
        HookRunStatus::Failed(_) => Ok(1),
    }
}

fn run_init(args: &HookInitArgs, config: &AppConfig) -> Result<i32> {
    let cat = catalog();
    let Some(path) = config.resolved_hooks_file() else {
        return Err(PakoError::Message(cat.hook_init_no_path.to_string()));
    };
    let shown = path.display().to_string();
    if path.exists() && !args.force {
        let msg = format_msg(cat.hook_init_exists, &[("path", shown.as_str())]);
        return Err(PakoError::Message(msg));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, STARTER_HOOKS_LUA)?;
    println!(
        "{}",
        format_msg(cat.hook_init_created, &[("path", shown.as_str())])
    );
    Ok(0)
}

/// Dispatch `pako hook <subcommand>`.
pub fn run(args: &HookArgs, config: &AppConfig, global: &GlobalArgs) -> Result<i32> {
    match &args.command {
        HookCommand::List => run_list(config),
        HookCommand::Check(check) => run_check(check, config),
        HookCommand::Run(run_args) => run_one(run_args, config, global),
        HookCommand::Init(init) => run_init(init, config),
    }
}
