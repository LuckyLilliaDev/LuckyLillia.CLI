//! 命令行：CLI 只认自己的 --help、--version、--update，其余参数原样交给 LLBot（本体和插件各自解析）。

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

/// LLBot 在 bin/llbot 下运行，这些参数的相对路径按启动 CLI 时的目录转成绝对路径；只转换，不检查。
const PATH_ARGS: &[&str] = &["--plugin-dir", "--nativeqq-config", "--qq-path"];
/// 路径可选、只接受 = 写法的参数：后面单独的一项不是它的值。
const OPTIONAL_PATH_ARGS: &[&str] = &["--dump-packets"];

fn action_of(arg: &str) -> Option<Action> {
    match arg {
        "--help" | "-h" => Some(Action::Help),
        "--version" | "-v" => Some(Action::Version),
        "--update" => Some(Action::Update),
        _ => None,
    }
}

fn priority(action: Action) -> u8 {
    match action {
        Action::Run => 0,
        Action::Update => 1,
        Action::Version => 2,
        Action::Help => 3,
    }
}

fn absolute_path(value: &str, name: &str) -> Result<String, String> {
    std::path::absolute(value)
        .map_err(|_| format!("无法解析 {} 的路径，请检查启动目录和路径格式。", name))?
        .into_os_string()
        .into_string()
        .map_err(|_| format!("{} 的绝对路径无法表示为 Unicode 字符串。", name))
}

pub fn parse(args: &[String]) -> Result<CommandLine, String> {
    let mut parsed = CommandLine {
        action: Action::Run,
        llbot_args: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        // 兼容旧写法：-- 之后的内容原样传递，不识别 CLI 动作，也不转换路径
        if arg == "--" {
            parsed.llbot_args.extend_from_slice(&args[i + 1..]);
            break;
        }
        if let Some(action) = action_of(arg) {
            if priority(action) > priority(parsed.action) {
                parsed.action = action;
            }
            i += 1;
            continue;
        }
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (arg.as_str(), None),
        };
        let is_path = PATH_ARGS.contains(&name);
        if (is_path || OPTIONAL_PATH_ARGS.contains(&name)) && inline.is_some_and(|value| !value.is_empty()) {
            parsed.llbot_args.push(format!("{}={}", name, absolute_path(inline.unwrap(), name)?));
        } else if is_path && inline.is_none() && args.get(i + 1).is_some_and(|next| !next.is_empty() && !next.starts_with('-')) {
            i += 1;
            parsed.llbot_args.push(format!("{}={}", name, absolute_path(&args[i], name)?));
        } else {
            parsed.llbot_args.push(arg.clone());
        }
        i += 1;
    }
    Ok(parsed)
}

pub fn print_help() {
    println!("LuckyLillia {}", env!("CARGO_PKG_VERSION"));
    println!();
    println!("LuckyLillia Bot 的命令行启动器：首次运行下载 Node.js 和 LLBot，然后启动 LLBot。");
    println!("用法：LuckyLillia [CLI 参数] [LLBot 参数...]");
    println!();
    println!("CLI 参数：");
    println!("  -h, --help       显示帮助");
    println!("  -v, --version    显示 CLI 版本");
    println!("  --update         检查并更新 CLI 和 LLBot");
    println!("  同时给出多个时，优先级为帮助 > 版本 > 更新。");
    println!();
    println!("其他参数都原样交给 LLBot，由 LLBot 本体和插件解析。");
    println!("{} 的相对路径按当前目录转为绝对路径。", [PATH_ARGS, OPTIONAL_PATH_ARGS].concat().join("、"));
    println!();
    println!("示例：");
    println!("  LuckyLillia --instance bot2 --webui-port 3081");
    println!("  LuckyLillia --direct -q 123456789        （需 NTQQ 协议插件）");
    println!("  LuckyLillia --plugin @luckylillia-dev/plugin-nt-protocol");
    println!("  LuckyLillia --update");
    println!();
    println!("完整参数见文档：https://luckylillia.com");
}

#[cfg(test)]
mod tests {
    use super::{parse, Action};

    fn parse_strs(args: &[&str]) -> Result<super::CommandLine, String> {
        parse(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
    }

    fn forwarded(args: &[&str]) -> Vec<String> {
        parse_strs(args).unwrap().llbot_args
    }

    fn absolute(value: &str) -> String {
        std::path::absolute(value).unwrap().into_os_string().into_string().unwrap()
    }

    #[test]
    fn runs_llbot_with_nothing_when_given_nothing() {
        let parsed = parse_strs(&[]).unwrap();
        assert_eq!(parsed.action, Action::Run);
        assert!(parsed.llbot_args.is_empty());
    }

    #[test]
    fn forwards_everything_that_is_not_its_own_unchanged() {
        let args = [
            "-q", "123", "--direct", "--nativeqq", "-p=watch", "--cdn", "china", "--instance=bot2",
            "--webui-port", "3081", "--plugin", "@a/b", "--future-flag=x", "bare", "--debug", "false",
        ];
        assert_eq!(forwarded(&args), args);
    }

    #[test]
    fn makes_relative_paths_absolute_in_either_form() {
        assert_eq!(
            forwarded(&[
                "--plugin-dir", "插件 目录/一", "--nativeqq-config=配置/桥接.json", "--qq-path", "QQ 目录/QQ.exe",
                "--plugin-dir=插件 目录/二", "--dump-packets=抓包/session.csv",
            ]),
            [
                format!("--plugin-dir={}", absolute("插件 目录/一")),
                format!("--nativeqq-config={}", absolute("配置/桥接.json")),
                format!("--qq-path={}", absolute("QQ 目录/QQ.exe")),
                format!("--plugin-dir={}", absolute("插件 目录/二")),
                format!("--dump-packets={}", absolute("抓包/session.csv")),
            ]
        );
    }

    #[test]
    fn leaves_a_path_arg_without_a_value_as_it_is() {
        assert_eq!(forwarded(&["--plugin-dir", "--debug"]), ["--plugin-dir", "--debug"]);
        assert_eq!(forwarded(&["--plugin-dir="]), ["--plugin-dir="]);
        // --dump-packets only takes its path with =: what follows is not it
        assert_eq!(forwarded(&["--dump-packets", "session.csv"]), ["--dump-packets", "session.csv"]);
    }

    #[test]
    fn passes_what_follows_the_delimiter_unchanged() {
        let parsed = parse_strs(&["--direct", "--", "--help", "--plugin-dir=relative", "--"]).unwrap();
        assert_eq!(parsed.action, Action::Run);
        assert_eq!(parsed.llbot_args, ["--direct", "--help", "--plugin-dir=relative", "--"]);
    }

    #[test]
    fn picks_the_strongest_action_in_any_order_and_does_not_forward_it() {
        for args in [["--update", "--version", "--help"], ["--help", "--update", "-v"], ["-h", "--version", "--update"]] {
            let parsed = parse_strs(&args).unwrap();
            assert_eq!(parsed.action, Action::Help);
            assert!(parsed.llbot_args.is_empty());
        }
        assert_eq!(parse_strs(&["--update", "-v"]).unwrap().action, Action::Version);
        let parsed = parse_strs(&["--update", "-q", "123"]).unwrap();
        assert_eq!(parsed.action, Action::Update);
        assert_eq!(parsed.llbot_args, ["-q", "123"]);
    }
}
