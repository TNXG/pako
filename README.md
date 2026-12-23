# pako

[English](README.md) | [简体中文](README.zh-CN.md)

**A friendlier command-line frontend for `paru`, `yay`, and `pacman` on Arch Linux.**

Instead of memorizing cryptic flags like `-Syu`, `-Qdtq`, or `-Rns`, use simple, readable commands like `pako add`, `pako upgrade`, and `pako prune`. `pako` automatically picks `paru`, `yay`, or `pacman` depending on what you have installed, and shows you the exact underlying command before running it.

## Why pako?

- **Easy to remember** — Clean commands with intuitive aliases (`pako i`, `pako rm`, `pako up`, `pako s`).
- **Transparent** — Prints the exact `paru` / `yay` / `pacman` command it runs, or use `-n` / `--dry-run` to preview without changing anything.
- **Safer on Arch** — Helps you avoid accidental partial upgrades when syncing databases or updating single packages.
- **Built for daily use** — Check update history, find orphaned packages, inspect cache size, and diagnose common issues with `pako doctor`.
- **Embedded Lua hooks & SONAME guard** — Statically bundles Lua 5.4 (zero runtime `liblua.so` dependency) so you can automatically detect broken shared libraries and rebuild non-pacman software after rolling upgrades.
- **Bilingual** — Supports English and Simplified Chinese out of the box (follows your system locale by default).

## Installation

### Prebuilt binary (recommended)

Install the latest release with the installer script:

```bash
curl -fsSL https://raw.githubusercontent.com/TNXG/pako/main/install.sh | bash
```

Install a specific release, or choose the install directory:

```bash
curl -fsSL https://raw.githubusercontent.com/TNXG/pako/main/install.sh | bash -s -- --version v0.1.0 --dir ~/.local/bin
```

The script verifies `SHA256SUMS` before installing. On Arch Linux you can also install the prebuilt pacman package:

```bash
curl -fsSL https://raw.githubusercontent.com/TNXG/pako/main/install.sh | bash -s -- --pacman
```

Or download the package and install it manually:

```bash
curl -fLO https://github.com/TNXG/pako/releases/download/v0.1.0/pako-0.1.0-1-x86_64.pkg.tar.zst
sudo pacman -U pako-0.1.0-1-x86_64.pkg.tar.zst
```

### mise

Install and track the latest GitHub release with [mise](https://mise.jdx.dev/):

```bash
mise use -g github:TNXG/pako         # install globally
mise use github:TNXG/pako            # add to the current project (mise.toml)
mise use -g github:TNXG/pako@0.1.0   # pin a specific version
```

### Build from source

Make sure you have Rust (`cargo`) installed, then build from source:

```bash
cargo build --release
install -Dm755 target/release/pako ~/.local/bin/pako
```

Make sure `~/.local/bin` is in your `PATH`.

### Optional Tools

Some commands work best with optional Arch tools:

- **`paru` or `yay`** — Needed for AUR packages and `--devel` updates.
- **`pacman-contrib`** — Provides `pactree` (for `pako graph` and `pako why`) and `paccache` (for `pako store prune --keep <N>`).

## Quick Start

```bash
pako upgrade          # Update your whole system
pako add firefox git  # Install packages
pako search neovim    # Search official repos and the AUR
pako remove firefox   # Remove a package and its unused dependencies
pako prune            # Clean up orphaned packages
pako doctor           # Check if everything looks healthy
```

## Common Commands

### Install & Remove

| Command | Aliases | What it does |
| --- | --- | --- |
| `pako add <pkg...>` | `a`, `i`, `install` | Install packages from repos, the AUR, or local `.pkg.tar.*` files |
| `pako remove <pkg...>` | `rm`, `un`, `uninstall` | Remove packages and unused dependencies |

Useful options:

```bash
pako add foo --aur              # Install from AUR only
pako add foo --repo             # Install from official repos only
pako add foo --needed           # Skip if already up to date
pako add foo --asdeps           # Mark as a dependency
pako remove foo --no-deps       # Remove only this package, keep dependencies
pako remove foo --purge         # Also remove .pacsave backup configs
pako remove foo --cascade       # Also remove packages that depend on it
```

### Sync & Upgrade

| Command | Aliases | What it does |
| --- | --- | --- |
| `pako sync` | — | Refresh package databases (add `--files` to refresh file databases, `-f` to force refresh) |
| `pako upgrade` | `up` | Perform a full system upgrade |
| `pako update <pkg...>` | — | Upgrade specific packages |

Useful options:

```bash
pako upgrade --devel            # Also update -git / VCS packages (paru/yay)
pako upgrade --aur              # Upgrade AUR packages only
pako upgrade --repo             # Upgrade official repo packages only
pako update foo-git --aur       # Upgrade a single AUR package without syncing repos
```

> **Note about partial upgrades on Arch:**
> If you run `pako sync` without upgrading afterward, `pako` remembers that and will ask for confirmation before running remote installs or searches, so you don't accidentally cause a partial upgrade. Running `pako upgrade` clears the warning. (Even `-y` / `--yes` will not skip this prompt.)
>
> Likewise, running `pako update <pkg>` for an official repo package performs a full system upgrade to keep your system consistent.

### Search & Inspect

| Command | Aliases | What it does |
| --- | --- | --- |
| `pako search <query>` | `s`, `find` | Search repos and AUR (use `-l` / `--local` for installed packages) |
| `pako list [filter]` | `ls` | List installed packages (defaults to explicitly installed) |
| `pako outdated` | `check` | List installed packages with available updates |
| `pako info <pkg>` | `show`, `view` | Show package details (auto-detects local vs remote) |
| `pako graph <pkg>` | — | Show the dependency tree (`-r` for reverse, `-d <N>` for depth, `-u` for unique) |
| `pako why <pkg>` | — | Show why a package is installed |
| `pako files <pkg>` | — | List files owned by a package (add `--remote` to query remote databases) |
| `pako which <path>` | `owner` | Find which package owns a file (add `--remote` to search remote databases) |
| `pako verify [pkg...]` | — | Check installed package file integrity (`-k` / `--thorough` for full property checks) |
| `pako history [filter]` | — | Show recent install, upgrade, and removal history |

Examples:

```bash
pako list --orphans             # Show orphaned dependencies
pako list --aur                 # Show installed AUR / foreign packages
pako list --outdated            # Show packages with updates
pako list vim                   # Filter installed packages by name
pako history --limit 50         # Show the last 50 transactions
pako history --action removed   # Show only removed packages
```

### Cleanup & Utilities

| Command | Aliases | What it does |
| --- | --- | --- |
| `pako prune` | — | Remove orphaned packages interactively |
| `pako store status` | `cache status` | Show package cache statistics |
| `pako store prune` | `cache prune` | Clean cached packages (`--all` to wipe all caches, `--keep <N>` to keep N versions) |
| `pako doctor` | — | Check backend, lock file, sync status, orphans, updates, helper tools, and Lua hook / `watch_libs` health |
| `pako raw <args...>` | — | Pass native arguments straight to the backend (with smart `sudo` handling) |
| `pako completion <shell>` | — | Generate shell completion scripts (`bash`, `zsh`, `fish`, etc.) |
| `pako hook <subcommand>` | `hooks` | Manage user Lua hooks: `list` loaded hooks, `check` `watch_libs` for broken shared libraries, `run <name> [--event <event>]`, and `init` a starter `hooks.lua` (`-f` to overwrite) |

Need to pass an extra flag directly to `paru`, `yay`, or `pacman`? Put it after `--`:

```bash
pako add foo -- --overwrite '*'
pako raw -- -Qi firefox
```

## Global Options

You can put these before or after any command:

| Option | Description |
| --- | --- |
| `--backend <name>` | Choose backend: `auto`, `paru`, `yay`, or `pacman` (env: `PAKO_BACKEND`) |
| `--lang <lang>` | Choose language: `auto`, `en`, or `zh` (env: `PAKO_LANG`) |
| `-n`, `--dry-run` | Print the command without running it |
| `-q`, `--quiet` | Hide command preview and extra output |
| `-v`, `--verbose` | Show extra diagnostic details |
| `-y`, `--yes` | Automatically answer yes to backend prompts (`--noconfirm`) |
| `--no-hooks` | Skip running user Lua hooks for this invocation (env: `PAKO_NO_HOOKS=1`) |

## User Lua Hooks

`pako` embeds Lua 5.4 statically (`vendored`, no runtime `liblua.so` dependency) to run user scripts before or after transactional commands (`add`, `remove`, `update`, `sync`, `upgrade`, `prune`, `raw`). Scripts live in **two locations**:

1. `~/.config/pako/hooks.lua` — highest priority, loaded first (override via `hooks_file` or `PAKO_HOOKS_FILE`).
2. `~/.config/pako/hooks/*.lua` — loaded next in sorted filename order (override via `hooks_dir` or `PAKO_HOOKS_DIR`).

Both directories are added to Lua's `package.path` so you can `require(...)` shared helpers. If two scripts register the same hook `name`, the higher-priority registration wins.

```bash
pako hook init                  # Create a starter ~/.config/pako/hooks.lua (-f to overwrite)
pako hook list                  # Show loaded hooks, priorities, events, and filters
pako hook check                 # Scan watch_libs across hooks for missing .so files
pako hook run my-hook --dry-run # Manually test a hook without executing pako.exec
```

### Example: Auto-Rebuild on SONAME Breakage

```lua
-- ~/.config/pako/hooks.lua
pako.hook({
  name = "caelestia-rebuild",
  description = "Rebuild Caelestia Shell when shared library SONAME breaks",
  on = { "post_upgrade", "post_add", "post_update" },
  packages = { "protobuf", "abseil-cpp", "qt6-*", "quickshell*" },
  watch_libs = { "/usr/lib/qt6/qml/Caelestia" }, -- ELF + LC_ALL=C ldd scan
  match = "any",                                 -- "any" | "all" | "always"
  run = function(ctx)
    if #ctx.broken_libs == 0 and not ctx.has_upgraded("protobuf") then
      return
    end
    local res = pako.exec({ "~/caelestia/update.sh", "--source" })
    if not res.ok then error("rebuild failed: exit " .. res.code) end
  end,
})
```

### Hook API Reference

- **`pako.hook(spec)` fields**: `name`, `run(ctx)`, `on` (`pre_`/`post_` × `upgrade`/`add`/`update`/`remove`/`prune`/`sync`/`raw`), optional `description`, `packages` (glob patterns matched against real `/var/log/pacman.log` diff), `watch_libs` (files/dirs checked for missing `.so` via `ldd`; also audited by `pako doctor`), `match` (`"any"` default, `"all"`, `"always"`), `on_error` (`"abort"` default for `pre_*`, `"warn"` default for `post_*`), `run_on_failure` (`false` default), `enabled` (`true` default).
- **`ctx` fields**: `event`, `command`, `exit_code`, `dry_run`, `yes`, `args`, `installed` (`{name, version}`), `upgraded` / `downgraded` (`{name, old_version, new_version}`), `removed` (`{name, version}`), `changed` (deduplicated names), `broken_libs` (`{binary, missing}`), plus glob helpers `ctx.has_changed/has_upgraded/has_installed/has_removed/has_downgraded(pattern)`.
- **`pako.*` helpers**: `pako.exec(cmd, opts?)` (string via `sh -c` or `{ prog, ... }`; streams live TTY and prints preview by default, respects `--dry-run`, supports `{ capture, sudo, cwd, env }`, returns `{ ok, code, stdout, stderr, dry_run }`), `pako.check_libs(paths)`, `pako.confirm(prompt, opts?)`, `pako.info/warn/error(msg)`, `pako.exists(path)`, `pako.home()`, `pako.env(key)`.

Skip hooks globally with `--no-hooks`, `PAKO_NO_HOOKS=1`, or `hooks_enabled = false`.

## Shell Completion

Generate dynamic Tab completions for your shell (completes repo, installed, and AUR packages, local `.pkg.tar.*` files, plus registered Lua hook names for `pako hook run/check <TAB>` and `--event <TAB>`):

```bash
# Zsh
pako completion zsh > "${ZDOTDIR:-$HOME}/.zfunc/_pako"

# Bash
pako completion bash > ~/.local/share/bash-completion/completions/pako

# Fish
pako completion fish > ~/.config/fish/completions/pako.fish
```

## Configuration

`pako` works fine with no config file. If you want to customize defaults, create `~/.config/pako/config.toml`:

```toml
# Backend to use: "auto", "paru", "yay", or "pacman"
backend = "auto"

# Auto-detection priority
backend_order = ["paru", "yay", "pacman"]

# Privilege escalation command (can also be set via PAKO_SUDO)
sudo = "sudo"

# Print the underlying command before running it
show_command = true

# Pass --needed by default when installing packages
default_needed = false

# Interface language: "auto", "en", or "zh"
lang = "auto"

# Path to pacman log file
pacman_log = "/var/log/pacman.log"

# Enable or disable user Lua hooks
hooks_enabled = true

# Highest-priority hook file (default: ~/.config/pako/hooks.lua)
# hooks_file = "~/.config/pako/hooks.lua"

# Hooks directory for *.lua scripts (default: ~/.config/pako/hooks)
# hooks_dir = "~/.config/pako/hooks"
```

Command-line flags always override environment variables (`PAKO_BACKEND`, `PAKO_LANG`, `PAKO_SUDO`, `PAKO_NO_HOOKS`, `PAKO_HOOKS_FILE`, `PAKO_HOOKS_DIR`), which override the config file.

## License

[MIT + NO CLAUDE (MITNC-1.0)](LICENSE) — MIT-style terms for everyone except Anthropic, PBC and its affiliates.
