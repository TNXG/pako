//! Simplified Chinese help copy.

use super::{HelpLocale, SubcmdHelp};

pub const ZH_CN_HELP: HelpLocale = HelpLocale {
    root_about: "面向 Arch Linux 的现代直觉包管理前端（统一封装 paru / yay / pacman）",
    usage_label: "用法：",
    commands_heading: "命令：",
    arguments_heading: "参数：",
    options_heading: "选项：",
    help_flag: "打印帮助信息",
    version_flag: "打印版本信息",
    help_subcmd_about: "打印此信息或指定子命令的帮助信息",
    help_subcmd_arg: "要查看帮助的子命令路径",
    global_args: &[
        ("backend", "指定底层包管理器后端（auto、paru、yay、pacman）"),
        ("lang", "指定界面语言（auto、en、zh）"),
        ("dry_run", "演练模式：仅打印将执行的底层命令，不实际运行"),
        ("quiet", "静默模式：关闭命令预览等非必要输出"),
        ("verbose", "详细模式：输出额外诊断信息"),
        ("yes", "自动确认：仅向底层传递 --noconfirm（不会绕过 sync 安全围栏）"),
        ("no_hooks", "本次调用跳过执行用户 Lua 钩子"),
    ],
    subcommands: &[
        SubcmdHelp {
            path: &["add"],
            about: "从官方仓库、AUR 或本地包文件安装软件包",
            args: &[
                ("packages", "要安装的软件包名或本地 .pkg.tar.* 包文件路径"),
                ("asdeps", "将安装的软件包标记为依赖项（--asdeps）"),
                ("asexplicit", "将安装的软件包标记为显式安装（--asexplicit）"),
                ("needed", "跳过已是最新版本的软件包（--needed）"),
                ("aur", "仅从 AUR 安装（paru/yay）"),
                ("repo", "仅从官方仓库安装"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["remove"],
            about: "卸载已安装的软件包（默认使用 -Rs 清理无用依赖）",
            args: &[
                ("packages", "要卸载的已安装软件包名"),
                ("no_deps", "仅卸载指定包，不清理其不再被需要的依赖（-R）"),
                ("purge", "同时删除 pacman 标记的 .pacsave 备份配置（-Rns；不触碰用户家目录配置）"),
                ("cascade", "级联卸载依赖目标包的其他软件包（-Rsc / -Rnsc）"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["sync"],
            about: "刷新软件库索引（-Sy，类似 apt update）或文件库（--files -> -Fy）",
            args: &[
                ("force", "强制重新下载所有同步数据库（-Syy）"),
                ("files", "改为刷新远程文件数据库而非包同步库（-Fy）"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["upgrade"],
            about: "执行完整系统滚更新（-Syu，不接受包名；别名 up）",
            args: &[
                ("refresh", "升级前强制刷新同步数据库（-Syyu）"),
                ("devel", "同时更新 -git 等开发版 VCS 软件包（paru/yay）"),
                ("aur", "仅升级 AUR 软件包（paru/yay）"),
                ("repo", "仅升级官方仓库软件包"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["update"],
            about: "升级指定软件包（官方包自动走 -Syu 防部分升级；加 --aur 可单包升级 AUR）",
            args: &[
                ("packages", "要升级的软件包名"),
                ("refresh", "升级前强制刷新同步数据库（-Syyu）"),
                ("devel", "同时检查开发版 VCS 软件包（paru/yay）"),
                ("aur", "仅升级指定的 AUR 软件包，不刷新官方仓库数据库（-S --aur）"),
                ("repo", "仅针对官方仓库软件包"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["search"],
            about: "在官方仓库、AUR 或本地已安装包中搜索",
            args: &[
                ("query", "搜索关键词或正则表达式"),
                ("local", "仅在本地已安装软件包中搜索（-Qs）"),
                ("aur", "仅在 AUR 中搜索（paru/yay）"),
                ("repo", "仅在官方仓库中搜索"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["list"],
            about: "列出本地已安装的软件包（默认仅列显式安装的包 -Qe）",
            args: &[
                ("filter", "在输出结果中执行的本地不区分大小写子串过滤词"),
                ("all", "列出全部已安装软件包（-Q）"),
                ("deps", "仅列出作为依赖安装的软件包（-Qd）"),
                ("aur", "仅列出外部 / AUR 软件包（-Qm）"),
                ("native", "仅列出官方仓库原生软件包（-Qn）"),
                ("orphans", "仅列出孤儿依赖包（-Qdt）"),
                ("outdated", "仅列出存在可用更新的软件包（-Qu）"),
            ],
        },
        SubcmdHelp {
            path: &["outdated"],
            about: "检查可更新的已安装软件包（-Qu）",
            args: &[("extra", "在 -- 之后原样透传给底层后端的额外原生参数")],
        },
        SubcmdHelp {
            path: &["info"],
            about: "查看软件包详细信息（自动判断本地 -Qi / 远程 -Si）",
            args: &[
                ("package", "要查看详情的软件包名"),
                ("local", "强制查询本地已安装包信息（-Qi）"),
                ("remote", "强制查询远程同步库包信息（-Si）"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["graph"],
            about: "通过 pactree 以树状图展示软件包依赖关系",
            args: &[
                ("package", "要展示依赖树的软件包名"),
                ("reverse", "展示反向依赖树（哪些包依赖它）"),
                ("depth", "限制依赖树的展开深度"),
                ("unique", "每个依赖节点仅显示一次"),
            ],
        },
        SubcmdHelp {
            path: &["why"],
            about: "查看为什么安装了某个软件包（反向依赖追踪）",
            args: &[
                ("package", "要追踪的已安装软件包名"),
                ("depth", "限制反向依赖树的展开深度"),
            ],
        },
        SubcmdHelp {
            path: &["files"],
            about: "列出某个软件包包含的文件列表（-Ql / -Fl）",
            args: &[
                ("package", "要查看文件列表的软件包名"),
                ("remote", "查询远程文件数据库而非本地已安装包（-Fl）"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["which"],
            about: "反查指定文件属于哪个软件包（-Qo / -F）",
            args: &[
                ("path", "要反查的文件路径或文件名"),
                ("remote", "在远程文件数据库中反查而非本地文件系统（-F）"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["verify"],
            about: "校验已安装软件包的文件完整性（-Qk / -Qkk）",
            args: &[
                ("packages", "要校验的软件包名（省略则校验全部已安装包）"),
                ("thorough", "执行更彻底的文件属性与权限校验（-Qkk）"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["history"],
            about: "查看 pacman 安装、升级与卸载历史记录",
            args: &[
                ("filter", "按包名不区分大小写过滤记录"),
                ("limit", "最多显示的最近记录条数"),
                ("action", "按操作类型过滤"),
                ("log_file", "指定自定义的 pacman.log 路径"),
            ],
        },
        SubcmdHelp {
            path: &["prune"],
            about: "交互式清理不再需要的孤儿包（-Qdtq -> -Rns）",
            args: &[("extra", "在 -- 之后原样透传给底层后端的额外原生参数")],
        },
        SubcmdHelp {
            path: &["store"],
            about: "查看或清理软件包缓存（别名 cache）",
            args: &[],
        },
        SubcmdHelp {
            path: &["store", "prune"],
            about: "清理软件包缓存（-Sc / -Scc / paccache）",
            args: &[
                ("all", "清空全部软件包缓存及未使用的同步数据库（-Scc）"),
                ("keep", "使用 paccache 为每个包保留最近 N 个缓存版本"),
                ("extra", "在 -- 之后原样透传给底层后端的额外原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["store", "status"],
            about: "查看软件包与缓存统计信息",
            args: &[],
        },
        SubcmdHelp {
            path: &["doctor"],
            about: "体检当前后端、锁文件、同步状态、孤儿包与辅助工具",
            args: &[],
        },
        SubcmdHelp {
            path: &["raw"],
            about: "原样透传原生参数给底层后端，并自动判定是否需要提权",
            args: &[
                ("sudo", "强制使用提权运行本次命令"),
                ("no_sudo", "强制不使用提权运行本次命令"),
                ("args", "原样透传给底层后端的原生参数"),
            ],
        },
        SubcmdHelp {
            path: &["completion"],
            about: "生成 Bash / Zsh / Fish 等 Shell 自动补全脚本",
            args: &[("shell", "要生成补全脚本的目标 Shell")],
        },
        SubcmdHelp {
            path: &["hook"],
            about: "管理并执行用户 Lua 钩子",
            args: &[],
        },
        SubcmdHelp {
            path: &["hook", "list"],
            about: "列出已加载的 Lua 钩子及其触发条件",
            args: &[],
        },
        SubcmdHelp {
            path: &["hook", "check"],
            about: "扫描各钩子的 watch_libs，检查是否缺少共享库",
            args: &[("name", "可选：仅检查指定名称的钩子（省略则检查全部）")],
        },
        SubcmdHelp {
            path: &["hook", "run"],
            about: "按名称手动执行某个钩子",
            args: &[
                ("name", "要执行的已注册钩子名称"),
                ("event", "要模拟的事件名称（默认：post_upgrade）"),
            ],
        },
        SubcmdHelp {
            path: &["hook", "init"],
            about: "创建入门用的 ~/.config/pako/hooks.lua 文件",
            args: &[("force", "若 hooks.lua 已存在则强制覆盖")],
        },
    ],
};
