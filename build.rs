fn main() {
    #[cfg(target_os = "windows")]
    {
        use std::path::{Path, PathBuf};

        println!("cargo:rerun-if-changed=icon.ico");
        println!("cargo:rerun-if-changed=scripts/start-win.cmd");

        // 静态链接 VC 运行时
        static_vcruntime::metabuild();

        // Release 不生成 PDB / RSDS 调试目录，避免 PE 头残留原始 exe / pdb 名称
        if std::env::var("PROFILE").as_deref() == Ok("release") {
            println!("cargo:rustc-link-arg-bins=/DEBUG:NONE");
        }

        let mut res = winres::WindowsResource::new();
        res.set_icon("icon.ico");
        // 任务管理器显示的是 FileDescription（为空时回退为当前 exe 文件名）；winres 默认会把
        // FileDescription 和 ProductName 填成 Cargo package name (llbot-cli)，必须显式置空。
        res.set("ProductName", "");
        res.set("FileDescription", "");
        res.set("InternalName", "");
        res.set("OriginalFilename", "");
        res.set("CompanyName", "");
        res.set("Comments", "");
        res.set("LegalCopyright", "");
        res.compile().unwrap();

        // 将 Windows 启动脚本顺带复制到目标输出目录（如 target/release/LuckyLillia.cmd），方便本地直接测试
        if let Some(profile_dir) = cargo_profile_dir() {
            let src = Path::new("scripts").join("start-win.cmd");
            let dst = profile_dir.join("LuckyLillia.cmd");
            if src.exists() {
                if let Err(e) = std::fs::copy(&src, &dst) {
                    println!("cargo:warning=failed to copy {} to {}: {}", src.display(), dst.display(), e);
                }
            }
        }

        fn cargo_profile_dir() -> Option<PathBuf> {
            // OUT_DIR 形如 <target>/<profile>/build/<pkg>-<hash>/out
            let out_dir = PathBuf::from(std::env::var_os("OUT_DIR")?);
            let build_dir = out_dir.parent()?.parent()?;
            if build_dir.file_name()?.to_str()? != "build" {
                return None;
            }
            Some(build_dir.parent()?.to_path_buf())
        }
    }
}
