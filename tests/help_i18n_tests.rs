use clap::CommandFactory;
use pako::cli::Cli;
use pako::i18n::help::localize_command;
use pako::i18n::Locale;

fn find<'a>(cmd: &'a mut clap::Command, path: &[&str]) -> &'a mut clap::Command {
    match path.split_first() {
        None => cmd,
        Some((name, rest)) => {
            let sub = cmd
                .find_subcommand_mut(name)
                .unwrap_or_else(|| panic!("missing subcommand `{name}` for path {path:?}"));
            find(sub, rest)
        }
    }
}

fn render(locale: Locale, path: &[&str]) -> String {
    let mut cmd = localize_command(Cli::command(), locale);
    find(&mut cmd, path).render_help().to_string()
}

const ENGLISH_BOILERPLATE: &[&str] = &[
    "Usage:",
    "Options:",
    "Arguments:",
    "Commands:",
    "Print help",
    "Print version",
    "Print this message or the help of the given subcommand(s)",
];

const CHINESE_ONLY: &[&str] = &[
    "用法：",
    "选项：",
    "参数：",
    "命令：",
    "打印帮助信息",
    "打印版本信息",
    "打印此信息或指定子命令的帮助信息",
];

struct Case {
    path: &'static [&'static str],
    zh_about: &'static str,
    en_about: &'static str,
    zh_arg: &'static str,
    en_arg: &'static str,
}

const CASES: &[Case] = &[
    Case { path: &[], zh_about: "面向 Arch Linux", en_about: "modern, intuitive", zh_arg: "指定底层包管理器后端", en_arg: "Package manager backend to use" },
    Case { path: &["add"], zh_about: "从官方仓库、AUR 或本地包文件安装软件包", en_about: "Install packages from repositories", zh_arg: "要安装的软件包名或本地", en_arg: "Package names or local" },
    Case { path: &["remove"], zh_about: "卸载已安装的软件包", en_about: "Remove installed packages", zh_arg: "要卸载的已安装软件包名", en_arg: "Installed package names to remove" },
    Case { path: &["sync"], zh_about: "刷新软件库索引", en_about: "Refresh package sync databases", zh_arg: "强制重新下载所有同步数据库", en_arg: "Force refresh all sync databases" },
    Case { path: &["upgrade"], zh_about: "完整系统滚更新", en_about: "Perform a full rolling system upgrade", zh_arg: "强制刷新同步数据库", en_arg: "Force refresh sync databases" },
    Case { path: &["update"], zh_about: "升级指定软件包", en_about: "Upgrade specified packages", zh_arg: "要升级的软件包名", en_arg: "Package names to upgrade" },
    Case { path: &["search"], zh_about: "在官方仓库、AUR 或本地已安装包中搜索", en_about: "Search official repositories", zh_arg: "搜索关键词或正则表达式", en_arg: "Search keywords or regular expressions" },
    Case { path: &["list"], zh_about: "列出本地已安装的软件包", en_about: "List locally installed packages", zh_arg: "本地不区分大小写子串过滤词", en_arg: "Case-insensitive local substring filter" },
    Case { path: &["info"], zh_about: "查看软件包详细信息", en_about: "Show package details", zh_arg: "要查看详情的软件包名", en_arg: "Package name to inspect" },
    Case { path: &["files"], zh_about: "列出某个软件包包含的文件列表", en_about: "List files owned by a package", zh_arg: "要查看文件列表的软件包名", en_arg: "Package name to inspect" },
    Case { path: &["store"], zh_about: "查看或清理软件包缓存", en_about: "Inspect or clean the package cache", zh_arg: "打印帮助信息", en_arg: "Print help" },
    Case { path: &["store", "prune"], zh_about: "清理软件包缓存", en_about: "Clean cached packages", zh_arg: "使用 paccache 为每个包保留", en_arg: "Keep the N most recent cached versions" },
    Case { path: &["hook"], zh_about: "管理并执行用户 Lua 钩子", en_about: "Manage and run user Lua hooks", zh_arg: "打印帮助信息", en_arg: "Print help" },
    Case { path: &["hook", "run"], zh_about: "按名称手动执行某个钩子", en_about: "Manually run a hook by name", zh_arg: "要执行的已注册钩子名称", en_arg: "Registered hook name to execute" },
    Case { path: &["hook", "init"], zh_about: "创建入门用的 ~/.config/pako/hooks.lua 文件", en_about: "Create a starter ~/.config/pako/hooks.lua file", zh_arg: "若 hooks.lua 已存在则强制覆盖", en_arg: "Overwrite existing hooks.lua if it already exists" },
];

#[test]
fn help_root_and_subcommands_are_fully_localized() {
    for case in CASES {
        let zh = render(Locale::ZhCn, case.path);
        assert!(zh.contains(case.zh_about), "ZH {path:?} missing about: {zh}", path = case.path);
        assert!(zh.contains(case.zh_arg), "ZH {path:?} missing arg: {zh}", path = case.path);
        assert!(zh.contains("用法："), "ZH {path:?} missing usage heading", path = case.path);
        assert!(zh.contains("选项："), "ZH {path:?} missing options heading", path = case.path);
        assert!(zh.contains("打印帮助信息"), "ZH {path:?} missing help flag text", path = case.path);
        for bad in ENGLISH_BOILERPLATE {
            assert!(!zh.contains(bad), "ZH {path:?} leaked English boilerplate {bad:?}: {zh}", path = case.path);
        }

        let en = render(Locale::En, case.path);
        assert!(en.contains(case.en_about), "EN {path:?} missing about: {en}", path = case.path);
        assert!(en.contains(case.en_arg), "EN {path:?} missing arg: {en}", path = case.path);
        assert!(en.contains("Usage: "), "EN {path:?} missing usage heading", path = case.path);
        assert!(en.contains("Options:"), "EN {path:?} missing options heading", path = case.path);
        assert!(en.contains("Print help"), "EN {path:?} missing help flag text", path = case.path);
        for bad in CHINESE_ONLY {
            assert!(!en.contains(bad), "EN {path:?} leaked Chinese text {bad:?}: {en}", path = case.path);
        }
    }
}

#[test]
fn root_help_has_subcommands_and_version_localized() {
    let zh = render(Locale::ZhCn, &[]);
    assert!(zh.contains("命令："), "ZH root missing commands heading:\n{zh}");
    assert!(zh.contains("打印版本信息"), "ZH root missing version help:\n{zh}");
    assert!(zh.contains("面向 Arch Linux 的现代直觉包管理前端"), "ZH root missing about:\n{zh}");
    assert!(zh.contains("打印此信息或指定子命令的帮助信息"), "ZH root missing help subcommand about:\n{zh}");

    let en = render(Locale::En, &[]);
    assert!(en.contains("Commands:"), "EN root missing commands heading:\n{en}");
    assert!(en.contains("Print version"), "EN root missing version help:\n{en}");
    assert!(en.contains("A modern, intuitive CLI wrapper"), "EN root missing about:\n{en}");
    assert!(en.contains("Print this message or the help of the given subcommand(s)"), "EN root missing help subcommand about:\n{en}");
    assert!(en.contains("Print help"), "EN root missing help flag:\n{en}");
}

#[test]
fn help_subcommand_is_localized_in_both_locales() {
    let mut zh_cmd = localize_command(Cli::command(), Locale::ZhCn);
    let zh_text = find(&mut zh_cmd, &["help"]).render_help().to_string();
    assert!(zh_text.contains("打印此信息或指定子命令的帮助信息"), "got:\n{zh_text}");
    assert!(zh_text.contains("要查看帮助的子命令路径"), "got:\n{zh_text}");
    assert!(zh_text.contains("用法："), "got:\n{zh_text}");
    assert!(zh_text.contains("打印帮助信息"), "got:\n{zh_text}");
    for bad in ENGLISH_BOILERPLATE {
        assert!(!zh_text.contains(bad), "ZH help leaked {bad:?}:\n{zh_text}");
    }

    let mut en_cmd = localize_command(Cli::command(), Locale::En);
    let en_text = find(&mut en_cmd, &["help"]).render_help().to_string();
    assert!(en_text.contains("Print this message or the help of the given subcommand(s)"), "got:\n{en_text}");
    assert!(en_text.contains("Subcommand path to print help for"), "got:\n{en_text}");
    assert!(en_text.contains("Usage: "), "got:\n{en_text}");
    assert!(en_text.contains("Print help"), "got:\n{en_text}");
    for bad in CHINESE_ONLY {
        assert!(!en_text.contains(bad), "EN help leaked {bad:?}:\n{en_text}");
    }
}

#[test]
fn localized_commands_pass_clap_debug_assert() {
    localize_command(Cli::command(), Locale::ZhCn).debug_assert();
    localize_command(Cli::command(), Locale::En).debug_assert();
}
