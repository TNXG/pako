//! Embedded Lua hook system for `pako`.

pub mod api;
pub mod diff;
pub mod libs;
pub mod lifecycle;
pub mod runtime;
pub mod types;

pub use diff::{parse_transaction_diff, PacmanLogSnapshot};
pub use libs::{
    check_binary_libs, check_libs, collect_elf_files, is_elf_file, parse_ldd_missing,
};
pub use lifecycle::run_with_hooks;
pub use runtime::{evaluate_trigger, HookEngine, HookPaths};
pub use types::*;

/// Starter `~/.config/pako/hooks.lua` written by `pako hook init`.
pub const STARTER_HOOKS_LUA: &str = r#"-- pako user hooks
--
-- Hooks are registered with pako.hook { ... }.
-- The priority file (~/.config/pako/hooks.lua) loads first; scripts in
-- ~/.config/pako/hooks/*.lua load afterwards in filename order.
-- When two hooks share a name, the first registration wins.
--
-- Global events: pre_upgrade/post_upgrade, pre_add/post_add,
-- pre_update/post_update, pre_remove/post_remove, pre_prune/post_prune,
-- pre_sync/post_sync, pre_raw/post_raw.
--
-- Helpers on the global `pako` table:
--   pako.exec(cmd, opts)         run a shell string or { prog, args... }
--   pako.check_libs(path_or_list) report ELF binaries with missing shared libs
--   pako.confirm(prompt, opts)   ask the user (returns bool)
--   pako.info/warn/error(msg)    print diagnostics
--   pako.exists(path), pako.home(), pako.env(key)

-- Example: warn about binaries with missing shared libraries after an upgrade.
-- Useful for checking Caelestia / Quickshell SONAME breakage.
-- pako.hook {
--   name = "check-caelestia-libs",
--   description = "Report binaries with missing shared libraries",
--   on = { "post_upgrade", "post_add" },
--   watch_libs = { "/usr/bin/quickshell", "/usr/lib/caelestia" },
--   match = "any",
--   on_error = "warn",
--   run = function(ctx)
--     for _, entry in ipairs(ctx.broken_libs) do
--       pako.warn(entry.binary .. " missing: " .. table.concat(entry.missing, ", "))
--     end
--   end,
-- }

-- Example: restart a user service after a package upgrade.
-- pako.hook {
--   name = "restart-quickshell",
--   on = "post_upgrade",
--   packages = "quickshell",
--   run = function(ctx)
--     if ctx.has_upgraded("quickshell") then
--       pako.exec({ "systemctl", "--user", "restart", "quickshell.service" })
--     end
--   end,
-- }
"#;
