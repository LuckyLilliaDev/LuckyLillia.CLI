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

`--help` / `--version` 只依赖 CLI 自身，在 Windows 自我改名之前返回，不触发组件下载或改名。CLI 不预检查 Auth Token 文件；LLBot 可以读取文件或 `AUTH_TOKEN`，也可以先启动 WebUI，等待用户录入 Token。

## CLI 的参数契约

`src/cli.rs` 集中维护选项清单、解析及帮助。改 LLBot 启动参数时，对照 Bot 的实际消费者，避免只更新帮助或透传清单的一处。

| 参数 | 行为 |
|------|------|
| `--qq` / `-q` | 快速登录 QQ 号；未指定实例时，LLBot 可选用已有的同名 QQ 实例 |
| `--instance` | 指定本次启动的目标实例（默认 `default`，单实例参数如 `-q` / `--protocol` 作用于它，多实例在 WebUI 中统一管理） |
| `--webui-port` | 覆盖统一 WebUI 网关端口，Bot 接受 `1–65535`，默认读取 `data/manager.json`（初始 `3080`） |
| `--direct` | 固定纯协议登录 |
| `--nativeqq` / `--nativeqq-config` | 固定 NativeQQ 桥接，后者同时指定配置文件 |
| `--qq-path` | 指定 QQ 可执行文件；正常启动时，CLI 解析的此选项要求同时出现 `--nativeqq` 或 `--nativeqq-config` |
| `--protocol` / `-p` | 选择协议平台，不自动选择纯协议登录 |
| `--cdn` / `--debug` | 接入点 CDN / 调试开关 |
| `--plugin-dir` / `--plugin-hmr` | 追加插件扫描目录（可重复）/ 开启插件热重载 |
| `--dev` | 使用 development 原生包和 `data/auth_token.dev.txt` |
| `--dump-packets[=<file.csv>]` | 纯协议 SSO 抓包，可选路径只支持 `=` 写法 |
| `--cmd-whitelist` | 纯协议排障，限制可发送的出站命令 |
| `--update` | CLI 自己执行更新后退出 |
| `--help` / `-h`、`--version` / `-v` | CLI 自己输出帮助或版本后退出 |

必填值支持 `--name=value` 和 `--name value`，已知选项规范为长名，值用 `--name=value` 传递。保留重复的 `--plugin-dir`。选项值的具体业务含义及验证由 Bot 决定，CLI 负责识别参数、缺值、开关带值和必要的组合约束。

已知路径选项 `--nativeqq-config`、`--qq-path`、`--plugin-dir` 及 `--dump-packets=<file>` 按调用 CLI 时的当前目录转换为绝对路径。Windows 分发名改名重启时保留调用目录，确保这些相对路径的基准不变。

未知或过时的选项报错退出 `2`，不会默默丢弃。`--headless` 的替代项为 `--direct`，`--pmhq` / `--no-headless` 的替代项为 `--nativeqq`，`--pmhq-config` 的替代项为 `--nativeqq-config`；旧的 QQ 控制台、工作目录和随 QQ 退出等选项已移除。

第一个 `--` 后的参数保持原样传给 LLBot，不再作为 CLI 选项解析。因此 `-- --update` 不更新 CLI，`--` 后的相对路径由 LLBot 按 `bin/llbot` 解析。这是使用新版 LLBot 参数的扩展入口，CLI 不替它校验或改写。

## 登录方式与环境变量

未给登录方式参数时，LLBot 使用实例保存的设置。新实例默认 `mode=nativeqq`，纯协议的默认平台为 `macos`；旧实例可保留迁移后的 `direct` / `linux` 等设置。`--nativeqq` 或 `--nativeqq-config` 固定桥接，`--direct` 固定纯协议；同时给出时桥接优先。`--protocol` / `-p` 只固定协议平台，不改变登录方式。NativeQQ 需要用户已安装 QQ，启动 QQ 和快速登录由 Bot 控制。

子进程继承调用环境，包括 `LLBOT_INSTANCE`、`LLBOT_WEBUI_HOST`、`LLBOT_WEBUI_PORT`、`LLBOT_LOG_LEVEL`、`PROTOCOL`、`CDN` 和 `AUTH_TOKEN`。LLBot 应用这些值，并处理相应启动参数的覆盖关系，例如 `--instance` > `LLBOT_INSTANCE`、`--webui-port` > `LLBOT_WEBUI_PORT`、`--protocol` > `PROTOCOL`、`--cdn` > `CDN`。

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
| `util::normalize_process_name` | Windows only | exe 自我改名，见 [windows-branding.md](windows-branding.md) |
| `windows_job::assign_to_job_object` | Windows only | Job Object 兜底杀子进程 |
| `signal_hook` 的 SIGHUP / SIGTERM handler | **unix only** | 处理终端关闭和终止信号；Windows 使用 ctrlc + Job Object |
| 给 node 补 `+x` 权限 | **非 Windows** | 为缺少执行位的 node 添加执行权限 |

Unix 使用信号处理和进程组清理子进程，Windows 额外使用 Job Object。Node.js 下载产物按目标平台选择。

`release.yml` 四个 target 全建（win-x64 / linux-x64 / linux-arm64 / macos-arm64），
启动逻辑的改动发版时四个平台同时拿到。

`build.rs` 的版本资源（`FileDescription` 等）只在 Windows 生效，winres 在其它平台不编译版本资源。
