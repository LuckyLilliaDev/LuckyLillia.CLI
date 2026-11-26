//! LLBot CLI - 启动器

mod cli;
mod migrate;
mod updater;
mod util;
mod windows_job;

use command_group::{CommandGroup, GroupChild};
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// 第一次收到 Ctrl+C / SIGTERM 后等待 LLBot 管理器优雅停机的最长时间（管理器会在 25 秒内停掉所有实例）。
const GRACEFUL_STOP_TIMEOUT: Duration = Duration::from_secs(35);

fn main() {
    // Windows 下 updater 用脱离控制台的短命子进程给目标进程发 CTRL_C_EVENT，避免影响自身控制台。
    #[cfg(target_os = "windows")]
    if let Ok(pid_str) = env::var(updater::STOP_HELPER_ENV) {
        if let Ok(pid) = pid_str.parse::<u32>() {
            std::process::exit(updater::send_ctrl_c_helper(pid));
        }
        std::process::exit(1);
    }

    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    let args: Vec<String> = env::args().skip(1).collect();
    let parsed = match cli::parse(&args) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("错误: {}", error);
            eprintln!("使用 LuckyLillia --help 查看可用参数");
            std::process::exit(2);
        }
    };

    // 帮助和版本先返回, 不触发组件下载、更新或进程改名.
    match parsed.action {
        cli::Action::Help => {
            cli::print_help();
            return;
        }
        cli::Action::Version => {
            println!("LuckyLillia {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        _ => {}
    }

    // 分发名 (llbot.exe / llbot-win-x64.exe ...) 统一改成品牌名后以新名字重启; 命中才动, 失败按原名继续.
    #[cfg(target_os = "windows")]
    util::normalize_process_name(&args);

    // --update 检查并执行更新
    if parsed.action == cli::Action::Update {
        updater::run_update(&exe_dir);
        util::wait_exit(0);
    }

    // 启动时自动补齐必要组件（缺失才下载）
    if let Err(e) = updater::ensure_required_components(&exe_dir) {
        eprintln!("自动安装组件失败: {}", e);
        util::wait_exit(1);
    }

    migrate::migrate_old_files(&exe_dir);

    let llbot_dir = exe_dir.join("bin/llbot");

    // 查找可用的 node（本地目录 -> 系统 PATH -> 自动下载）
    let node_path = match util::find_usable_node(&exe_dir) {
        Some(path) => path,
        None => {
            println!("未找到可用的 Node.js (需要版本 >= 24)");
            println!("正在自动下载 Node.js...");
            match updater::download_and_install_node(&exe_dir) {
                Ok(path) => path,
                Err(e) => {
                    eprintln!("下载 Node.js 失败: {}", e);
                    eprintln!("请手动安装 Node.js >= 24 或将其放置到 bin/llbot/ 目录");
                    util::wait_exit(1);
                }
            }
        }
    };

    #[cfg(not(target_os = "windows"))]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = std::fs::metadata(&node_path) {
            let mut perms = metadata.permissions();
            if perms.mode() & 0o111 == 0 {
                perms.set_mode(perms.mode() | 0o755);
                if let Err(e) = std::fs::set_permissions(&node_path, perms) {
                    eprintln!("警告: 设置 node 执行权限失败: {}", e);
                }
            }
        }
    }
    if !llbot_dir.join("llbot.js").exists() {
        eprintln!(
            "错误: 未找到 llbot.js: {}",
            llbot_dir.join("llbot.js").display()
        );
        util::wait_exit(1);
    }

    println!("LLBot CLI 启动器");
    println!("================");

    println!();
    let llbot_args = cli::with_protocol_plugin(&parsed.llbot_args);
    let mut cmd = llbot_command(&node_path, &llbot_dir, &llbot_args);

    let process: SharedChild = Arc::new(Mutex::new(None));
    let stop_requests = Arc::new(AtomicUsize::new(0));
    let stop_deadline: SharedDeadline = Arc::new(Mutex::new(None));

    // 信号处理先注册再 spawn: 第一次请求优雅停机并等待，第二次强制清理进程组.
    let process_for_handler = process.clone();
    let requests_for_handler = stop_requests.clone();
    let deadline_for_handler = stop_deadline.clone();
    ctrlc::set_handler(move || {
        handle_interrupt(
            &process_for_handler,
            &requests_for_handler,
            &deadline_for_handler,
            "INT",
        );
    })
    .ok();

    // 处理 SIGHUP（终端关闭）和 SIGTERM，同样先优雅停机，再次收到时强杀
    #[cfg(unix)]
    {
        use signal_hook::consts::{SIGHUP, SIGTERM};
        use signal_hook::iterator::Signals;

        let process_for_signal = process.clone();
        let requests_for_signal = stop_requests.clone();
        let deadline_for_signal = stop_deadline.clone();
        let mut signals = Signals::new(&[SIGHUP, SIGTERM]).expect("无法注册信号处理");
        thread::spawn(move || {
            for _sig in signals.forever() {
                handle_interrupt(
                    &process_for_signal,
                    &requests_for_signal,
                    &deadline_for_signal,
                    "TERM",
                );
            }
        });
    }

    {
        // 持锁完成 spawn 和登记, 避免信号处理遗漏刚启动的子进程.
        let mut guard = match process.lock() {
            Ok(guard) => guard,
            Err(_) => {
                eprintln!("内部错误: 子进程状态不可用");
                util::wait_exit(1);
            }
        };
        let mut child: GroupChild = match cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .group_spawn()
        {
            Ok(child) => child,
            Err(e) => {
                drop(guard);
                eprintln!("启动 LLBot 失败: {}", e);
                util::wait_exit(1);
            }
        };

        #[cfg(target_os = "windows")]
        if let Err(e) = windows_job::assign_to_job_object(&mut child) {
            eprintln!("警告: 无法设置 LLBot 进程保护: {}", e);
        }

        forward_lines(child.inner().stdout.take(), false);
        forward_lines(child.inner().stderr.take(), true);

        *guard = Some(child);
    }

    // 等待 LLBot 结束, CLI 使用同一退出码退出.
    let exit_code = loop {
        thread::sleep(Duration::from_millis(100));

        let timed_out = stop_deadline
            .lock()
            .ok()
            .and_then(|d| *d)
            .is_some_and(|deadline| Instant::now() >= deadline);

        let mut guard = match process.lock() {
            Ok(guard) => guard,
            Err(_) => break 1,
        };
        let Some(child) = guard.as_mut() else {
            break 1;
        };
        match child.try_wait() {
            Ok(Some(status)) => {
                let stopping = stop_requests.load(Ordering::SeqCst) > 0;
                if !status.success() && !stopping {
                    eprintln!("LLBot 退出，状态码: {:?}", status.code());
                }
                break status.code().unwrap_or(if stopping { 0 } else { 1 });
            }
            Ok(None) => {
                if timed_out {
                    eprintln!(
                        "LLBot 未在 {} 秒内完成停止，强制结束...",
                        GRACEFUL_STOP_TIMEOUT.as_secs()
                    );
                    let _ = child.kill();
                    break 1;
                }
            }
            Err(e) => {
                eprintln!("等待 LLBot 失败: {}", e);
                let _ = child.kill();
                break 1;
            }
        }
    };

    std::process::exit(exit_code);
}

/// LLBot 子进程, 由信号 handler 和主等待循环共享; 启动前为 None.
type SharedChild = Arc<Mutex<Option<GroupChild>>>;
type SharedDeadline = Arc<Mutex<Option<Instant>>>;

fn handle_interrupt(
    process: &SharedChild,
    stop_requests: &AtomicUsize,
    stop_deadline: &SharedDeadline,
    unix_signal: &str,
) {
    let pid = match process.lock() {
        Ok(guard) => guard.as_ref().map(|child| child.id()),
        Err(_) => None,
    };
    let Some(pid) = pid else {
        std::process::exit(0);
    };

    let previous = stop_requests.fetch_add(1, Ordering::SeqCst);
    if previous == 0 {
        if let Ok(mut deadline) = stop_deadline.lock() {
            *deadline = Some(Instant::now() + GRACEFUL_STOP_TIMEOUT);
        }
        eprintln!("\n正在优雅停止 LLBot 及所有实例，请稍候（再次按 Ctrl+C 强制退出）...");
        // Windows: command-group 不设 CREATE_NEW_PROCESS_GROUP，控制台的 Ctrl+C 已同步送达 llbot.js / llbot-manager.js。
        // Unix: command-group 把 llbot.js 放进了独立进程组，需要把信号转发给 llbot.js（由 supervisor 转给管理器）。
        #[cfg(unix)]
        {
            let _ = Command::new("kill")
                .args([format!("-{}", unix_signal), pid.to_string()])
                .status();
        }
        #[cfg(not(unix))]
        let _ = (pid, unix_signal);
        return;
    }

    eprintln!("\n收到第二次中断，强制结束 LLBot...");
    kill_child(process);
    std::process::exit(130);
}

fn kill_child(process: &SharedChild) {
    if let Ok(mut guard) = process.lock() {
        if let Some(child) = guard.as_mut() {
            let _ = child.kill();
        }
    }
}

/// 构建 node llbot.js 命令及 LLBot 参数.
fn llbot_command(node_path: &Path, llbot_dir: &Path, args: &[String]) -> Command {
    let mut cmd = Command::new(node_path);
    // llbot.js 是相对路径, 靠这个 cwd 解析.
    cmd.current_dir(llbot_dir);
    cmd.env("NODE_SKIP_PLATFORM_CHECK", "1");
    cmd.arg("--disable-warning=ExperimentalWarning")
        .arg("--enable-source-maps")
        .arg("llbot.js")
        .arg(format!("--parent-pid={}", std::process::id()))
        .args(args);
    cmd
}

/// 转发子进程的一路输出到 CLI 自己的 stdout/stderr. 不加进程名前缀 --
/// LLBot 的登录二维码是 ASCII art, 行首插前缀会撑坏排版.
fn forward_lines<R: std::io::Read + Send + 'static>(src: Option<R>, to_stderr: bool) {
    let src = match src {
        Some(src) => src,
        None => return,
    };
    thread::spawn(move || {
        use std::io::{BufRead, BufReader};
        let reader = BufReader::new(src);
        for line in reader.lines() {
            // 跳过非 UTF-8 的行继续转发 (Windows 下子进程可能吐 GBK 字节).
            // 不能换成 map_while(Result::ok) -- 那会在第一个坏行上停掉整条管道, 之后的日志全丢.
            let Ok(line) = line else { continue };
            if to_stderr {
                eprintln!("{}", line);
            } else {
                println!("{}", line);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{cli, llbot_command};
    use std::ffi::OsStr;
    use std::path::Path;

    #[test]
    fn default_launch_uses_llbot_settings() {
        let node = Path::new("bin/llbot/node");
        let llbot_dir = Path::new("bin/llbot");
        let cmd = llbot_command(node, llbot_dir, &[]);

        assert_eq!(cmd.get_program(), node.as_os_str());
        assert_eq!(cmd.get_current_dir(), Some(llbot_dir));
        let parent_pid_arg = format!("--parent-pid={}", std::process::id());
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            [
                "--disable-warning=ExperimentalWarning",
                "--enable-source-maps",
                "llbot.js",
                &parent_pid_arg,
            ]
        );
        assert!(cmd.get_envs().any(
            |(key, value)| key == "NODE_SKIP_PLATFORM_CHECK" && value == Some(OsStr::new("1"))
        ));
        assert!(cmd.get_envs().all(|(key, _)| key != "LL_PARENT_PID"));
    }

    #[test]
    fn launch_forwards_login_options() {
        let args = [
            "-q",
            "123456789",
            "-p",
            "windows",
            "--cdn=china",
            "--debug",
            "--direct",
            "--instance=bot2",
            "--webui-port=3081",
        ]
        .map(String::from);
        let parsed = cli::parse(&args).unwrap();
        let cmd = llbot_command(
            Path::new("node"),
            Path::new("bin/llbot"),
            &parsed.llbot_args,
        );

        assert_eq!(
            cmd.get_args().skip(4).collect::<Vec<_>>(),
            [
                "--qq=123456789",
                "--protocol=windows",
                "--cdn=china",
                "--debug",
                "--direct",
                "--instance=bot2",
                "--webui-port=3081"
            ]
        );
    }
}
