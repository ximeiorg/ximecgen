//! 共享工作区层：`apps/desktop` 与 `apps/cli` 共用的工程文件操作、共享设置、
//! 模板缓存与 parity 清单。GPUI/clap 只留参数收集与展示。
//!
//! 桌面会话状态（打开工程/最近工程、撤销重做、恢复缓冲、自动保存防抖）只属于
//! 桌面交互，不提供 CLI 命令，也不进入本 crate 的 CLI 能力清单。
//! 状态目录约定见 [`paths`]；桌面/GUI 操作 ↔ CLI 命令映射见 [`parity`]。

pub mod device;
pub mod parity;
pub mod paths;
pub mod session;
pub mod settings;
pub mod templates;
pub mod time;

#[cfg(test)]
pub(crate) mod testutil {
    //! 单元测试隔离：`XIMECGEN_HOME` 是进程级环境变量，而测试并行跑——
    //! 全局锁串行化 + 每测试唯一临时目录。
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    static HOME_LOCK: Mutex<()> = Mutex::new(());

    /// 临时 `XIMECGEN_HOME` 内执行 `f`（串行；结束清理）。
    pub fn with_home<T>(tag: &str, f: impl FnOnce(&Path) -> T) -> T {
        let _lock = HOME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("ximecgen-ws-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XIMECGEN_HOME", &dir);
        // `local::store_dir()` 读 XIMECGEN_TEMPLATES（不看 XIMECGEN_HOME）：
        // 一并隔离，模板 store 测试不写穿真实 HOME
        std::env::set_var("XIMECGEN_TEMPLATES", dir.join("templates"));
        let result = f(&dir);
        std::env::remove_var("XIMECGEN_HOME");
        std::env::remove_var("XIMECGEN_TEMPLATES");
        let _ = std::fs::remove_dir_all(&dir);
        result
    }

    /// 临时工程：`.ximecgen/project.toml` + custom 骨架。
    pub fn tmp_project(root: &Path, tag: &str, custom_text: &str) -> PathBuf {
        let dir = root.join(tag);
        std::fs::create_dir_all(dir.join(".ximecgen")).unwrap();
        std::fs::write(
            dir.join(".ximecgen/project.toml"),
            "schemaVersion = \"ximecgen.project/1\"\ntarget = \"latest\"\ncustom = \"xime.custom.yaml\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("xime.custom.yaml"), custom_text).unwrap();
        dir
    }
}
