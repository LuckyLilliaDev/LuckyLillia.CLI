use std::fs;
use std::path::Path;

pub fn migrate_old_files(exe_dir: &Path) {
    // 迁移旧版位于根目录的 data/ 到 bin/llbot/data/；若目标目录已存在，合并且绝不覆盖/删除
    // 目标里的现有文件（例如 data/manager.json、data/webui_token.txt、data/instances/）。
    let data_dir = exe_dir.join("data");
    let target_data_dir = exe_dir.join("bin/llbot/data");
    if !data_dir.exists() || !data_dir.is_dir() {
        return;
    }

    if !target_data_dir.exists() {
        println!("检测到旧版 data 目录，正在移动到 bin/llbot/...");
        if let Some(parent) = target_data_dir.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::rename(&data_dir, &target_data_dir).is_ok() {
            println!("data 目录移动完成");
            return;
        }
        match merge_dir_preserve_existing(&data_dir, &target_data_dir) {
            Ok(0) => {
                let _ = fs::remove_dir_all(&data_dir);
                println!("data 目录移动完成");
            }
            Ok(skipped) => {
                println!(
                    "data 目录合并完成（保留了 {} 个目标目录已有文件，旧目录未删除）",
                    skipped
                );
            }
            Err(e) => eprintln!("警告: 移动 data 目录失败: {}", e),
        }
        return;
    }

    println!("检测到旧版 data 目录与 bin/llbot/data 同时存在，正在合并未覆盖的文件...");
    match merge_dir_preserve_existing(&data_dir, &target_data_dir) {
        Ok(0) => {
            let _ = fs::remove_dir_all(&data_dir);
            println!("data 目录合并完成");
        }
        Ok(skipped) => {
            println!(
                "data 目录合并完成（已保留 bin/llbot/data 中的 {} 个现有文件，旧 data 目录保持原样）",
                skipped
            );
        }
        Err(e) => eprintln!("警告: 合并 data 目录失败: {}", e),
    }
}

/// 递归把 src 中在 dst 尚不存在的文件/目录搬过去；遇到 dst 已有同名文件时跳过并返回跳过计数。
fn merge_dir_preserve_existing(src: &Path, dst: &Path) -> std::io::Result<usize> {
    if !dst.exists() {
        fs::create_dir_all(dst)?;
    }

    let mut skipped = 0usize;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            skipped += merge_dir_preserve_existing(&src_path, &dst_path)?;
        } else if dst_path.exists() {
            skipped += 1;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(skipped)
}

#[cfg(test)]
mod tests {
    use super::migrate_old_files;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("llbot-cli-migrate-{}-{}", tag, nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn moves_legacy_data_when_target_is_absent() {
        let root = temp_dir("fresh");
        let legacy = root.join("data");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("old.txt"), "legacy").unwrap();

        migrate_old_files(&root);

        assert!(!legacy.exists());
        assert_eq!(
            fs::read_to_string(root.join("bin/llbot/data/old.txt")).unwrap(),
            "legacy"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn preserves_existing_manager_json_and_unified_token_when_target_exists() {
        let root = temp_dir("merge");
        let legacy = root.join("data");
        let target = root.join("bin/llbot/data");
        fs::create_dir_all(&legacy).unwrap();
        fs::create_dir_all(&target).unwrap();

        fs::write(legacy.join("webui_token.txt"), "old-password").unwrap();
        fs::write(legacy.join("extra.txt"), "from-legacy").unwrap();
        fs::write(target.join("webui_token.txt"), "new-password").unwrap();
        fs::write(target.join("manager.json"), r#"{"gateway":{"port":3080}}"#).unwrap();

        migrate_old_files(&root);

        assert_eq!(
            fs::read_to_string(target.join("webui_token.txt")).unwrap(),
            "new-password"
        );
        assert_eq!(
            fs::read_to_string(target.join("manager.json")).unwrap(),
            r#"{"gateway":{"port":3080}}"#
        );
        assert_eq!(
            fs::read_to_string(target.join("extra.txt")).unwrap(),
            "from-legacy"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
