# LuckyLillia CLI

LuckyLillia Bot 的命令行启动器。首次运行会自动下载 Node.js 和 LLBot，之后用 `--update` 更新。

## 快速开始

```bash
./LuckyLillia.sh                 # Windows: LuckyLillia.cmd
```

启动后打开 WebUI（默认端口 3080）进行设置。

登录 QQ 账号需要 **NTQQ 协议**插件，在 WebUI →「插件」里安装，或启动时安装：

```bash
./LuckyLillia.sh --plugin @luckylillia-dev/plugin-nt-protocol
```

只用 QQ 官方机器人（AppID 登录）时不需要。

NTQQ 协议需要 Auth Token（[获取](https://auth.luckylillia.com)），任选一种方式提供：

- 在 WebUI 中填写
- 写入 `bin/llbot/data/plugin-data/@luckylillia-dev+plugin-nt-protocol/auth_token.txt`
- 设置环境变量 `AUTH_TOKEN`

## 登录方式

以下两种方式都由 NTQQ 协议插件提供：

| 方式 | 参数 | 说明 |
|------|------|------|
| NativeQQ | `--ntqq-mode=native` | 桥接已安装的官方 QQ 客户端（需自行安装 QQ） |
| 纯协议 | `--ntqq-mode=direct` | 不需要 QQ 客户端 |

不指定时使用插件中保存的设置，默认纯协议。

## 参数

CLI 自己只有三个参数：`--update`（更新 CLI 和 LLBot）、`-h, --help`、`-v, --version`。其他参数都原样交给 LLBot，由本体和插件解析。

LLBot 本体的参数：

| 参数 | 说明 |
|------|------|
| `--instance=<名字>` | 选择实例，默认 `default` |
| `--webui-port=<端口>` | WebUI 端口，默认 `3080` |
| `--plugin <包名>` | 安装（没装时）并启用插件 |
| `--plugin-config <插件>:<字段>=<值>` | 启动时写入插件配置 |
| `--debug` | 调试模式 |

NTQQ 协议插件的参数：

| 参数 | 说明 |
|------|------|
| `--ntqq-mode=<native\|direct>` | 登录方式 |
| `--ntqq-account=<QQ号>` | 启动时自动登录的账号 |
| `--ntqq-protocol=<平台>` | 纯协议模拟的客户端：`linux` / `windows` / `macos` / `watch` |
| `--ntqq-sign-cdn=<cf\|china>` | 签名服务线路，默认 `cf` |
| `--ntqq-qq-path=<路径>` | NativeQQ 启动的 QQ 可执行文件，留空自动检测 |

插件的参数只在插件已安装时生效，第一次启动可以和 `--plugin` 一起写。它们会保存到插件配置里，之后不带参数启动也沿用。OneBot 11、Milky、Satori 也有类似的参数，如 `--onebot-ws-port`、`--milky-port`、`--satori-port`，完整列表见 [LLBot 文档](https://github.com/LuckyLilliaDev/LuckyLilliaBot/blob/main/docs/publishing.md#声明启动参数和环境变量)。

插件开发和排障：`--plugin-dir=<目录>`（可重复）、`--plugin-hmr`、`--dev`、`--dump-packets[=<文件>]`、`--cmd-whitelist`。

`--plugin-dir`、`--ntqq-qq-path`、`--dump-packets` 的相对路径按当前目录解析。

## 环境变量

- LLBot：`LLBOT_INSTANCE`、`LLBOT_WEBUI_HOST`、`LLBOT_WEBUI_PORT`、`LLBOT_LOG_LEVEL`
- NTQQ 协议插件：`NTQQ_MODE`、`NTQQ_ACCOUNT`、`NTQQ_PROTOCOL`、`NTQQ_SIGN_CDN`、`NTQQ_QQ_PATH`（对应上表的参数），以及 `AUTH_TOKEN`

同名命令行参数优先。

## 示例

```bash
# 第一次启动：安装 NTQQ 协议插件，纯协议登录
./LuckyLillia.sh --plugin @luckylillia-dev/plugin-nt-protocol --ntqq-mode=direct --ntqq-account=123456789

# NativeQQ 登录（Linux）
./LuckyLillia.sh --headed --ntqq-qq-path=/opt/QQ/qq --ntqq-account=123456789

# 再开一个实例
./LuckyLillia.sh --instance=second --webui-port=3081
```

## 目录

```
LuckyLillia.cmd / LuckyLillia.sh
bin/
  <random>(.exe)   # CLI 启动器本体
  llbot/
    llbot.js
    data/
      instances/     # 各实例的配置
      plugins/       # 已安装的插件
      plugin-data/   # 插件数据（含 NTQQ 协议的 auth_token.txt）
```

## 支持平台

Windows x64、Linux x64、Linux arm64、macOS arm64

更多说明：[进程模型](docs/process-model.md)
