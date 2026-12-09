# Windows 品牌名

进程在任务管理器、文件属性、`--version` 里显示成什么，由三套互不相干的机制决定。改一处不会带动另外两处。

## 三个来源

| 显示位置 | 来源 | 在哪里改 |
|----------|------|----------|
| 任务管理器"进程"页名称列、文件属性的"文件说明" | PE 版本资源 `FileDescription`（为空时任务管理器自动回退显示当前 exe 文件名） | `build.rs` 的 `res.set(...)`（已全部显式置空） |
| 任务管理器"详细信息"页名称列 | exe 文件名 | CI 打包阶段生成随机名放进 `bin/<random>.exe`（外层由 `LuckyLillia.cmd` 调用） |
| `--version` / `--help` 首行 | 代码中的品牌字符串和 Cargo 版本号 | `src/main.rs`（版本）/ `src/cli.rs` 的 `print_help`（帮助） |

## winres 的默认值会漏

`winres::WindowsResource::new()` 默认用 **Cargo package name**（`llbot-cli`）填 `FileDescription` 和
`ProductName`，不是用 `description` 字段；`InternalName` / `OriginalFilename` 它**留空**。

所以如果不显式覆盖，哪怕 exe 已经随机命名，任务管理器和 `GetFileVersionInfo` 仍会暴露 `llbot-cli`。
`build.rs` 现在将 `ProductName` / `FileDescription` / `InternalName` / `OriginalFilename` / `CompanyName` /
`Comments` / `LegalCopyright` 全部显式设为空字符串，并在 Release 传入 `/DEBUG:NONE` 去除 `RSDS` PDB 调试路径，
使 PE 版本资源和任务管理器显示名全部跟随 `bin/<random>.exe` 的随机文件名。

不靠改 `[package] name` 解决的原因：

- winres 只从 package name 取两个字段，`InternalName` / `OriginalFilename` 仍要显式设，等于两处都得动
- 显式 set 不依赖 winres 的默认行为，以后谁动了 package name 也不会悄悄改掉任务管理器里的显示
- npm 包名和 Cargo package name 无关：CLI 从 `@luckylillia-dev/cli-<os>-<arch>` 更新（`src/updater.rs` 的
  `cli_package`）。2.1.5 及之前的版本从 `llbot-cli-<os>-<arch>` 更新，旧包名不再发布，这些版本要手动下载新版

`src/updater.rs` 里的 `llbot-cli-*` 字符串是临时目录名，CI 里的 `llbot-cli-*`（`release.yml` 的 `npm_pkg` /
artifact 名）是构建产物名，都与显示无关，也不读 Cargo package name。

## 排查陷阱: 任务管理器按路径缓存显示名

**任务管理器在自己启动时解析 exe 路径 -> 显示名并缓存，之后同路径的新进程直接复用。**
改了版本资源重新构建后，开着的任务管理器仍然显示旧名字，看起来像是改动没生效。

实测时间线（2.1.4 开发时踩的）：任务管理器 10:29:42 启动，当时磁盘上的 exe 还是 `llbot-cli`；
10:38 重新构建成 `LuckyLillia`，10:41 启动的新进程在那个任务管理器里**仍然显示 `llbot-cli`**。

**关掉任务管理器重开**即可。只影响开发机，最终用户是全新路径没有缓存。

不依赖任务管理器确认改动是否生效，用这三条（第一条最硬，读的是进程实际加载的映像）：

```powershell
(Get-Process -Id <PID>).MainModule.FileVersionInfo | Format-List FileDescription,ProductName,FileVersion
(Get-Item 'target\release\LuckyLillia.exe').VersionInfo | Format-List FileDescription,ProductName
# PE 里是否还残留旧名 (版本资源是 UTF-16LE, 所以要按宽字符搜)
python -c "d=open(r'target\release\LuckyLillia.exe','rb').read(); print(d.count('llbot-cli'.encode('utf-16-le')))"
```

最后一条返回 0 就说明版本资源里没有旧名了；ASCII 搜 `llbot-cli` 会命中 `updater.rs` 的 npm 包名
字符串，那是正常的，别误判。

排查时还确认过几个**不是**元凶的地方，下次可以跳过：PE manifest（这个 exe 没有）、
指向 exe 的快捷方式、注册表 Run 自启项、`MuiCache` 的 `FriendlyAppName`
（`HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache`，
里面只有已不存在的 `llbot.exe` 路径的残留条目）。

## CLI 随机文件名布局与自更新

全平台 CLI 发行包都在 CI 打包阶段直接生成随机文件名放入 `bin/`，根目录保留统一入口脚本，CLI 本体不再内置运行时改名逻辑：

- Windows（`LuckyLillia-win-x64.zip`）：`LuckyLillia.cmd`（源码 `scripts/start-win.cmd`）+ `bin/<random>.exe`
- Linux（`LuckyLillia-linux-x64.zip` / `LuckyLillia-linux-arm64.zip`）：`LuckyLillia.sh`（源码 `scripts/start-linux.sh`）+ `bin/<random>`
- macOS（`LuckyLillia-macos-arm64.tar.xz`）：`LuckyLillia.sh`（源码 `scripts/start-mac.sh`）+ `bin/<random>`

进程启动后：

- `util::resolve_app_root` 识别 `<root>/bin/`（同级存在 `llbot/` 子目录）并将 `<root>` 作为应用根目录，同时**不修改调用者的当前工作目录**（保证 `--plugin-dir` 等相对路径参数语义不变）；
- Windows 下在 `--help` / `--version` 之外调用 `util::clear_console_title` 将控制台窗口标题设为空白；
- 执行 `--update` 时，Windows 通过 `updater::check_running_processes` 按映像路径扫描 `<root>\bin\` 识别所有随机名运行实例，`self_update` 直接原地覆盖 `current_exe`（`<root>/bin/<random>`），保留原随机文件名并把备份放在 `bin/` 内。
