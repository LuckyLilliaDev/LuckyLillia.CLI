//! CLI 动作和 LLBot 启动参数；同一份参数表用于解析和帮助输出。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Run,
    Help,
    Version,
    Update,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CommandLine {
    pub action: Action,
    pub llbot_args: Vec<String>,
}

#[derive(Clone, Copy)]
enum Kind {
    Action(Action),
    Flag,
    Value(&'static str),
    Path(&'static str),
    OptionalPath(&'static str),
}

struct OptionSpec {
    name: &'static str,
    alias: Option<&'static str>,
    kind: Kind,
    help: &'static str,
}

impl OptionSpec {
    fn usage(&self) -> String {
        let mut usage = match self.kind {
            Kind::Action(_) | Kind::Flag => self.name.to_string(),
            Kind::Value(value) | Kind::Path(value) => format!("{} <{}>", self.name, value),
            Kind::OptionalPath(value) => format!("{}[=<{}>]", self.name, value),
        };
        if let Some(alias) = self.alias {
            usage.push_str(&format!(", {}", alias));
        }
        usage
    }
}

const OPTIONS: &[OptionSpec] = &[
    OptionSpec {
        name: "--help",
        alias: Some("-h"),
        kind: Kind::Action(Action::Help),
        help: "显示帮助",
    },
    OptionSpec {
        name: "--version",
        alias: Some("-v"),
        kind: Kind::Action(Action::Version),
        help: "显示 CLI 版本",
    },
    OptionSpec {
        name: "--update",
        alias: None,
        kind: Kind::Action(Action::Update),
        help: "检查并执行 CLI / LLBot 更新",
    },
    OptionSpec {
        name: "--qq",
        alias: Some("-q"),
        kind: Kind::Value("number"),
        help: "指定快速登录 QQ 号",
    },
    OptionSpec {
        name: "--protocol",
        alias: Some("-p"),
        kind: Kind::Value("name"),
        help: "指定协议：linux / macos / windows / watch",
    },
    OptionSpec {
        name: "--cdn",
        alias: None,
        kind: Kind::Value("cf|china"),
        help: "授权接入点（默认 cf，可由 CDN 环境变量指定）",
    },
    OptionSpec {
        name: "--debug",
        alias: None,
        kind: Kind::Flag,
        help: "开启调试日志",
    },
    OptionSpec {
        name: "--direct",
        alias: None,
        kind: Kind::Flag,
        help: "使用纯协议登录，无需 QQ 客户端",
    },
    OptionSpec {
        name: "--nativeqq",
        alias: None,
        kind: Kind::Flag,
        help: "使用官方 QQ 客户端桥接，QQ 需自行安装",
    },
    OptionSpec {
        name: "--nativeqq-config",
        alias: None,
        kind: Kind::Path("file"),
        help: "指定 NativeQQ JSON 配置文件，同时选择桥接登录",
    },
    OptionSpec {
        name: "--qq-path",
        alias: None,
        kind: Kind::Path("path"),
        help: "QQ 可执行文件，需配合 --nativeqq 或 --nativeqq-config",
    },
    OptionSpec {
        name: "--instance",
        alias: None,
        kind: Kind::Value("name"),
        help: "指定本次启动的目标实例（默认 default，单实例参数作用于它；多实例在 WebUI 中统一管理）",
    },
    OptionSpec {
        name: "--webui-port",
        alias: None,
        kind: Kind::Value("port"),
        help: "覆盖统一 WebUI 网关端口（默认读取 data/manager.json，初始 3080）",
    },
    OptionSpec {
        name: "--plugin-dir",
        alias: None,
        kind: Kind::Path("path"),
        help: "增加插件目录，可重复指定",
    },
    OptionSpec {
        name: "--plugin-hmr",
        alias: None,
        kind: Kind::Flag,
        help: "监听插件目录并热重载",
    },
    OptionSpec {
        name: "--dev",
        alias: None,
        kind: Kind::Flag,
        help: "开发模式，使用开发原生包和 auth_token.dev.txt",
    },
    OptionSpec {
        name: "--dump-packets",
        alias: None,
        kind: Kind::OptionalPath("file.csv"),
        help: "抓包，文件含明文数据和密钥；不指定路径时写入 data/packets",
    },
    OptionSpec {
        name: "--cmd-whitelist",
        alias: None,
        kind: Kind::Flag,
        help: "仅供排障，限制出站命令，会阻止普通业务调用",
    },
];

fn action_priority(action: Action) -> u8 {
    match action {
        Action::Run => 0,
        Action::Update => 1,
        Action::Version => 2,
        Action::Help => 3,
    }
}

fn unknown_argument(name: &str) -> String {
    match name {
        "--headless" => "--headless 已移除，请使用 --direct 选择纯协议登录。".to_string(),
        "--pmhq" | "--no-headless" => {
            "旧桥接参数已移除，请使用 --nativeqq 选择官方 QQ 客户端桥接。".to_string()
        }
        "--pmhq-config" => {
            "--pmhq-config 已移除，请使用 --nativeqq-config 指定 NativeQQ 配置文件。".to_string()
        }
        _ if name.starts_with('-') => format!(
            "不认识的参数 {}，请使用 --help 查看用法；扩展参数可放在 -- 后原样传给 LLBot。",
            name
        ),
        _ => "不接受位置参数，请使用 --help 查看用法；扩展参数可放在 -- 后原样传给 LLBot。"
            .to_string(),
    }
}

fn absolute_path(value: &str, name: &str) -> Result<String, String> {
    std::path::absolute(value)
        .map_err(|_| format!("无法解析 {} 的路径，请检查启动目录和路径格式。", name))?
        .into_os_string()
        .into_string()
        .map_err(|_| format!("{} 的绝对路径无法表示为 Unicode 字符串。", name))
}

/// NTQQ 协议插件：--direct 和 --nativeqq 是它的登录方式，LLBot 本体没有这个插件时两者都不起作用。
pub const NT_PROTOCOL_PLUGIN: &str = "@luckylillia-dev/plugin-nt-protocol";

/// 指定了 NTQQ 协议插件的登录方式时，再让 LLBot 启用这个插件（没装时先安装）。
/// 只看最终参数，-- 后原样传入的登录方式同样算数；已经提到这个插件时不再重复添加。
pub fn with_protocol_plugin(args: &[String]) -> Vec<String> {
    let mut args = args.to_vec();
    let login_mode = args.iter().any(|arg| arg == "--direct") || selects_nativeqq(&args);
    if login_mode && !args.iter().any(|arg| arg.contains(NT_PROTOCOL_PLUGIN)) {
        args.push(format!("--plugin={}", NT_PROTOCOL_PLUGIN));
    }
    args
}

fn selects_nativeqq(args: &[String]) -> bool {
    if args.iter().any(|arg| arg == "--nativeqq") {
        return true;
    }
    // 与 NTQQ 协议插件的解析一致：第一个 = 写法优先于空格写法，空值不选桥接。
    // 检查的是最终 argv，因此 -- 后原样传入的桥接参数也可满足 --qq-path 的要求。
    if let Some(value) = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--nativeqq-config="))
    {
        return !value.is_empty();
    }
    args.iter()
        .position(|arg| arg == "--nativeqq-config")
        .and_then(|index| args.get(index + 1))
        .is_some_and(|value| !value.is_empty() && !value.starts_with('-'))
}

pub fn parse(args: &[String]) -> Result<CommandLine, String> {
    let mut parsed = CommandLine {
        action: Action::Run,
        llbot_args: Vec::new(),
    };
    let mut parsed_qq_path = false;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            parsed.llbot_args.extend_from_slice(&args[i + 1..]);
            break;
        }
        let (name, inline_value) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (arg.as_str(), None),
        };
        let spec = OPTIONS
            .iter()
            .find(|spec| spec.name == name || spec.alias == Some(name))
            .ok_or_else(|| unknown_argument(name))?;

        match spec.kind {
            Kind::Action(_) | Kind::Flag => {
                if inline_value.is_some() {
                    return Err(format!(
                        "参数 {} 不接受值，请使用 --help 查看用法。",
                        spec.name
                    ));
                }
                if let Kind::Action(action) = spec.kind {
                    if action_priority(action) > action_priority(parsed.action) {
                        parsed.action = action;
                    }
                } else {
                    parsed.llbot_args.push(spec.name.to_string());
                }
            }
            Kind::Value(_) | Kind::Path(_) => {
                let value = if let Some(value) = inline_value {
                    value
                } else {
                    let value = args
                        .get(i + 1)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or_else(|| {
                            format!("参数 {} 缺少值，请使用 --help 查看用法。", spec.name)
                        })?;
                    i += 1;
                    value.as_str()
                };
                if value.is_empty() {
                    return Err(format!("参数 {} 的值不能为空。", spec.name));
                }
                let value = if matches!(spec.kind, Kind::Path(_)) {
                    absolute_path(value, spec.name)?
                } else {
                    value.to_string()
                };
                parsed.llbot_args.push(format!("{}={}", spec.name, value));
                parsed_qq_path |= spec.name == "--qq-path";
            }
            Kind::OptionalPath(_) => {
                if let Some(value) = inline_value {
                    if value.is_empty() {
                        return Err(format!("参数 {} 的路径不能为空。", spec.name));
                    }
                    parsed.llbot_args.push(format!(
                        "{}={}",
                        spec.name,
                        absolute_path(value, spec.name)?
                    ));
                } else {
                    // LLBot 只接受 --dump-packets[=file]，空格后的内容不是它的路径。
                    parsed.llbot_args.push(spec.name.to_string());
                }
            }
        }
        i += 1;
    }
    if parsed_qq_path && parsed.action == Action::Run && !selects_nativeqq(&parsed.llbot_args) {
        return Err(
            "参数 --qq-path 需要配合 --nativeqq 或非空的 --nativeqq-config 使用；请使用 --help 查看用法。"
                .to_string(),
        );
    }
    Ok(parsed)
}

pub fn print_help() {
    println!("LuckyLillia {}", env!("CARGO_PKG_VERSION"));
    println!();
    println!("LLBot CLI 启动器");
    println!("用法：LuckyLillia [选项] [-- LLBot 扩展参数...]");
    println!();
    println!("QQ 账号登录（--direct 纯协议、--nativeqq 官方 QQ 客户端桥接）由 NTQQ 协议插件提供，");
    println!("指定其中之一时会自动安装并启用该插件；不指定时沿用插件中保存的登录方式。");
    println!();
    println!("CLI 参数：");
    for spec in OPTIONS
        .iter()
        .filter(|spec| matches!(spec.kind, Kind::Action(_)))
    {
        println!("  {:<36} {}", spec.usage(), spec.help);
    }
    println!("  多个 CLI 动作同时出现时，优先级为帮助 > 版本 > 更新。");
    println!();
    println!("LLBot 参数：");
    for spec in OPTIONS
        .iter()
        .filter(|spec| !matches!(spec.kind, Kind::Action(_)))
    {
        println!("  {:<36} {}", spec.usage(), spec.help);
    }
    println!();
    println!("带值参数支持 --name=value 和 --name value；--dump-packets 的可选路径只接受 = 写法。");
    println!("路径参数按 CLI 启动目录转为绝对路径，含空格的路径请加引号。");
    println!("-- 后的参数原样传给 LLBot，不解析 CLI 动作，也不转换其中的路径。");
    println!("Auth Token 可在 WebUI 录入，也可写入 bin/llbot/data/plugin-data/@luckylillia-dev+plugin-nt-protocol/auth_token.txt 或使用 AUTH_TOKEN 环境变量。");
    println!();
    println!("示例：");
    println!("  LuckyLillia --direct -p macos");
    println!("  LuckyLillia --nativeqq -q 123456789");
    println!("  LuckyLillia --webui-port 3081");
    println!("  LuckyLillia --update");
}

#[cfg(test)]
mod tests {
    use super::{parse, with_protocol_plugin, Action, CommandLine, NT_PROTOCOL_PLUGIN};

    fn parse_strs(args: &[&str]) -> Result<CommandLine, String> {
        parse(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
    }

    fn absolute(value: &str) -> String {
        std::path::absolute(value)
            .unwrap()
            .into_os_string()
            .into_string()
            .unwrap()
    }

    #[test]
    fn defaults_to_run_without_injecting_login_options() {
        assert_eq!(
            parse_strs(&[]).unwrap(),
            CommandLine {
                action: Action::Run,
                llbot_args: vec![]
            }
        );
        assert_eq!(
            parse_strs(&["--qq-path=QQ.exe", "--nativeqq"])
                .unwrap()
                .llbot_args,
            [
                format!("--qq-path={}", absolute("QQ.exe")),
                "--nativeqq".to_string()
            ]
        );
    }

    #[test]
    fn forwards_all_switches_and_leaves_mode_precedence_to_llbot() {
        let switches = [
            "--direct",
            "--nativeqq",
            "--debug",
            "--plugin-hmr",
            "--dev",
            "--cmd-whitelist",
        ];
        assert_eq!(parse_strs(&switches).unwrap().llbot_args, switches);
    }

    #[test]
    fn normalizes_scalar_forms_and_aliases_without_reordering() {
        assert_eq!(
            parse_strs(&[
                "-q",
                "123456789",
                "-p=darwin",
                "--cdn",
                "China",
                "--instance=bot2",
                "--webui-port",
                "3081",
                "--qq=987654321",
                "--protocol",
                "watch",
                "-q=234567890",
                "-p",
                "macos",
            ])
            .unwrap()
            .llbot_args,
            [
                "--qq=123456789",
                "--protocol=darwin",
                "--cdn=China",
                "--instance=bot2",
                "--webui-port=3081",
                "--qq=987654321",
                "--protocol=watch",
                "--qq=234567890",
                "--protocol=macos",
            ]
        );
    }

    #[test]
    fn leaves_value_validation_to_llbot() {
        let values = [
            "--protocol=future",
            "--webui-port=not-a-port",
            "--instance=invalid:name",
            "--cdn=edge",
            "--qq=not-a-number",
        ];
        assert_eq!(parse_strs(&values).unwrap().llbot_args, values);
    }

    #[test]
    fn resolves_paths_without_requiring_files_and_preserves_repeated_plugin_dirs() {
        let args = [
            "--plugin-dir",
            "不存在的插件 目录/一",
            "--nativeqq-config=不存在的配置 目录/桥接.json",
            "--qq-path",
            "不存在的 QQ 目录/QQ.exe",
            "--plugin-dir=不存在的插件 目录/二",
        ];
        assert_eq!(
            parse_strs(&args).unwrap().llbot_args,
            [
                format!("--plugin-dir={}", absolute("不存在的插件 目录/一")),
                format!(
                    "--nativeqq-config={}",
                    absolute("不存在的配置 目录/桥接.json")
                ),
                format!("--qq-path={}", absolute("不存在的 QQ 目录/QQ.exe")),
                format!("--plugin-dir={}", absolute("不存在的插件 目录/二")),
            ]
        );
    }

    #[test]
    fn packet_dump_accepts_an_optional_equals_path_without_consuming_the_next_arg() {
        assert_eq!(
            parse_strs(&["--dump-packets", "--debug"])
                .unwrap()
                .llbot_args,
            ["--dump-packets", "--debug"]
        );
        assert_eq!(
            parse_strs(&["--dump-packets=抓包 logs/session.csv"])
                .unwrap()
                .llbot_args,
            [format!(
                "--dump-packets={}",
                absolute("抓包 logs/session.csv")
            )]
        );
        assert!(parse_strs(&["--dump-packets", "session.csv"]).is_err());
        assert!(parse_strs(&["--dump-packets="]).is_err());
    }

    #[test]
    fn required_values_must_be_present_and_nonempty() {
        for option in [
            "--qq",
            "-q",
            "--protocol",
            "-p",
            "--cdn",
            "--instance",
            "--webui-port",
            "--qq-path",
            "--nativeqq-config",
            "--plugin-dir",
        ] {
            for args in [
                vec![option.to_string()],
                vec![format!("{}=", option)],
                vec![option.to_string(), String::new()],
                vec![option.to_string(), "--debug".to_string()],
                vec![option.to_string(), "--".to_string()],
            ] {
                assert!(parse(&args).is_err(), "accepted missing value: {:?}", args);
            }
        }
    }

    #[test]
    fn switches_and_actions_reject_values_without_echoing_them() {
        for option in [
            "--direct",
            "--nativeqq",
            "--debug",
            "--plugin-hmr",
            "--dev",
            "--cmd-whitelist",
            "--help",
            "-h",
            "--version",
            "-v",
            "--update",
        ] {
            let error = parse(&[format!("{}=private-value", option)]).unwrap_err();
            assert!(!error.contains("private-value"));
        }
    }

    #[test]
    fn rejects_unknown_and_positional_args_without_echoing_values() {
        for arg in [
            "--unknown=private-value",
            "private-value",
            "--auth-token=private-value",
        ] {
            let error = parse_strs(&[arg]).unwrap_err();
            assert!(error.contains("--help"));
            assert!(!error.contains("private-value"));
            if arg.starts_with('-') {
                assert!(error.contains(arg.split('=').next().unwrap()));
            }
        }
        assert!(parse_strs(&["--debug", "false"]).is_err());
    }

    #[test]
    fn retired_flags_explain_current_replacements() {
        for (old, replacement) in [
            ("--headless", "--direct"),
            ("--pmhq", "--nativeqq"),
            ("--no-headless", "--nativeqq"),
            ("--pmhq-config=private-value", "--nativeqq-config"),
        ] {
            let error = parse_strs(&[old]).unwrap_err();
            assert!(error.contains(replacement));
            assert!(!error.contains("private-value"));
        }
    }

    #[test]
    fn delimiter_passes_future_options_values_and_cli_flags_unchanged() {
        let raw = [
            "--help",
            "--update",
            "--version",
            "-q",
            "123",
            "--future=",
            "--plugin-dir=relative path/插件",
            "--dump-packets=relative.csv",
            "--headless",
            "bare argument",
            "",
            "--",
        ];
        let mut args = vec!["--direct", "--"];
        args.extend(raw);
        let parsed = parse_strs(&args).unwrap();
        assert_eq!(parsed.action, Action::Run);
        assert_eq!(parsed.llbot_args[0], "--direct");
        assert_eq!(parsed.llbot_args[1..], raw);
        assert_eq!(
            parse_strs(&["--"]).unwrap().llbot_args,
            Vec::<String>::new()
        );
        assert_eq!(
            parse_strs(&["--version", "--", "--help"]).unwrap().action,
            Action::Version
        );
    }

    #[test]
    fn action_priority_does_not_depend_on_order_and_actions_are_not_forwarded() {
        for args in [
            ["--update", "--version", "--help"],
            ["--update", "--help", "--version"],
            ["--version", "--update", "--help"],
            ["--version", "--help", "--update"],
            ["--help", "--update", "--version"],
            ["--help", "--version", "--update"],
        ] {
            let parsed = parse_strs(&args).unwrap();
            assert_eq!(parsed.action, Action::Help);
            assert!(parsed.llbot_args.is_empty());
        }
        for args in [["--update", "-v"], ["-v", "--update"]] {
            assert_eq!(parse_strs(&args).unwrap().action, Action::Version);
        }
        let parsed = parse_strs(&["--update", "-h", "--qq", "123"]).unwrap();
        assert_eq!(parsed.action, Action::Help);
        assert_eq!(parsed.llbot_args, ["--qq=123"]);
        assert_eq!(parse_strs(&["--update"]).unwrap().action, Action::Update);
    }

    #[test]
    fn qq_path_requires_bridge_only_when_running_a_known_option() {
        for args in [
            vec!["--qq-path=QQ.exe"],
            vec!["--direct", "--qq-path=QQ.exe"],
        ] {
            let error = parse_strs(&args).unwrap_err();
            assert!(error.contains("--qq-path"));
            assert!(error.contains("--nativeqq"));
        }
        for action in ["--help", "--version", "--update"] {
            assert!(parse_strs(&["--qq-path=QQ.exe", action]).is_ok());
        }
        assert_eq!(
            parse_strs(&["--", "--qq-path=QQ.exe"]).unwrap().llbot_args,
            ["--qq-path=QQ.exe"]
        );
    }

    #[test]
    fn raw_bridge_arguments_follow_llbot_flag_and_config_precedence() {
        for (tail, valid) in [
            (vec!["--nativeqq"], true),
            (vec!["--nativeqq=false"], false),
            (vec!["--nativeqq-config=bridge.json"], true),
            (vec!["--nativeqq-config", "bridge.json"], true),
            (vec!["--nativeqq-config", "--debug"], false),
            (vec!["--nativeqq-config", ""], false),
            (
                vec!["--nativeqq-config=", "--nativeqq-config=bridge.json"],
                false,
            ),
            (
                vec!["--nativeqq-config", "bridge.json", "--nativeqq-config="],
                false,
            ),
            (vec!["--nativeqq-config=", "--nativeqq"], true),
        ] {
            let mut args = vec!["--qq-path=QQ.exe", "--"];
            args.extend(tail);
            assert_eq!(parse_strs(&args).is_ok(), valid, "{:?}", args);
        }
    }

    fn plugin_args(args: &[&str]) -> Vec<String> {
        with_protocol_plugin(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn enables_the_ntqq_protocol_plugin_with_its_login_modes() {
        let plugin = format!("--plugin={}", NT_PROTOCOL_PLUGIN);
        for args in [
            vec!["--direct", "-q=1"],
            vec!["--nativeqq"],
            vec!["--nativeqq-config=/c.json"],
            vec!["--webui-port=3081", "--nativeqq-config", "/c.json"],
        ] {
            let mut expected: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
            expected.push(plugin.clone());
            assert_eq!(plugin_args(&args), expected, "{:?}", args);
        }
    }

    #[test]
    fn leaves_other_launches_and_an_already_named_plugin_alone() {
        for args in [
            vec![],
            vec!["--webui-port=3081", "-q=1"],
            vec!["--nativeqq-config="],
            vec!["--direct", "--plugin", "@luckylillia-dev/plugin-nt-protocol"],
            vec!["--nativeqq", "--plugin=a,@luckylillia-dev/plugin-nt-protocol"],
        ] {
            let expected: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
            assert_eq!(plugin_args(&args), expected, "{:?}", args);
        }
    }
}
