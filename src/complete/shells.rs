//! Enhance clap-generated shell completion scripts with dynamic package rules.

const ZSH_HELPERS: &str = r#"_pako_complete_list() { local kind="$1"; local -a items; items=(${(f)"$(pako __complete "$kind" "$PREFIX" 2>/dev/null)"}); compadd -a -- items; }
_pako_complete_add() { _pako_complete_list repo; _files -g '*.pkg.tar.*'; }
_pako_complete_installed() { _pako_complete_list installed; }
_pako_complete_repo() { _pako_complete_list repo; }
_pako_complete_update() { if (( ${words[(I)--aur]} )); then _pako_complete_list foreign; else _pako_complete_list installed; fi; }
_pako_complete_info() { if (( ${words[(I)--local]} )); then _pako_complete_list installed; elif (( ${words[(I)--remote]} )); then _pako_complete_list repo; else _pako_complete_list all; fi; }
_pako_complete_files() { if (( ${words[(I)--remote]} )); then _pako_complete_list repo; else _pako_complete_list installed; fi; }
_pako_complete_which() { if (( ! ${words[(I)--remote]} )); then _files; fi; }
_pako_complete_help() { local prev="${words[CURRENT-1]}"; if [[ "$prev" == "store" || "$prev" == "cache" ]]; then _pako_complete_list store-subcommands; elif [[ "$prev" == "hook" || "$prev" == "hooks" ]]; then _pako_complete_list hook-subcommands; else _pako_complete_list subcommands; fi; }
_pako_complete_hooks() { _pako_complete_list hooks; }
_pako_complete_hook_events() { _pako_complete_list hook-events; }
_pako_complete_backend() { local -a items=(auto paru yay pacman); compadd -a -- items; }
_pako_complete_lang() { local -a items=(auto en zh); compadd -a -- items; }
"#;

/// Enhances the clap-generated Zsh completion script.
pub fn enhance_zsh(base: &str) -> String {
    let mut out = String::with_capacity(base.len() + ZSH_HELPERS.len() + 1024);
    let mut inserted_helpers = false;
    let mut current_cmd: Option<&str> = None;
    let mut skip_branch = false;
    let mut skip_fn = false;

    for line in base.lines() {
        let trimmed = line.trim();
        if skip_fn {
            if trimmed == "}" {
                skip_fn = false;
            }
            continue;
        }
        if skip_branch {
            if trimmed == ";;" {
                skip_branch = false;
            }
            continue;
        }
        if trimmed == "(__complete)" {
            skip_branch = true;
            continue;
        }
        if trimmed.contains("_pako__subcmd____complete_commands") {
            skip_fn = true;
            continue;
        }
        if trimmed.starts_with("'__complete:") {
            continue;
        }
        if !inserted_helpers && trimmed == "autoload -U is-at-least" {
            out.push_str(line);
            out.push('\n');
            out.push_str(ZSH_HELPERS);
            inserted_helpers = true;
            continue;
        }

        if trimmed == "esac" {
            current_cmd = None;
        } else if let Some(inner) = trimmed
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
        {
            if !inner.is_empty()
                && inner
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '|'))
            {
                current_cmd = Some(inner);
            }
        }

        let mut updated = line
            .replace(":BACKEND:_default'", ":BACKEND:_pako_complete_backend'")
            .replace(":EVENT:_default'", ":EVENT:_pako_complete_hook_events'")
            .replace(":LANG:_default'", ":LANG:_pako_complete_lang'")
            .replace(":LOG_FILE:_default'", ":LOG_FILE:_files'");

        if let Some(cmd) = current_cmd {
            let mut stripped = updated.trim_end();
            if let Some(no_slash) = stripped.strip_suffix('\\') {
                stripped = no_slash.trim_end();
            }
            let is_positional = (stripped.ends_with(":_default'")
                || stripped.ends_with(":_files'"))
                && stripped
                    .strip_prefix('\'')
                    .is_some_and(|rest| rest.starts_with(':') || rest.starts_with("*:"));
            let is_raw_passthrough = stripped.contains("::extra") || stripped.contains("::args");
            if is_positional && !is_raw_passthrough {
                if let Some(action) = zsh_action(cmd, stripped) {
                    if let Some((pos, len)) = updated
                        .rfind(":_default'")
                        .map(|p| (p, ":_default'".len()))
                        .or_else(|| updated.rfind(":_files'").map(|p| (p, ":_files'".len())))
                    {
                        updated.replace_range(pos..pos + len, action);
                    }
                }
            }
        }
        out.push_str(&updated);
        out.push('\n');
    }

    if !inserted_helpers {
        out.push_str(ZSH_HELPERS);
    }
    out
}

fn zsh_action(cmd: &str, line: &str) -> Option<&'static str> {
    let packages = line.contains("packages");
    let package = line.contains("package");
    match cmd {
        "add" | "a" | "i" | "install" if packages => Some(":_pako_complete_add'"),
        "remove" | "rm" | "un" | "uninstall" if packages => {
            Some(":_pako_complete_installed'")
        }
        "update" if packages => Some(":_pako_complete_update'"),
        "info" | "show" | "view" if package => Some(":_pako_complete_info'"),
        "graph" | "why" if package => Some(":_pako_complete_installed'"),
        "verify" if packages => Some(":_pako_complete_installed'"),
        "list" | "ls" if line.contains("filter") => Some(":_pako_complete_installed'"),
        "files" if package => Some(":_pako_complete_files'"),
        "which" | "owner" if line.contains("path") => Some(":_pako_complete_which'"),
        "help" if line.contains("subcommand") => Some(":_pako_complete_help'"),
        "check" | "run" if line.contains("name") => Some(":_pako_complete_hooks'"),
        _ => None,
    }
}

const BASH_DYNAMIC: &str = r#"_pako_dynamic() {
    local cur="${COMP_WORDS[COMP_CWORD]}" prev=""
    (( COMP_CWORD > 0 )) && prev="${COMP_WORDS[COMP_CWORD-1]}"
    case "$prev" in
        --backend) COMPREPLY=( $(compgen -W "auto paru yay pacman" -- "$cur") ); return 0 ;;
        --event) COMPREPLY=( $(pako __complete hook-events "$cur" 2>/dev/null) ); return 0 ;;
        --lang) COMPREPLY=( $(compgen -W "auto en zh" -- "$cur") ); return 0 ;;
        --log-file) COMPREPLY=( $(compgen -f -- "$cur") ); return 0 ;;
    esac
    local sub="" i w skip=0
    for (( i=1; i<COMP_CWORD; i++ )); do
        w="${COMP_WORDS[i]}"
        if (( skip )); then skip=0; continue; fi
        case "$w" in
            --backend|--lang) skip=1 ;;
            -*) ;;
            *) sub="$w"; break ;;
        esac
    done
    if [[ -z "$sub" || "$cur" == -* ]]; then _pako "$@"; return 0; fi
    local words=" ${COMP_WORDS[*]} " kind
    case "$sub" in
        add|a|i|install)
            COMPREPLY=( $(pako __complete repo "$cur" 2>/dev/null) $(compgen -f -X '!*.pkg.tar.*' -- "$cur") ); return 0 ;;
        remove|rm|un|uninstall|graph|why|verify|list|ls)
            COMPREPLY=( $(pako __complete installed "$cur" 2>/dev/null) ); return 0 ;;
        update)
            kind=installed; [[ "$words" == *" --aur "* ]] && kind=foreign
            COMPREPLY=( $(pako __complete "$kind" "$cur" 2>/dev/null) ); return 0 ;;
        info|show|view)
            if [[ "$words" == *" --local "* ]]; then kind=installed
            elif [[ "$words" == *" --remote "* ]]; then kind=repo
            else kind=all; fi
            COMPREPLY=( $(pako __complete "$kind" "$cur" 2>/dev/null) ); return 0 ;;
        files)
            kind=installed; [[ "$words" == *" --remote "* ]] && kind=repo
            COMPREPLY=( $(pako __complete "$kind" "$cur" 2>/dev/null) ); return 0 ;;
        which|owner)
            if [[ "$words" != *" --remote "* ]]; then COMPREPLY=( $(compgen -f -- "$cur") ); else COMPREPLY=(); fi
            return 0 ;;
        hook|hooks)
            local sub2="" j=1
            for (( ; j<COMP_CWORD; j++ )); do
                w="${COMP_WORDS[j]}"
                [[ "$w" == "hook" || "$w" == "hooks" ]] && { j=$((j+1)); break; }
            done
            for (( ; j<COMP_CWORD; j++ )); do
                case "${COMP_WORDS[j]}" in -*) continue ;; *) sub2="${COMP_WORDS[j]}"; break ;; esac
            done
            if [[ "$sub2" == "run" || "$sub2" == "check" ]]; then
                COMPREPLY=( $(pako __complete hooks "$cur" 2>/dev/null) ); return 0
            fi
            _pako "$@"; return 0 ;;
        help)
            if [[ "$prev" == "store" || "$prev" == "cache" ]]; then kind=store-subcommands
            elif [[ "$prev" == "hook" || "$prev" == "hooks" ]]; then kind=hook-subcommands
            else kind=subcommands; fi
            COMPREPLY=( $(pako __complete "$kind" "$cur" 2>/dev/null) ); return 0 ;;
        *) _pako "$@"; return 0 ;;
    esac
}
if [[ "${BASH_VERSINFO[0]}" -eq 4 && "${BASH_VERSINFO[1]}" -ge 4 || "${BASH_VERSINFO[0]}" -gt 4 ]]; then
    complete -F _pako_dynamic -o nosort -o bashdefault -o default pako
else
    complete -F _pako_dynamic -o bashdefault -o default pako
fi
"#;

/// Enhances the clap-generated Bash completion script.
pub fn enhance_bash(base: &str) -> String {
    let mut out = String::with_capacity(base.len() + BASH_DYNAMIC.len() + 1);
    let mut skip_until_semi = false;
    let mut skip_indent: Option<usize> = None;
    for line in base.lines() {
        let trimmed = line.trim();
        let indent = line.len() - line.trim_start().len();
        if let Some(target) = skip_indent {
            if trimmed == ";;" && indent == target {
                skip_indent = None;
            }
            continue;
        }
        if skip_until_semi {
            if trimmed == ";;" {
                skip_until_semi = false;
            }
            continue;
        }
        if trimmed == "pako,__complete)" {
            skip_until_semi = true;
            continue;
        }
        if trimmed == "pako__subcmd____complete)" {
            skip_indent = Some(indent + 4);
            continue;
        }
        if line.contains("opts=\"") {
            out.push_str(&line.replace(" __complete ", " "));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out.push_str(BASH_DYNAMIC);
    out
}

const FISH_RULES: &str = r#"complete -c pako -l backend -f -a "auto paru yay pacman"
complete -c pako -l lang -f -a "auto en zh"
complete -c pako -n "__fish_pako_using_subcommand history" -l log-file -r -F
complete -c pako -n "__fish_pako_using_subcommand add a i install" -a '(pako __complete repo (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand remove rm un uninstall graph why verify list ls" -f -a '(pako __complete installed (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand update; and __fish_seen_argument -l aur" -f -a '(pako __complete foreign (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand update; and not __fish_seen_argument -l aur" -f -a '(pako __complete installed (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand info show view; and __fish_seen_argument -l local" -f -a '(pako __complete installed (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand info show view; and __fish_seen_argument -l remote" -f -a '(pako __complete repo (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand info show view; and not __fish_seen_argument -l local; and not __fish_seen_argument -l remote" -f -a '(pako __complete all (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand files; and __fish_seen_argument -l remote" -f -a '(pako __complete repo (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand files; and not __fish_seen_argument -l remote" -f -a '(pako __complete installed (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand which owner; and not __fish_seen_argument -l remote" -F
complete -c pako -n "__fish_pako_using_subcommand help" -f -a '(pako __complete subcommands (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand hook hooks; and __fish_seen_subcommand_from run check" -f -a '(pako __complete hooks (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand hook hooks; and __fish_seen_subcommand_from run" -l event -r -f -a '(pako __complete hook-events (commandline -ct) 2>/dev/null)'
complete -c pako -n "__fish_pako_using_subcommand help; and __fish_seen_subcommand_from hook hooks" -f -a '(pako __complete hook-subcommands (commandline -ct) 2>/dev/null)'
"#;

/// Enhances the clap-generated Fish completion script.
pub fn enhance_fish(base: &str) -> String {
    let mut out = String::with_capacity(base.len() + FISH_RULES.len() + 1);
    for line in base.lines() {
        if line.contains("-a \"__complete\"")
            || line.contains("__fish_pako_using_subcommand __complete")
        {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(FISH_RULES);
    out
}
