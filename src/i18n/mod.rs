//! Internationalization support (English / Simplified Chinese).

pub mod en;
pub mod help;
pub mod zh_cn;

use std::sync::atomic::{AtomicU8, Ordering};

use crate::error::{PakoError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    ZhCn,
}

impl Locale {
    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::ZhCn => "zh-CN",
        }
    }

    /// Parse an explicit user value: "en", "en-us", "en_US", "zh", "zh-cn", "zh_CN", etc.
    /// Returns Ok(None) for "auto" or empty; Err(PakoError::InvalidLang(...)) for unknown values.
    pub fn parse_selector(raw: &str) -> Result<Option<Self>> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
            return Ok(None);
        }
        let norm = trimmed.to_ascii_lowercase().replace('_', "-");
        if norm == "en" || norm.starts_with("en-") {
            return Ok(Some(Locale::En));
        }
        if norm == "zh" || norm.starts_with("zh-") {
            return Ok(Some(Locale::ZhCn));
        }
        Err(PakoError::InvalidLang(trimmed.to_string()))
    }

    /// Detect from POSIX locale string (e.g. "zh_CN.UTF-8" -> ZhCn, anything else -> En).
    pub fn from_posix(raw: &str) -> Self {
        let norm = raw.trim().to_ascii_lowercase().replace('_', "-");
        if norm == "zh" || norm.starts_with("zh-") {
            Locale::ZhCn
        } else {
            Locale::En
        }
    }
}

static ACTIVE: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Locale {
    match ACTIVE.load(Ordering::Relaxed) {
        1 => Locale::ZhCn,
        _ => Locale::En,
    }
}

pub fn set_locale(locale: Locale) {
    let v = match locale {
        Locale::En => 0,
        Locale::ZhCn => 1,
    };
    ACTIVE.store(v, Ordering::Relaxed);
}

pub fn catalog() -> &'static Catalog {
    catalog_for(current())
}

pub fn catalog_for(locale: Locale) -> &'static Catalog {
    match locale {
        Locale::En => &en::EN,
        Locale::ZhCn => &zh_cn::ZH_CN,
    }
}

/// Pure testable locale resolution.
/// Precedence: cli_lang > pako_lang_env > config_lang > LC_ALL > LC_MESSAGES > LANG > En.
pub fn resolve_locale(
    cli_lang: Option<&str>,
    pako_lang_env: Option<&str>,
    config_lang: Option<&str>,
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> Result<Locale> {
    for raw in [cli_lang, pako_lang_env, config_lang].into_iter().flatten() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
            continue;
        }
        if let Some(locale) = Locale::parse_selector(trimmed)? {
            return Ok(locale);
        }
    }
    for raw in [lc_all, lc_messages, lang].into_iter().flatten() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
            continue;
        }
        return Ok(Locale::from_posix(trimmed));
    }
    Ok(Locale::En)
}

/// Detect fallback locale from POSIX environment variables only (never fails).
pub fn fallback_posix_locale(
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> Locale {
    for raw in [lc_all, lc_messages, lang].into_iter().flatten() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
            continue;
        }
        return Locale::from_posix(trimmed);
    }
    Locale::En
}

/// Helper to pre-extract `--lang <val>` or `--lang=<val>` from raw argv before `Cli::parse()`,
/// so `--help` output is localized immediately.
pub fn extract_cli_lang_from_args<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let s = arg.as_ref();
        if s == "--" {
            break;
        }
        if let Some(value) = s.strip_prefix("--lang=") {
            return Some(value.to_string());
        }
        if s == "--lang" {
            return iter.next().map(|v| v.as_ref().to_string());
        }
    }
    None
}

/// Convenience placeholder substitution: replaces `{key}` occurrences cleanly.
pub fn format_msg(template: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (key, value) in pairs {
        let placeholder = format!("{{{key}}}");
        if out.contains(&placeholder) {
            out = out.replace(&placeholder, value);
        }
    }
    out
}

/// Authoritative localized copy catalog.
#[derive(Debug, Clone, Copy)]
pub struct Catalog {
    pub err_prefix: &'static str,
    pub warn_prefix: &'static str,
    pub note_prefix: &'static str,
    pub colon_sep: &'static str,
    pub err_no_backend: &'static str,
    pub err_backend_not_found: &'static str,
    pub err_invalid_backend: &'static str,
    pub err_invalid_lang: &'static str,
    pub err_unsupported_feature: &'static str,
    pub err_mixed_targets: &'static str,
    pub err_missing_tool: &'static str,
    pub err_config_load: &'static str,
    pub err_config_parse: &'static str,
    pub err_state_serialize: &'static str,
    pub err_io: &'static str,
    pub err_command_failed: &'static str,
    pub hint_aur_backend: &'static str,
    pub hint_devel_backend: &'static str,
    pub hint_pactree: &'static str,
    pub hint_paccache: &'static str,
    pub note_repo_ignored: &'static str,
    pub desc_why_fallback: &'static str,
    pub dry_run_lead: &'static str,
    pub info_auto_detect_desc: &'static str,
    pub list_filter_desc: &'static str,
    pub outdated_up_to_date: &'static str,
    pub outdated_failed: &'static str,
    pub prune_find_desc: &'static str,
    pub prune_none: &'static str,
    pub prune_remove_desc: &'static str,
    pub store_keep_desc: &'static str,
    pub store_prune_all_desc: &'static str,
    pub store_prune_desc: &'static str,
    pub store_stats_desc: &'static str,
    pub store_cache_missing: &'static str,
    pub store_label_path: &'static str,
    pub store_label_packages: &'static str,
    pub store_label_size: &'static str,
    pub history_read_failed: &'static str,
    pub history_empty: &'static str,
    pub history_action_installed: &'static str,
    pub history_action_upgraded: &'static str,
    pub history_action_removed: &'static str,
    pub history_action_all: &'static str,
    pub doctor_title: &'static str,
    pub doctor_tag_ok: &'static str,
    pub doctor_tag_warn: &'static str,
    pub doctor_sec_env: &'static str,
    pub doctor_label_backend: &'static str,
    pub doctor_label_binary: &'static str,
    pub doctor_label_sudo: &'static str,
    pub doctor_label_lang: &'static str,
    pub doctor_label_config: &'static str,
    pub doctor_config_found: &'static str,
    pub doctor_config_missing: &'static str,
    pub doctor_config_unavail: &'static str,
    pub doctor_sec_lock: &'static str,
    pub doctor_lock_present: &'static str,
    pub doctor_lock_ok: &'static str,
    pub doctor_sec_packages: &'static str,
    pub doctor_label_orphans: &'static str,
    pub doctor_label_outdated: &'static str,
    pub doctor_query_failed: &'static str,
    pub doctor_unavailable: &'static str,
    pub doctor_up_to_date: &'static str,
    pub doctor_updates_avail: &'static str,
    pub doctor_sec_tools: &'static str,
    pub doctor_tool_missing: &'static str,
    pub sync_db_warn: &'static str,
    pub sync_files_desc: &'static str,
    pub sync_db_desc: &'static str,
    pub update_full_upgrade_note: &'static str,
    pub update_aur_single_desc: &'static str,
    pub guard_dirty_warn: &'static str,
    pub guard_confirm_prompt: &'static str,
    pub guard_dry_run_note: &'static str,
    pub guard_aborted: &'static str,
    pub doctor_sec_sync: &'static str,
    pub doctor_sync_clean: &'static str,
    pub doctor_sync_dirty: &'static str,
    pub hook_none_loaded: &'static str,
    pub hook_list_header: &'static str,
    pub hook_label_priority_file: &'static str,
    pub hook_label_dir: &'static str,
    pub hook_tag_priority: &'static str,
    pub hook_tag_disabled: &'static str,
    pub hook_running: &'static str,
    pub hook_failed: &'static str,
    pub hook_aborted: &'static str,
    pub hook_load_error: &'static str,
    pub hook_not_found: &'static str,
    pub hook_invalid_event: &'static str,
    pub hook_check_none: &'static str,
    pub hook_check_ok: &'static str,
    pub hook_check_broken: &'static str,
    pub hook_init_exists: &'static str,
    pub hook_init_created: &'static str,
    pub hook_init_no_path: &'static str,
    pub doctor_sec_hooks: &'static str,
    pub doctor_label_hooks: &'static str,
    pub doctor_hooks_disabled: &'static str,
    pub doctor_hooks_loaded: &'static str,
    pub doctor_hooks_libs_ok: &'static str,
    pub doctor_hooks_libs_broken: &'static str,
}
