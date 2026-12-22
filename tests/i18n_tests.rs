use std::sync::Mutex;

use clap::CommandFactory;
use pako::cli::Cli;
use pako::error::PakoError;
use pako::i18n::help::localize_command;
use pako::i18n::{
    catalog_for, extract_cli_lang_from_args, fallback_posix_locale, resolve_locale, set_locale,
    Locale,
};

#[test]
fn parse_selector_accepts_known_and_rejects_unknown() {
    assert_eq!(Locale::parse_selector("en").unwrap(), Some(Locale::En));
    assert_eq!(Locale::parse_selector("zh").unwrap(), Some(Locale::ZhCn));
    assert_eq!(Locale::parse_selector("zh-CN").unwrap(), Some(Locale::ZhCn));
    assert_eq!(Locale::parse_selector("zh_CN").unwrap(), Some(Locale::ZhCn));
    assert_eq!(Locale::parse_selector("zh-cn").unwrap(), Some(Locale::ZhCn));
    assert_eq!(Locale::parse_selector("en_US").unwrap(), Some(Locale::En));
    assert_eq!(Locale::parse_selector("auto").unwrap(), None);
    assert_eq!(Locale::parse_selector("").unwrap(), None);
    assert_eq!(Locale::parse_selector("  ").unwrap(), None);

    let err = Locale::parse_selector("fr").unwrap_err();
    assert!(matches!(&err, PakoError::InvalidLang(lang) if lang == "fr"));
}

#[test]
fn from_posix_and_fallback_detect_locale() {
    assert_eq!(Locale::from_posix("zh_CN.UTF-8"), Locale::ZhCn);
    assert_eq!(Locale::from_posix("zh_TW"), Locale::ZhCn);
    assert_eq!(Locale::from_posix("C"), Locale::En);
    assert_eq!(Locale::from_posix("en_US.UTF-8"), Locale::En);
    assert_eq!(Locale::from_posix("POSIX"), Locale::En);

    assert_eq!(fallback_posix_locale(None, None, Some("zh_CN.UTF-8")), Locale::ZhCn);
    assert_eq!(fallback_posix_locale(Some("en_US"), Some("zh_CN"), Some("zh_CN")), Locale::En);
    assert_eq!(fallback_posix_locale(Some("auto"), Some("  "), None), Locale::En);
    assert_eq!(fallback_posix_locale(None, None, None), Locale::En);
}

#[test]
fn resolve_locale_precedence() {
    fn res(a: Option<&str>, b: Option<&str>, c: Option<&str>, d: Option<&str>, e: Option<&str>, f: Option<&str>) -> Locale {
        resolve_locale(a, b, c, d, e, f).unwrap()
    }
    // CLI wins over everything.
    assert_eq!(res(Some("zh"), Some("en"), Some("en"), Some("en_US.UTF-8"), Some("en_US.UTF-8"), Some("en_US.UTF-8")), Locale::ZhCn);
    // PAKO_LANG wins over config/env locale.
    assert_eq!(res(None, Some("zh"), Some("en"), Some("en_US.UTF-8"), Some("en_US.UTF-8"), Some("en_US.UTF-8")), Locale::ZhCn);
    // Config wins over POSIX env.
    assert_eq!(res(None, None, Some("zh"), Some("en_US"), Some("en_US"), Some("en_US")), Locale::ZhCn);
    // LC_ALL wins over LC_MESSAGES and LANG.
    assert_eq!(res(None, None, None, Some("zh_CN.UTF-8"), Some("en_US.UTF-8"), Some("en_US")), Locale::ZhCn);
    // LC_MESSAGES wins over LANG.
    assert_eq!(res(None, None, None, None, Some("zh_CN.UTF-8"), Some("en_US.UTF-8")), Locale::ZhCn);
    // LANG is the last env fallback.
    assert_eq!(res(None, None, None, None, None, Some("zh_CN.UTF-8")), Locale::ZhCn);
    // Everything unset falls back to English.
    assert_eq!(res(None, None, None, None, None, None), Locale::En);
    // "auto" is skipped at each explicit level.
    assert_eq!(res(Some("auto"), Some("zh"), None, None, None, None), Locale::ZhCn);
}

#[test]
fn resolve_locale_rejects_invalid_explicit_value() {
    let err = resolve_locale(Some("klingon"), None, None, Some("zh_CN"), None, None)
        .unwrap_err();
    assert!(matches!(&err, PakoError::InvalidLang(lang) if lang == "klingon"));
}

#[test]
fn extract_cli_lang_handles_both_forms_and_double_dash() {
    assert_eq!(extract_cli_lang_from_args(["pako", "--lang", "zh", "doctor"]), Some("zh".to_string()));
    assert_eq!(extract_cli_lang_from_args(["pako", "--lang=en", "doctor"]), Some("en".to_string()));
    assert_eq!(extract_cli_lang_from_args(["pako", "doctor"]), None);
    // Arguments after `--` are ignored.
    assert_eq!(extract_cli_lang_from_args(["pako", "run", "--", "--lang", "zh"]), None);
    assert_eq!(extract_cli_lang_from_args(["pako", "--", "--lang=zh"]), None);
}

fn placeholders(template: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        rest = &rest[start + 1..];
        if let Some(end) = rest.find('}') {
            out.push(rest[..end].to_string());
            rest = &rest[end + 1..];
        } else {
            break;
        }
    }
    out.sort();
    out
}

macro_rules! check_catalog {
    ($locale:expr, $($field:ident),* $(,)?) => {{
        let cat = catalog_for($locale);
        $(
            let value = cat.$field;
            assert!(!value.trim().is_empty(), "{} catalog field `{}` must be non-empty", stringify!($locale), stringify!($field));
            assert_eq!(
                placeholders(catalog_for(Locale::En).$field),
                placeholders(catalog_for(Locale::ZhCn).$field),
                "placeholder mismatch for `{}`", stringify!($field),
            );
        )*
    }};
}

#[test]
fn catalogs_are_complete_and_placeholders_match() {
    check_catalog!(
        Locale::En,
        err_prefix, warn_prefix, note_prefix, colon_sep,
        err_no_backend, err_backend_not_found, err_invalid_backend, err_invalid_lang,
        err_unsupported_feature, err_mixed_targets, err_missing_tool, err_config_load,
        err_config_parse, err_state_serialize, err_io, err_command_failed,
        hint_aur_backend, hint_devel_backend, hint_pactree, hint_paccache,
        note_repo_ignored, desc_why_fallback, dry_run_lead, info_auto_detect_desc,
        list_filter_desc, outdated_up_to_date, outdated_failed,
        prune_find_desc, prune_none, prune_remove_desc,
        store_keep_desc, store_prune_all_desc, store_prune_desc, store_stats_desc,
        store_cache_missing, store_label_path, store_label_packages, store_label_size,
        history_read_failed, history_empty, history_action_installed,
        history_action_upgraded, history_action_removed, history_action_all,
        doctor_title, doctor_tag_ok, doctor_tag_warn, doctor_sec_env,
        doctor_label_backend, doctor_label_binary, doctor_label_sudo, doctor_label_lang,
        doctor_label_config, doctor_config_found, doctor_config_missing, doctor_config_unavail,
        doctor_sec_lock, doctor_lock_present, doctor_lock_ok, doctor_sec_packages,
        doctor_label_orphans, doctor_label_outdated, doctor_query_failed, doctor_unavailable,
        doctor_up_to_date, doctor_updates_avail, doctor_sec_tools, doctor_tool_missing,
        sync_db_warn, sync_files_desc, sync_db_desc, update_full_upgrade_note,
        update_aur_single_desc, guard_dirty_warn, guard_confirm_prompt,
        guard_dry_run_note, guard_aborted, doctor_sec_sync,
        doctor_sync_clean, doctor_sync_dirty,
    );
}

static LOCALE_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn pako_error_display_is_localized() {
    let _guard = LOCALE_LOCK.lock().unwrap();
    let err = PakoError::MissingTool { tool: "pactree".to_string(), hint: "install it".to_string() };

    set_locale(Locale::En);
    let en = err.to_string();
    assert!(en.contains("Missing external tool 'pactree'"), "got: {en}");

    set_locale(Locale::ZhCn);
    let zh = err.to_string();
    assert!(zh.contains("缺少外部工具 'pactree'"), "got: {zh}");

    set_locale(Locale::En);
    assert!(err.to_string().starts_with("Missing external tool"));
}

#[test]
fn state_serialize_error_is_localized() {
    let _guard = LOCALE_LOCK.lock().unwrap();
    let err = PakoError::StateSerialize("wrong type".to_string());

    set_locale(Locale::En);
    let en = err.to_string();
    assert_eq!(en, "Failed to serialize state: wrong type");

    set_locale(Locale::ZhCn);
    let zh = err.to_string();
    assert_eq!(zh, "无法序列化状态文件：wrong type");

    set_locale(Locale::En);
}

#[test]
fn prefix_and_label_punctuation_matches_locale() {
    let en = catalog_for(Locale::En);
    for value in [en.err_prefix, en.warn_prefix, en.note_prefix, en.colon_sep, en.store_label_path, en.store_label_packages, en.store_label_size] {
        assert!(value.ends_with(": "), "EN must end with \": \", got: {value:?}");
    }

    let zh = catalog_for(Locale::ZhCn);
    for value in [zh.err_prefix, zh.warn_prefix, zh.note_prefix, zh.colon_sep, zh.store_label_path, zh.store_label_packages, zh.store_label_size] {
        assert!(value.ends_with('：'), "ZH must end with full-width colon, got: {value:?}");
        assert!(!value.ends_with(' ') && !value.ends_with('\t'), "ZH must not end with ASCII space, got: {value:?}");
    }
}

#[test]
fn localized_help_has_expected_about_and_is_valid() {
    let cmd = localize_command(Cli::command(), Locale::ZhCn);
    let about = cmd.get_about().map(|s| s.to_string()).unwrap_or_default();
    assert!(about.contains("面向 Arch Linux"), "expected Chinese about, got: {about}");
    cmd.debug_assert();

    let en = localize_command(Cli::command(), Locale::En);
    let en_about = en.get_about().map(|s| s.to_string()).unwrap_or_default();
    assert!(en_about.contains("modern, intuitive"), "got: {en_about}");
    en.debug_assert();
}

#[test]
fn localized_zh_help_covers_sync_upgrade_update() {
    let cmd = localize_command(Cli::command(), Locale::ZhCn);
    let about = |name: &str| {
        cmd.find_subcommand(name)
            .and_then(|s| s.get_about())
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    assert!(about("sync").contains("刷新软件库索引"));
    assert!(about("upgrade").contains("完整系统滚更新"));
    assert!(about("update").contains("升级指定软件包"));
}
