# LuckyLillia CLI

LuckyLillia Bot 的命令行启动器。首次运行会自动下载 Node.js 和 LLBot，之后用 `--update` 更新。

## 快速开始

```bash
./LuckyLillia                    # Windows: LuckyLillia.exe
```

启动后打开 WebUI（默认端口 3080）进行设置。

登录 QQ 账号需要 **NTQQ 协议**插件，在 WebUI →「插件」里安装，或启动时安装：

```bash
./LuckyLillia --plugin @luckylillia-dev/plugin-nt-protocol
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
| NativeQQ | `--nativeqq` | 桥接已安装的官方 QQ 客户端（需自行安装 QQ） |
| 纯协议 | `--direct` | 不需要 QQ 客户端 |

不指定时使用插件中保存的设置，默认 NativeQQ。

## 参数

CLI 自己只有三个参数：`--update`（更新 CLI 和 LLBot）、`-h, --help`、`-v, --version`。其他参数都原样交给 LLBot，由本体和插件解析。常用的有：

| 参数 | 说明 |
|------|------|
| `-q, --qq=<QQ号>` | 快速登录 |
| `--instance=<名字>` | 选择实例，默认 `default` |
| `--webui-port=<端口>` | WebUI 端口，默认 `3080` |
| `--direct` | 纯协议登录 |
| `--nativeqq` | NativeQQ 登录 |
| `--nativeqq-config=<文件>` | NativeQQ 配置文件 |
| `--qq-path=<路径>` | QQ 可执行文件，需配合 `--nativeqq` |
| `-p, --protocol=<平台>` | 协议平台：`linux` / `windows` / `macos` / `watch` |
| `--cdn=<cf\|china>` | 接入点，默认 `cf` |
| `--plugin <包名>` | 安装（没装时）并启用插件 |
| `--debug` | 调试模式 |

插件开发和排障：`--plugin-dir=<目录>`（可重复）、`--plugin-hmr`、`--dev`、`--dump-packets[=<文件>]`、`--cmd-whitelist`。

`--plugin-dir`、`--nativeqq-config`、`--qq-path`、`--dump-packets` 的相对路径按当前目录解析。

## 环境变量

`LLBOT_INSTANCE`、`LLBOT_WEBUI_HOST`、`LLBOT_WEBUI_PORT`、`LLBOT_LOG_LEVEL`、`PROTOCOL`、`CDN`、`AUTH_TOKEN`。同名命令行参数优先。

## 示例

```bash
# 纯协议登录（已装 NTQQ 协议插件）
./LuckyLillia --direct -q 123456789

# NativeQQ 登录（Linux）
./LuckyLillia --nativeqq --qq-path=/opt/QQ/qq -q 123456789

# 再开一个实例
./LuckyLillia --instance=second --webui-port=3081
```

## 目录

```
LuckyLillia(.exe)
bin/llbot/
  llbot.js
  data/
    instances/     # 各实例的配置
    plugins/       # 已安装的插件
    plugin-data/   # 插件数据（含 NTQQ 协议的 auth_token.txt）
```

## 支持平台

Windows x64、Linux x64、Linux arm64、macOS arm64

更多说明：[进程模型](docs/process-model.md)
