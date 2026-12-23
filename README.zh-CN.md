# pako

[English](README.md) | [简体中文](README.zh-CN.md)

**面向 Arch Linux 的友好包管理命令行工具，统一封装 `paru`、`yay` 和 `pacman`。**

不用再死记 `-Syu`、`-Qdtq`、`-Rns` 这类参数，直接用更直觉的命令：`pako add`、`pako upgrade`、`pako prune`。`pako` 会自动选择你系统上已安装的 `paru`、`yay` 或 `pacman`，并在执行前把实际运行的底层命令打印出来，让你清楚知道发生了什么。

## 为什么用 pako？

- **好记顺手** — 语义清晰的命令与常用别名（如 `pako i`、`pako rm`、`pako up`、`pako s`）。
- **透明可控** — 每次执行前都会显示真实的 `paru` / `yay` / `pacman` 命令，也可以加 `-n` / `--dry-run` 只看不跑。
- **更安全** — 帮你避免在 Arch 上误操作导致的“部分升级（partial upgrade）”。
- **日常好用** — 查看安装历史、清理孤儿包、查看缓存大小、`pako doctor` 一键体检。
- **内置 Lua 钩子与 SONAME 守护** — 静态内置 Lua 5.4（不动态依赖系统 `liblua.so`），滚更新或装包后自动检测断链共享库并触发自定义修复/重编脚本。
- **中英双语** — 内置简体中文和英文界面，默认跟随系统语言自动切换。

## 安装

### 预编译二进制（推荐）

使用安装脚本安装最新版本：

```bash
curl -fsSL https://raw.githubusercontent.com/TNXG/pako/main/install.sh | bash
```

安装指定版本或自定义安装目录：

```bash
curl -fsSL https://raw.githubusercontent.com/TNXG/pako/main/install.sh | bash -s -- --version v0.1.0 --dir ~/.local/bin
```

脚本会在安装前校验 `SHA256SUMS`。Arch Linux 用户也可以直接安装预构建的 pacman 包：

```bash
curl -fsSL https://raw.githubusercontent.com/TNXG/pako/main/install.sh | bash -s -- --pacman
```

或者下载软件包后手动安装：

```bash
curl -fLO https://github.com/TNXG/pako/releases/download/v0.1.0/pako-0.1.0-1-x86_64.pkg.tar.zst
sudo pacman -U pako-0.1.0-1-x86_64.pkg.tar.zst
```

### mise

使用 [mise](https://mise.jdx.dev/) 安装并跟踪最新 GitHub Release：

```bash
mise use -g github:TNXG/pako         # 全局安装
mise use github:TNXG/pako            # 写入当前项目的 mise.toml
mise use -g github:TNXG/pako@0.1.0   # 固定到指定版本
```

### 从源码编译

确保已安装 Rust（`cargo`），在项目目录下执行：

```bash
cargo build --release
install -Dm755 target/release/pako ~/.local/bin/pako
```

请确认 `~/.local/bin` 已在你的 `PATH` 环境变量中。

### 可选工具

以下工具不是必需的，但装上后体验更完整：

- **`paru` 或 `yay`** — 用于安装和更新 AUR 软件包，以及 `--devel` 开发版更新。
- **`pacman-contrib`** — 提供 `pactree`（用于 `pako graph`、`pako why`）和 `paccache`（用于 `pako store prune --keep <N>`）。

## 快速上手

```bash
pako upgrade          # 完整升级系统
pako add firefox git  # 安装软件包
pako search neovim    # 搜索官方仓库和 AUR
pako remove firefox   # 卸载软件包及其无用依赖
pako prune            # 清理孤儿包
pako doctor           # 检查包管理环境是否健康
```

## 常用命令

### 安装与卸载

| 命令 | 别名 | 说明 |
| --- | --- | --- |
| `pako add <包名...>` | `a`, `i`, `install` | 从官方仓库、AUR 或本地 `.pkg.tar.*` 文件安装 |
| `pako remove <包名...>` | `rm`, `un`, `uninstall` | 卸载软件包，并默认清理不再需要的依赖 |

常用选项：

```bash
pako add foo --aur              # 仅从 AUR 安装
pako add foo --repo             # 仅从官方仓库安装
pako add foo --needed           # 已是最新版时跳过
pako add foo --asdeps           # 标记为依赖安装
pako remove foo --no-deps       # 只卸载这个包，不清理依赖
pako remove foo --purge         # 同时删除 .pacsave 备份配置
pako remove foo --cascade       # 级联卸载依赖它的其他包
```

### 同步与升级

| 命令 | 别名 | 说明 |
| --- | --- | --- |
| `pako sync` | — | 刷新软件库索引（`--files` 刷新文件数据库，`-f` 强制刷新） |
| `pako upgrade` | `up` | 执行完整的系统滚更新 |
| `pako update <包名...>` | — | 升级指定软件包 |

常用选项：

```bash
pako upgrade --devel            # 同时更新 -git 等开发版包（paru/yay）
pako upgrade --aur              # 仅升级 AUR 软件包
pako upgrade --repo             # 仅升级官方仓库软件包
pako update foo-git --aur       # 只升级指定的 AUR 包，不刷新官方库
```

> **关于 Arch 部分升级的提醒：**
> 如果你只运行了 `pako sync` 而没有接着升级系统，`pako` 会记住这个状态。下次再执行远程安装、搜索等操作时，它会先提示你确认，避免不小心造成部分升级；运行一次 `pako upgrade` 后就会自动解除提醒。（即使加了 `-y` / `--yes` 也不会跳过这个确认。）
>
> 同样地，对官方仓库软件包执行 `pako update <包名>` 时，会自动走完整系统升级，保持系统一致。

### 搜索与查询

| 命令 | 别名 | 说明 |
| --- | --- | --- |
| `pako search <关键词>` | `s`, `find` | 搜索官方仓库和 AUR（`-l` / `--local` 搜索已安装包） |
| `pako list [过滤词]` | `ls` | 列出已安装的软件包（默认只列显式安装的包） |
| `pako outdated` | `check` | 查看有可用更新的软件包 |
| `pako info <包名>` | `show`, `view` | 查看软件包详情（自动判断本地 / 远程） |
| `pako graph <包名>` | — | 查看依赖树（`-r` 反向依赖，`-d <N>` 限制深度，`-u` 去重） |
| `pako why <包名>` | — | 查看为什么安装了某个包 |
| `pako files <包名>` | — | 列出某个包包含的文件（`--remote` 查远程库） |
| `pako which <路径>` | `owner` | 反查某个文件属于哪个包（`--remote` 查远程库） |
| `pako verify [包名...]` | — | 校验已安装包的文件完整性（`-k` / `--thorough` 更彻底校验） |
| `pako history [过滤词]` | — | 查看最近的安装、升级、卸载记录 |

示例：

```bash
pako list --orphans             # 查看孤儿依赖包
pako list --aur                 # 查看已安装的 AUR / 外部包
pako list --outdated            # 查看可更新的包
pako list vim                   # 按名称过滤已安装包
pako history --limit 50         # 显示最近 50 条记录
pako history --action removed   # 只看卸载记录
```

### 清理与工具

| 命令 | 别名 | 说明 |
| --- | --- | --- |
| `pako prune` | — | 交互式清理孤儿包 |
| `pako store status` | `cache status` | 查看软件包缓存统计信息 |
| `pako store prune` | `cache prune` | 清理缓存（`--all` 清空全部，`--keep <N>` 保留最近 N 个版本） |
| `pako doctor` | — | 检查后端、锁文件、同步状态、孤儿包、更新、辅助工具与 Lua 钩子 / `watch_libs` 健康状态 |
| `pako raw <参数...>` | — | 原样把原生参数传给底层后端（自动判断是否需要提权） |
| `pako completion <shell>` | — | 生成 Shell 自动补全脚本（`bash`、`zsh`、`fish` 等） |
| `pako hook <子命令>` | `hooks` | 管理用户 Lua 钩子：`list` 查看已加载钩子，`check` 用 `watch_libs` 检查缺失共享库，`run <名称> [--event <事件>]`，`init` 生成入门 `hooks.lua`（`-f` 覆盖） |

想临时给底层 `paru`、`yay` 或 `pacman` 多传几个原生参数？放在 `--` 后面就行：

```bash
pako add foo -- --overwrite '*'
pako raw -- -Qi firefox
```

## 全局选项

可以写在命令前面或后面：

| 选项 | 说明 |
| --- | --- |
| `--backend <名称>` | 指定后端：`auto`、`paru`、`yay` 或 `pacman`（环境变量：`PAKO_BACKEND`） |
| `--lang <语言>` | 指定界面语言：`auto`、`en` 或 `zh`（环境变量：`PAKO_LANG`） |
| `-n`, `--dry-run` | 演练模式：只打印将要执行的命令，不实际运行 |
| `-q`, `--quiet` | 静默模式：隐藏命令预览等非必要输出 |
| `-v`, `--verbose` | 详细模式：显示更多诊断信息 |
| `-y`, `--yes` | 自动确认：向底层传递 `--noconfirm` |
| `--no-hooks` | 本次调用跳过执行用户 Lua 钩子（环境变量：`PAKO_NO_HOOKS=1`） |

## 用户 Lua 钩子

`pako` 静态内置了 Lua 5.4（`vendored`，无运行时 `liblua.so` 依赖），可在事务型命令（`add`、`remove`、`update`、`sync`、`upgrade`、`prune`、`raw`）前后自动运行用户脚本。脚本仅放在**两个位置**：

1. `~/.config/pako/hooks.lua` — 最高优先级，最先加载（可用 `hooks_file` 或 `PAKO_HOOKS_FILE` 覆盖）。
2. `~/.config/pako/hooks/*.lua` — 随后按文件名升序加载（可用 `hooks_dir` 或 `PAKO_HOOKS_DIR` 覆盖）。

这两个目录会自动加入 Lua 的 `package.path`，方便直接 `require(...)` 公共模块；若同名 `name` 重复注册，以高优先级为准。

```bash
pako hook init                  # 生成带注释的 ~/.config/pako/hooks.lua 模板（-f 强制覆盖）
pako hook list                  # 查看已加载钩子、优先级、事件与过滤条件
pako hook check                 # 立即扫描各钩子 watch_libs 是否存在缺失 .so
pako hook run my-hook --dry-run # 演练指定钩子，不实际执行 pako.exec
```

### 示例：滚更新后自动检测并重编 SONAME 断链软件

```lua
-- ~/.config/pako/hooks.lua
pako.hook({
  name = "caelestia-rebuild",
  description = "当共享库 SONAME 变化导致断链时自动重编 Caelestia Shell",
  on = { "post_upgrade", "post_add", "post_update" },
  packages = { "protobuf", "abseil-cpp", "qt6-*", "quickshell*" },
  watch_libs = { "/usr/lib/qt6/qml/Caelestia" }, -- ELF + LC_ALL=C ldd 断链扫描
  match = "any",                                 -- "any" | "all" | "always"
  run = function(ctx)
    if #ctx.broken_libs == 0 and not ctx.has_upgraded("protobuf") then
      return
    end
    local res = pako.exec({ "~/caelestia/update.sh", "--source" })
    if not res.ok then error("重编失败，退出码: " .. res.code) end
  end,
})
```

### 钩子 API 速查

- **`pako.hook(spec)` 字段**：`name`、`run(ctx)`、`on`（`pre_`/`post_` × `upgrade`/`add`/`update`/`remove`/`prune`/`sync`/`raw`）；可选 `description`、`packages`（按 `/var/log/pacman.log` 增量 diff 做 glob 匹配）、`watch_libs`（扫描文件/目录内 ELF 缺失 `.so`，`pako doctor` 也会同步体检）、`match`（默认 `"any"`，可选 `"all"` / `"always"`）、`on_error`（`pre_*` 默认 `"abort"`，`post_*` 默认 `"warn"`）、`run_on_failure`（默认 `false`）、`enabled`（默认 `true`）。
- **`ctx` 上下文**：`event`、`command`、`exit_code`、`dry_run`、`yes`、`args`、`installed`（`{name, version}`）、`upgraded`/`downgraded`（`{name, old_version, new_version}`）、`removed`（`{name, version}`）、`changed`（去重包名列表）、`broken_libs`（`{binary, missing}`），以及 glob 查询 `ctx.has_changed/has_upgraded/has_installed/has_removed/has_downgraded(pattern)`。
- **`pako.*` 内置工具**：`pako.exec(cmd, opts?)`（支持字符串走 `sh -c` 或数组 `{ prog, ... }`；默认直通终端 TTY 并打印命令预览，自动遵循 `--dry-run`，支持 `{ capture, sudo, cwd, env }`，返回 `{ ok, code, stdout, stderr, dry_run }`）、`pako.check_libs(paths)`、`pako.confirm(prompt, opts?)`、`pako.info/warn/error(msg)`、`pako.exists(path)`、`pako.home()`、`pako.env(key)`。

临时或全局跳过钩子：传 `--no-hooks`、设 `PAKO_NO_HOOKS=1`，或在配置中设置 `hooks_enabled = false`。

## Shell 自动补全

为你的 Shell 生成动态 Tab 补全脚本（支持官方库 / 已安装 / AUR 包名、本地 `.pkg.tar.*` 文件，以及 `pako hook run/check <TAB>` 的已注册钩子名与 `--event <TAB>` 事件名）：

```bash
# Zsh
pako completion zsh > "${ZDOTDIR:-$HOME}/.zfunc/_pako"

# Bash
pako completion bash > ~/.local/share/bash-completion/completions/pako

# Fish
pako completion fish > ~/.config/fish/completions/pako.fish
```

## 配置文件

不创建配置文件也能直接使用。如果你想调整默认行为，可以创建 `~/.config/pako/config.toml`：

```toml
# 使用的后端："auto"、"paru"、"yay" 或 "pacman"
backend = "auto"

# 自动检测优先级
backend_order = ["paru", "yay", "pacman"]

# 提权命令（也可以通过 PAKO_SUDO 设置）
sudo = "sudo"

# 执行前是否显示实际运行的底层命令
show_command = true

# 安装时是否默认加上 --needed
default_needed = false

# 界面语言："auto"、"en" 或 "zh"
lang = "auto"

# pacman 日志文件路径
pacman_log = "/var/log/pacman.log"

# 是否启用用户 Lua 钩子
hooks_enabled = true

# 最高优先级的钩子文件（默认：~/.config/pako/hooks.lua）
# hooks_file = "~/.config/pako/hooks.lua"

# 钩子脚本目录（默认：~/.config/pako/hooks）
# hooks_dir = "~/.config/pako/hooks"
```

优先级顺序为：命令行选项 > 环境变量（`PAKO_BACKEND`、`PAKO_LANG`、`PAKO_SUDO`、`PAKO_NO_HOOKS`、`PAKO_HOOKS_FILE`、`PAKO_HOOKS_DIR`）> 配置文件 > 默认值。

## 许可证

[MIT + NO CLAUDE（MITNC-1.0）](LICENSE) — 对除 Anthropic, PBC 及其关联方之外的所有人提供 MIT 风格授权。
