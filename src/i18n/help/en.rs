//! English help copy.

use super::{HelpLocale, SubcmdHelp};

pub const EN_HELP: HelpLocale = HelpLocale {
    root_about: "A modern, intuitive CLI wrapper for paru, yay, and pacman on Arch Linux",
    usage_label: "Usage: ",
    commands_heading: "Commands:",
    arguments_heading: "Arguments:",
    options_heading: "Options:",
    help_flag: "Print help",
    version_flag: "Print version",
    help_subcmd_about: "Print this message or the help of the given subcommand(s)",
    help_subcmd_arg: "Subcommand path to print help for",
    global_args: &[
        ("backend", "Package manager backend to use (auto, paru, yay, pacman)"),
        ("lang", "Interface language (auto, en, zh)"),
        ("dry_run", "Print underlying commands without executing them"),
        ("quiet", "Suppress command preview and non-essential output"),
        ("verbose", "Show extra diagnostic details"),
        ("yes", "Pass --noconfirm to the backend (never bypasses the sync guard)"),
        ("no_hooks", "Skip running user Lua hooks for this invocation"),
    ],
    subcommands: &[
        SubcmdHelp {
            path: &["add"],
            about: "Install packages from repositories, the AUR, or local package files",
            args: &[
                ("packages", "Package names or local .pkg.tar.* file paths to install"),
                ("asdeps", "Mark installed packages as dependencies (--asdeps)"),
                ("asexplicit", "Mark installed packages as explicitly installed (--asexplicit)"),
                ("needed", "Skip packages that are already up to date (--needed)"),
                ("aur", "Target AUR packages only (paru/yay)"),
                ("repo", "Target official repositories only"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["remove"],
            about: "Remove installed packages (defaults to -Rs to prune unused dependencies)",
            args: &[
                ("packages", "Installed package names to remove"),
                ("no_deps", "Remove only the specified packages without pruning dependencies (-R)"),
                ("purge", "Also remove pacman .pacsave backup config files (-Rns; never touches user home configs)"),
                ("cascade", "Cascade-remove packages depending on the targets (-Rsc / -Rnsc)"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["sync"],
            about: "Refresh package sync databases (-Sy, like apt update) or file databases (--files -> -Fy)",
            args: &[
                ("force", "Force refresh all sync databases even if up to date (-Syy)"),
                ("files", "Refresh remote file databases instead of package databases (-Fy)"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["upgrade"],
            about: "Perform a full rolling system upgrade (-Syu, no package arguments)",
            args: &[
                ("refresh", "Force refresh sync databases before upgrading (-Syyu)"),
                ("devel", "Also upgrade VCS/development packages such as -git (paru/yay)"),
                ("aur", "Upgrade AUR packages only (paru/yay)"),
                ("repo", "Upgrade official repository packages only"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["update"],
            about: "Upgrade specified packages (repo packages run -Syu to prevent partial upgrades; --aur upgrades AUR packages only)",
            args: &[
                ("packages", "Package names to upgrade"),
                ("refresh", "Force refresh sync databases before upgrading (-Syyu)"),
                ("devel", "Also check VCS/development packages (paru/yay)"),
                ("aur", "Upgrade only the specified AUR packages without syncing repos (-S --aur)"),
                ("repo", "Target official repository packages only"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["search"],
            about: "Search official repositories, the AUR, or locally installed packages",
            args: &[
                ("query", "Search keywords or regular expressions"),
                ("local", "Search locally installed packages (-Qs)"),
                ("aur", "Search the AUR only (paru/yay)"),
                ("repo", "Search official repositories only"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["list"],
            about: "List locally installed packages (defaults to explicitly installed -Qe)",
            args: &[
                ("filter", "Case-insensitive local substring filter applied to output lines"),
                ("all", "List all installed packages (-Q)"),
                ("deps", "List packages installed as dependencies (-Qd)"),
                ("aur", "List foreign / AUR packages (-Qm)"),
                ("native", "List native official repository packages (-Qn)"),
                ("orphans", "List orphaned dependency packages (-Qdt)"),
                ("outdated", "List packages with available updates (-Qu)"),
            ],
        },
        SubcmdHelp {
            path: &["outdated"],
            about: "Check for installed packages with available updates (-Qu)",
            args: &[("extra", "Extra raw arguments forwarded to the backend after --")],
        },
        SubcmdHelp {
            path: &["info"],
            about: "Show package details (auto-detects local -Qi vs remote -Si)",
            args: &[
                ("package", "Package name to inspect"),
                ("local", "Force querying local installed package info (-Qi)"),
                ("remote", "Force querying remote sync database info (-Si)"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["graph"],
            about: "Display a package dependency tree via pactree",
            args: &[
                ("package", "Package name to graph"),
                ("reverse", "Show reverse dependencies (packages depending on this one)"),
                ("depth", "Limit dependency tree traversal depth"),
                ("unique", "List each dependency only once"),
            ],
        },
        SubcmdHelp {
            path: &["why"],
            about: "Explain why a package is installed (reverse dependency lookup)",
            args: &[
                ("package", "Installed package name to trace"),
                ("depth", "Limit reverse dependency tree depth"),
            ],
        },
        SubcmdHelp {
            path: &["files"],
            about: "List files owned by a package (-Ql / -Fl)",
            args: &[
                ("package", "Package name to inspect"),
                ("remote", "Query remote file databases instead of local packages (-Fl)"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["which"],
            about: "Find which package owns a file (-Qo / -F)",
            args: &[
                ("path", "File path or filename to look up"),
                ("remote", "Search remote file databases instead of local filesystem (-F)"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["verify"],
            about: "Verify integrity of installed package files (-Qk / -Qkk)",
            args: &[
                ("packages", "Optional package names to verify (defaults to all installed packages)"),
                ("thorough", "Perform thorough file property checks (-Qkk)"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["history"],
            about: "Show pacman install, upgrade, and removal history",
            args: &[
                ("filter", "Filter entries by case-insensitive package name substring"),
                ("limit", "Maximum number of recent entries to display"),
                ("action", "Filter by transaction type"),
                ("log_file", "Override path to pacman.log"),
            ],
        },
        SubcmdHelp {
            path: &["prune"],
            about: "Interactively remove orphaned packages (-Qdtq -> -Rns)",
            args: &[("extra", "Extra raw arguments forwarded to the backend after --")],
        },
        SubcmdHelp {
            path: &["store"],
            about: "Inspect or clean the package cache (alias: cache)",
            args: &[],
        },
        SubcmdHelp {
            path: &["store", "prune"],
            about: "Clean cached packages (-Sc / -Scc / paccache)",
            args: &[
                ("all", "Remove all cached packages and unused sync databases (-Scc)"),
                ("keep", "Keep the N most recent cached versions via paccache"),
                ("extra", "Extra raw arguments forwarded to the backend after --"),
            ],
        },
        SubcmdHelp {
            path: &["store", "status"],
            about: "Show package cache statistics",
            args: &[],
        },
        SubcmdHelp {
            path: &["doctor"],
            about: "Check backend, lock file, sync state, orphans, updates, and helper tools",
            args: &[],
        },
        SubcmdHelp {
            path: &["raw"],
            about: "Pass native arguments directly to the backend with smart privilege detection",
            args: &[
                ("sudo", "Force elevating privileges for this command"),
                ("no_sudo", "Force running without privilege elevation"),
                ("args", "Raw arguments passed verbatim to the underlying backend"),
            ],
        },
        SubcmdHelp {
            path: &["completion"],
            about: "Generate shell completion scripts (bash, zsh, fish, etc.)",
            args: &[("shell", "Target shell for completion script generation")],
        },
        SubcmdHelp {
            path: &["hook"],
            about: "Manage and run user Lua hooks",
            args: &[],
        },
        SubcmdHelp {
            path: &["hook", "list"],
            about: "List loaded Lua hooks and their triggers",
            args: &[],
        },
        SubcmdHelp {
            path: &["hook", "check"],
            about: "Scan watch_libs across hooks for missing shared libraries",
            args: &[("name", "Optional hook name to check (checks all hooks if omitted)")],
        },
        SubcmdHelp {
            path: &["hook", "run"],
            about: "Manually run a hook by name",
            args: &[
                ("name", "Registered hook name to execute"),
                ("event", "Event name to simulate (default: post_upgrade)"),
            ],
        },
        SubcmdHelp {
            path: &["hook", "init"],
            about: "Create a starter ~/.config/pako/hooks.lua file",
            args: &[("force", "Overwrite existing hooks.lua if it already exists")],
        },
    ],
};
