# 进程模型

CLI 通过 Node.js 启动 LLBot，管理其生命周期并转发输出。登录方式、实例配置、Auth Token 和 WebUI 均由 LLBot 管理。

## 进程树

LLBot 外层 supervisor 是 CLI 的直接子进程，内部由统一管理器拉起各实例：

```
LuckyLillia.exe (CLI)
└── node.exe llbot.js (外层 supervisor)
    └── node.exe llbot-manager.js (统一管理器 & WebUI 网关)
        ├── node.exe llbot-core.js --instance default
        └── node.exe llbot-core.js --instance ...
```

Linux / macOS 使用对应平台的 `LuckyLillia` 和 `node`。所有实例共用同一个 WebUI 端口和登录密码（`data/manager.json`、`data/webui_token.txt`），同一数据目录全局只允许运行一个管理进程。NativeQQ 桥接运行在实例进程内，由 LLBot 管理官方 QQ 客户端。CLI 不另起桥接服务，也不检测、下载或安装 QQ。

## 启动流程

- 先解析命令行；参数格式错误时以 `2` 退出，不触发组件下载
- `--help` / `--version` 输出后退出；`--update` 检查并执行 CLI / LLBot 更新。这些操作的优先级为帮助 > 版本 > 更新
- 正常启动时补齐缺失的 Node.js / LLBot，并迁移旧版数据
- 查找可用的 Node.js >= 24：本地目录 -> 系统 PATH -> 自动下载
- 通过 `llbot_command` 构建命令，工作目录为 `bin/llbot`，执行 `node --disable-warning=ExperimentalWarning --enable-source-maps llbot.js --parent-pid=<PID>`
- 继承调用环境；`--parent-pid` 自动传入当前 CLI 的真实进程 ID，放在用户参数之前，供 LLBot 监控父进程
- 注册信号处理后通过 `Command::group_spawn()` 启动 LLBot；该调用在创建进程后立即返回 `GroupChild`

`--help` / `--version` 只依赖 CLI 自身，在清控制台标题与组件检查前返回，不触发组件下载。CLI 不预检查 Auth Token 文件；LLBot 可以读取文件或 `AUTH_TOKEN`，也可以先启动 WebUI，等待用户录入 Token。

## CLI 的参数契约

CLI 只认自己的三个参数：`--update` 执行更新后退出，`--help` / `-h`、`--version` / `-v` 输出帮助或版本后退出。同时出现时优先级为帮助 > 版本 > 更新，它们都不传给 LLBot。

其他参数一律按原顺序原样传给 LLBot，CLI 不认识、不校验、不改写：本体和插件（如 NTQQ 协议插件在 `llbot.args` 里声明的 `--ntqq-mode`、`--ntqq-account`）各自解析，LLBot 或插件新增参数时 CLI 不用跟着改。拼错的参数会被 LLBot 忽略，不会报错。

唯一的处理是路径：LLBot 在 `bin/llbot` 下运行，`--plugin-dir`、`--ntqq-qq-path`（`--name=value` 或 `--name value`）和 `--dump-packets=<file>`（只有 `=` 写法）的相对路径按调用 CLI 时的当前目录转成绝对路径。Windows 分发名改名重启时保留调用目录，确保相对路径的基准不变。

兼容旧写法：第一个 `--` 后的参数原样传递，不识别 CLI 参数，也不转换路径。

## 环境变量

子进程继承调用环境，包括 `LLBOT_INSTANCE`、`LLBOT_WEBUI_HOST`、`LLBOT_WEBUI_PORT`、`LLBOT_LOG_LEVEL`、`PROTOCOL`、`CDN` 和 `AUTH_TOKEN`，由 LLBot 和插件应用，并处理与同名启动参数的覆盖关系。

## 生命周期

- LLBot 的子进程句柄保存在 `SharedChild = Arc<Mutex<Option<GroupChild>>>` 中，由信号 handler 和主等待循环共享；启动前为 `None`
- 信号 handler 在 spawn 之前注册，采用两阶段停机：
  - **第一次 Ctrl+C / SIGTERM / SIGHUP**：请求优雅停止并记录 35 秒截止时间。Windows 上因 `command-group` 不设 `CREATE_NEW_PROCESS_GROUP`，控制台 Ctrl+C 同步送达 `llbot.js` / `llbot-manager.js`；Unix 上向 `llbot.js` PID 转发 `SIGINT` / `SIGTERM`。管理器收到信号后通过 IPC 在 25 秒内逐一停止所有实例并退出
  - **第二次 Ctrl+C / 信号，或超过 35 秒未退出**：调用 `GroupChild::kill()` 强制结束整个进程组
- `--update` 检测到运行中的旧 CLI 进程并经用户确认关闭时，也先请求优雅停止（Windows 通过脱离控制台的辅助进程发送 `CTRL_C_EVENT` 并等待最多 35 秒，Unix 先发 `SIGTERM`），超时或失败后再回退到强制结束
- 主循环每 100ms 调用 `try_wait()`；LLBot 退出后 CLI 跟随退出，并使用 LLBot 的退出码（优雅停机且无退出码时返回 `0`，超时或异常时返回 `1`）
- Windows 调用 `src/windows_job.rs` 的 `assign_to_job_object`，创建带 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` 的 Job Object。句柄故意保持打开，CLI 异常退出时由系统关闭句柄并清理整棵进程树；Windows 8+ 的嵌套 job 可与 `command_group` 的 job 配合使用
- 所有平台都通过命令行参数 `--parent-pid=<PID>` 传入 CLI 的进程 ID。`llbot.js` 与 `llbot-manager.js` 每秒检查一次父进程，父进程消失时自动优雅停止所有实例并退出

## 输出转发

`forward_lines` 为 LLBot 的 stdout / stderr 各启动一个线程，逐行转发到 CLI 对应的输出流。
输出不加进程名前缀，保留登录二维码的 ASCII art 排版；遇到非 UTF-8 的行时跳过该行并继续转发后续日志。

## 登录信息

登录状态、二维码和 Auth Token 管理由 LLBot WebUI 提供（`/api/login-info`、`/api/login-qrcode`、`/api/auth-token` 等）。CLI 转发 LLBot 自身的终端输出，不再轮询旧的登录命名管道，也不根据 QQ 号设置控制台标题。

## 平台差异

CLI 启动 LLBot 的逻辑是平台无关的：Windows / Linux / macOS 通过相同的 `llbot_command`
和 `group_spawn()` 启动子进程。`src/main.rs` 中的平台分支负责以下功能：

| 位置 | 平台 | 作用 |
|------|------|------|
| `util::resolve_app_root` | 全平台 | CLI 随机名二进制位于 `<root>/bin/`（由根目录 `LuckyLillia.cmd` / `LuckyLillia.sh` 调用），进程自动把上级识别为应用根目录 |
| `util::clear_console_title` | Windows only | 清空控制台窗口标题，见 [windows-branding.md](windows-branding.md) |
| `windows_job::assign_to_job_object` | Windows only | Job Object 兜底杀子进程 |
| `signal_hook` 的 SIGHUP / SIGTERM handler | **unix only** | 处理终端关闭和终止信号；Windows 使用 ctrlc + Job Object |
| 给 node 补 `+x` 权限 | **非 Windows** | 为缺少执行位的 node 添加执行权限 |

Unix 使用信号处理和进程组清理子进程，Windows 额外使用 Job Object。Node.js 下载产物按目标平台选择。

`release.yml` 四个 target 全建（win-x64 / linux-x64 / linux-arm64 / macos-arm64），
启动逻辑的改动发版时四个平台同时拿到。

`build.rs` 的版本资源（`FileDescription` 等）只在 Windows 生效，winres 在其它平台不编译版本资源。
