//! Localization of clap `--help` output for every subcommand and built-in flag.

mod en;
mod zh_cn;

use clap::{Arg, ArgAction, Command};

use super::Locale;

pub struct HelpLocale {
    pub root_about: &'static str,
    pub usage_label: &'static str,
    pub commands_heading: &'static str,
    pub arguments_heading: &'static str,
    pub options_heading: &'static str,
    pub help_flag: &'static str,
    pub version_flag: &'static str,
    pub help_subcmd_about: &'static str,
    pub help_subcmd_arg: &'static str,
    pub global_args: &'static [(&'static str, &'static str)],
    pub subcommands: &'static [SubcmdHelp],
}

pub struct SubcmdHelp {
    pub path: &'static [&'static str],
    pub about: &'static str,
    pub args: &'static [(&'static str, &'static str)],
}

pub fn spec_for(locale: Locale) -> &'static HelpLocale {
    match locale {
        Locale::En => &en::EN_HELP,
        Locale::ZhCn => &zh_cn::ZH_CN_HELP,
    }
}

/// Localize the entire clap command tree for the given locale.
pub fn localize_command(mut cmd: Command, locale: Locale) -> Command {
    let spec = spec_for(locale);
    cmd = cmd.about(spec.root_about);

    for &(id, help) in spec.global_args {
        if cmd.get_arguments().any(|a| a.get_id() == id) {
            cmd = cmd.mut_arg(id, |a| a.help(help));
        }
    }

    for entry in spec.subcommands {
        cmd = apply_entry(cmd, entry);
    }

    apply_chrome(cmd, spec, true)
}

/// Print localized help for the given subcommand path under `root`.
/// Returns false when any segment in `path` is unknown.
pub fn print_localized_help(root: &mut Command, path: &[&str]) -> bool {
    root.build();
    let mut current = root;
    for name in path {
        match current
            .get_subcommands_mut()
            .find(|s| s.get_name() == *name || s.get_all_aliases().any(|a| a == *name))
        {
            Some(sub) => current = sub,
            None => return false,
        }
    }
    current.print_help().is_ok()
}

fn apply_entry(cmd: Command, entry: &SubcmdHelp) -> Command {
    let Some((first, rest)) = entry.path.split_first() else {
        return cmd;
    };
    if !cmd.get_subcommands().any(|s| s.get_name() == *first) {
        return cmd;
    }
    cmd.mut_subcommand(*first, |mut sub| {
        if rest.is_empty() {
            sub = sub.about(entry.about);
            for &(id, help) in entry.args {
                if sub.get_arguments().any(|a| a.get_id() == id) {
                    sub = sub.mut_arg(id, |a| a.help(help));
                }
            }
        } else {
            sub = apply_entry(
                sub,
                &SubcmdHelp {
                    path: rest,
                    about: entry.about,
                    args: entry.args,
                },
            );
        }
        sub
    })
}

fn apply_chrome(mut cmd: Command, spec: &HelpLocale, is_root: bool) -> Command {
    cmd = cmd.disable_help_flag(true).arg(
        Arg::new("help")
            .short('h')
            .long("help")
            .action(ArgAction::Help)
            .help(spec.help_flag),
    );

    if is_root {
        cmd = cmd.disable_version_flag(true).arg(
            Arg::new("version")
                .short('V')
                .long("version")
                .action(ArgAction::Version)
                .help(spec.version_flag),
        );
    }

    if cmd.has_subcommands() {
        let names: Vec<String> = cmd
            .get_subcommands()
            .map(|s| s.get_name().to_string())
            .collect();
        for name in names {
            cmd = cmd.mut_subcommand(name, |sub| apply_chrome(sub, spec, false));
        }

        let mut help_cmd = Command::new("help")
            .about(spec.help_subcmd_about)
            .disable_help_flag(true)
            .arg(
                Arg::new("subcommand")
                    .num_args(0..)
                    .value_name("SUBCOMMAND")
                    .help(spec.help_subcmd_arg),
            )
            .arg(
                Arg::new("help")
                    .short('h')
                    .long("help")
                    .action(ArgAction::Help)
                    .help(spec.help_flag),
            );
        let tpl = build_template(&help_cmd, spec);
        help_cmd = help_cmd.help_template(tpl);
        cmd = cmd.disable_help_subcommand(true).subcommand(help_cmd);
    }

    let tpl = build_template(&cmd, spec);
    cmd.help_template(tpl)
}

fn build_template(cmd: &Command, spec: &HelpLocale) -> String {
    let mut tpl = format!(
        "{{before-help}}{{about-with-newline}}\n{}{}\n",
        spec.usage_label, "{usage}"
    );
    if cmd.has_subcommands() {
        tpl.push_str(&format!("\n{}\n{{subcommands}}\n", spec.commands_heading));
    }
    if cmd.get_positionals().next().is_some() {
        tpl.push_str(&format!("\n{}\n{{positionals}}\n", spec.arguments_heading));
    }
    tpl.push_str(&format!("\n{}\n{{options}}\n", spec.options_heading));
    tpl.push_str("{after-help}");
    tpl
}
