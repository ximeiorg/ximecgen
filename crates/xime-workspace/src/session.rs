//! 工程会话（parity plan §3.2/§4.1）：`xime.custom.yaml` + `.ximecgen/project.toml`
//! 的打开/保存/另存为/重命名/复制/删除，以及 mutate 助手（内存 Value → 修改 →
//! 校验 → 原子写）。桌面 `state.rs` 的保存/另存文件逻辑与 CLI `project`
//! 子命令族共用本模块；自动保存防抖等桌面会话调度留在调用方。

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use xime_config_core::model::ValidationError;
use xime_config_core::{parser, validator::validate};

use crate::paths;

/// 工程元数据（`.ximecgen/project.toml`；CLI ProjectMeta 与桌面 OpenProject 同构）。
/// 序列化键 `schemaVersion`（CLI 约定），读时兼容桌面旧文件的小写 `schema_version`。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectMeta {
    #[serde(
        rename = "schemaVersion",
        default = "default_schema",
        alias = "schema_version"
    )]
    pub schema_version: String,
    /// 目标版本（解析/门控基准；缺失按空串，调用方回退 latest）。
    #[serde(default)]
    pub target: String,
    /// custom 文件名（相对工程目录）。
    #[serde(default = "default_custom")]
    pub custom: String,
    /// 创建日期（init 写入）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    /// 模板来源（template use / import 派生记录）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
}

fn default_schema() -> String {
    "ximecgen.project/1".into()
}
fn default_custom() -> String {
    "xime.custom.yaml".into()
}

/// 会话错误（CLI 映射 CliError，桌面映射 String）。
#[derive(Debug, Clone)]
pub enum SessionError {
    /// 文件读写失败。
    Io { path: String, message: String },
    /// 元数据缺失/损坏。
    Meta(String),
    /// custom YAML 解析失败。
    Parse(String),
    /// 校验失败（保存前拦截）。
    Validate {
        errors: Vec<ValidationError>,
        warnings: Vec<ValidationError>,
    },
    /// 工程/目标不存在。
    NotFound(String),
}

impl SessionError {
    /// 单行描述（桌面状态栏 / CLI message 用）。
    pub fn message(&self) -> String {
        match self {
            Self::Io { path, message } => format!("{path}: {message}"),
            Self::Meta(m) | Self::Parse(m) | Self::NotFound(m) => m.clone(),
            Self::Validate { errors, .. } => format!("校验失败（errors {}）", errors.len()),
        }
    }
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl SessionError {
    fn io(path: &Path, e: impl std::fmt::Display) -> Self {
        Self::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        }
    }
    fn not_found(msg: impl Into<String>) -> Self {
        Self::NotFound(msg.into())
    }
}

/// 保存模式（`ProjectSession::save`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SaveMode {
    /// 校验 + 规范化写回（CLI `project save`）。
    #[default]
    Checked,
    /// 仅规范化（`project format`；校验失败不拦截）。
    Format,
    /// 原样写回（桌面自动保存/手动保存；不解析不校验）。
    Raw,
}

/// 保存结果。
#[derive(Debug, Clone)]
pub struct SaveReport {
    /// custom 文件路径。
    pub path: String,
    /// 写入字节数。
    pub bytes: usize,
    /// 内容是否变化（与写前磁盘内容比较）。
    pub changed: bool,
}

/// 工程白名单资源目录（另存为拷贝范围；与 CLI collect_project_assets 一致）。
const ASSET_DIRS: [&str; 3] = ["sounds", "themes", "fonts"];

/// 已打开工程会话（桌面 `OpenProject` 的共享底座；`dir = None` 为内存态未命名工程）。
#[derive(Debug, Clone, Default)]
pub struct ProjectSession {
    pub dir: Option<PathBuf>,
    pub meta: ProjectMeta,
    pub custom_text: String,
}

impl ProjectSession {
    /// 工程显示名（目录名；无目录 → 「未命名工程」）。
    pub fn name(&self) -> String {
        self.dir
            .as_ref()
            .and_then(|d| d.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "未命名工程".into())
    }

    pub fn meta_path(&self) -> Option<PathBuf> {
        self.dir
            .as_ref()
            .map(|d| paths::project_meta_dir(d).join("project.toml"))
    }

    pub fn custom_path(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(&self.meta.custom))
    }

    /// 打开工程目录：读 project.toml + custom 文本。
    pub fn open(dir: &Path) -> Result<Self, SessionError> {
        let meta_path = paths::project_meta_dir(dir).join("project.toml");
        let meta_text =
            std::fs::read_to_string(&meta_path).map_err(|e| SessionError::io(&meta_path, e))?;
        let meta: ProjectMeta = toml::from_str(&meta_text)
            .map_err(|e| SessionError::Meta(format!("{}: {e}", meta_path.display())))?;
        let custom_path = dir.join(&meta.custom);
        let custom_text =
            std::fs::read_to_string(&custom_path).map_err(|e| SessionError::io(&custom_path, e))?;
        Ok(Self {
            dir: Some(dir.to_path_buf()),
            meta,
            custom_text,
        })
    }

    /// custom 文本 → Value（解析失败 → [`SessionError::Parse`]）。
    pub fn custom_value(&self) -> Result<Value, SessionError> {
        parser::yaml_to_value(&self.custom_text)
            .map_err(|e| SessionError::Parse(format!("{}: {e}", self.custom_path_str())))
    }

    fn custom_path_str(&self) -> String {
        self.custom_path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "xime.custom.yaml".into())
    }

    /// 写 project.toml（元数据落盘）。
    pub fn write_meta(&self) -> Result<(), SessionError> {
        let meta_path = self
            .meta_path()
            .ok_or_else(|| SessionError::not_found("未命名工程（尚无目录）"))?;
        let toml_text = toml::to_string_pretty(&self.meta)
            .map_err(|e| SessionError::Meta(format!("toml: {e}")))?;
        if let Some(parent) = meta_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| SessionError::io(parent, e))?;
        }
        std::fs::write(&meta_path, &toml_text).map_err(|e| SessionError::io(&meta_path, e))?;
        Ok(())
    }

    /// 保存：按 [`SaveMode`] 产出最终文本 → 原子写 custom + project.toml。
    pub fn save(&self, mode: SaveMode) -> Result<SaveReport, SessionError> {
        let new_text = match mode {
            SaveMode::Checked | SaveMode::Format => {
                let value = self.custom_value()?;
                if mode == SaveMode::Checked {
                    let r = validate(&value);
                    if !r.valid {
                        return Err(SessionError::Validate {
                            errors: r.errors,
                            warnings: r.warnings,
                        });
                    }
                }
                parser::value_to_yaml(&value).map_err(|e| SessionError::Parse(format!("{e}")))?
            }
            SaveMode::Raw => self.custom_text.clone(),
        };
        let report = self.commit(&new_text)?;
        self.write_meta()?;
        Ok(report)
    }

    /// mutate 助手：内存 Value → `f` 修改 → 校验 → 原子写（自动保存与手动保存
    /// 同一落盘函数；单飞由调用方/桌面 revision 保证）。
    pub fn mutate(&self, f: impl FnOnce(&mut Value)) -> Result<Value, SessionError> {
        let mut value = self.custom_value()?;
        f(&mut value);
        let r = validate(&value);
        if !r.valid {
            return Err(SessionError::Validate {
                errors: r.errors,
                warnings: r.warnings,
            });
        }
        let yaml =
            parser::value_to_yaml(&value).map_err(|e| SessionError::Parse(format!("{e}")))?;
        self.commit(&yaml)?;
        Ok(value)
    }

    /// 落盘核心：原子写 custom（save/mutate 共用）。
    fn commit(&self, new_text: &str) -> Result<SaveReport, SessionError> {
        let custom_path = self
            .custom_path()
            .ok_or_else(|| SessionError::not_found("未命名工程（尚无目录）"))?;
        let pre = std::fs::read_to_string(&custom_path).unwrap_or_default();
        atomic_write(&custom_path, new_text)?;
        Ok(SaveReport {
            path: custom_path.display().to_string(),
            bytes: new_text.len(),
            changed: pre != new_text,
        })
    }

    /// 另存为：本会话内容（custom + 元数据）+ 源目录白名单资源 → 新目录。
    /// 目标须不存在或为空目录。
    pub fn save_as(&self, new_dir: &Path) -> Result<ProjectSession, SessionError> {
        ensure_absent_or_empty(new_dir)?;
        std::fs::create_dir_all(new_dir).map_err(|e| SessionError::io(new_dir, e))?;
        // 白名单资源拷贝（源无目录则跳过）
        if let Some(src) = self.dir.as_deref() {
            for name in ASSET_DIRS {
                let from = src.join(name);
                if from.is_dir() {
                    copy_tree(&from, &new_dir.join(name))?;
                }
            }
        }
        let meta_path = paths::project_meta_dir(new_dir).join("project.toml");
        let toml_text = toml::to_string_pretty(&self.meta)
            .map_err(|e| SessionError::Meta(format!("toml: {e}")))?;
        std::fs::create_dir_all(meta_path.parent().unwrap())
            .map_err(|e| SessionError::io(new_dir, e))?;
        std::fs::write(&meta_path, toml_text).map_err(|e| SessionError::io(&meta_path, e))?;
        let custom_path = new_dir.join(&self.meta.custom);
        atomic_write(&custom_path, &self.custom_text)?;
        Ok(Self {
            dir: Some(new_dir.to_path_buf()),
            meta: self.meta.clone(),
            custom_text: self.custom_text.clone(),
        })
    }
}

/// 重命名工程：目录搬移（`old` → `new`，可换父目录）。`new` 须不存在或为
/// 空目录（桌面新目录对话框会预建空目录）。
pub fn rename(old: &Path, new: &Path) -> Result<PathBuf, SessionError> {
    if !old.is_dir() {
        return Err(SessionError::not_found(format!("{} 不存在", old.display())));
    }
    if old == new {
        return Err(SessionError::not_found(format!(
            "重命名目标与源相同：{}",
            new.display()
        )));
    }
    if new.exists() {
        let empty = std::fs::read_dir(new)
            .map(|mut it| it.next().is_none())
            .unwrap_or(false);
        if !empty {
            return Err(SessionError::not_found(format!(
                "{} 已存在且非空",
                new.display()
            )));
        }
        std::fs::remove_dir(new).map_err(|e| SessionError::io(new, e))?;
    }
    if let Some(parent) = new.parent() {
        std::fs::create_dir_all(parent).map_err(|e| SessionError::io(parent, e))?;
    }
    std::fs::rename(old, new).map_err(|e| SessionError::io(old, e))?;
    Ok(new.to_path_buf())
}

/// 复制工程：配置 + 资源 + 元数据递归拷贝（跳过 `.DS_Store` 与
/// `.ximecgen/history`；目标须不存在或为空目录）。
pub fn duplicate(from: &Path, to: &Path) -> Result<(), SessionError> {
    if !from.is_dir() {
        return Err(SessionError::not_found(format!(
            "{} 不存在",
            from.display()
        )));
    }
    ensure_absent_or_empty(to)?;
    copy_tree_filtered(from, to)?;
    Ok(())
}

/// 删除工程：目录移除（破坏性确认由调用方 `--yes` 语义持有，模块只做移除）。
pub fn delete(dir: &Path) -> Result<(), SessionError> {
    if !dir.is_dir() {
        return Err(SessionError::not_found(format!("{} 不存在", dir.display())));
    }
    std::fs::remove_dir_all(dir).map_err(|e| SessionError::io(dir, e))?;
    Ok(())
}

/// 目标须不存在或为空目录。
fn ensure_absent_or_empty(dir: &Path) -> Result<(), SessionError> {
    if !dir.exists() {
        return Ok(());
    }
    if !dir.is_dir() {
        return Err(SessionError::not_found(format!(
            "{} 已存在（非目录）",
            dir.display()
        )));
    }
    let empty = std::fs::read_dir(dir)
        .map(|mut it| it.next().is_none())
        .unwrap_or(false);
    if !empty {
        return Err(SessionError::not_found(format!(
            "{} 已存在且非空",
            dir.display()
        )));
    }
    Ok(())
}

/// 递归复制目录树（跳过 `.DS_Store`）。
fn copy_tree(src: &Path, dst: &Path) -> Result<(), SessionError> {
    std::fs::create_dir_all(dst).map_err(|e| SessionError::io(dst, e))?;
    for e in std::fs::read_dir(src).map_err(|e| SessionError::io(src, e))? {
        let e = e.map_err(|e| SessionError::io(src, e))?;
        if e.file_name() == ".DS_Store" {
            continue;
        }
        let to = dst.join(e.file_name());
        if e.path().is_dir() {
            copy_tree(&e.path(), &to)?;
        } else {
            std::fs::copy(e.path(), &to).map_err(|e| SessionError::io(&to, e))?;
        }
    }
    Ok(())
}

/// 递归复制（工程级：跳过 `.DS_Store` 与 `.ximecgen/history`）。
fn copy_tree_filtered(src: &Path, dst: &Path) -> Result<(), SessionError> {
    std::fs::create_dir_all(dst).map_err(|e| SessionError::io(dst, e))?;
    for e in std::fs::read_dir(src).map_err(|e| SessionError::io(src, e))? {
        let e = e.map_err(|e| SessionError::io(src, e))?;
        let name = e.file_name();
        if name == ".DS_Store" {
            continue;
        }
        let to = dst.join(&name);
        if e.path().is_dir() {
            if name == ".ximecgen" {
                // .ximecgen：逐项拷（排除 history）
                copy_meta_dir(&e.path(), &to)?;
            } else {
                copy_tree_filtered(&e.path(), &to)?;
            }
        } else {
            std::fs::copy(e.path(), &to).map_err(|e| SessionError::io(&to, e))?;
        }
    }
    Ok(())
}

/// `.ximecgen/` 复制（排除 history/）。
fn copy_meta_dir(src: &Path, dst: &Path) -> Result<(), SessionError> {
    std::fs::create_dir_all(dst).map_err(|e| SessionError::io(dst, e))?;
    for e in std::fs::read_dir(src).map_err(|e| SessionError::io(src, e))? {
        let e = e.map_err(|e| SessionError::io(src, e))?;
        let name = e.file_name();
        if name == "history" || name == ".DS_Store" {
            continue;
        }
        let to = dst.join(&name);
        if e.path().is_dir() {
            copy_tree_filtered(&e.path(), &to)?;
        } else {
            std::fs::copy(e.path(), &to).map_err(|e| SessionError::io(&to, e))?;
        }
    }
    Ok(())
}

/// 原子写（临时文件 + rename；失败不留半成品）。
pub(crate) fn atomic_write(path: &Path, text: &str) -> Result<(), SessionError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| SessionError::io(parent, e))?;
    }
    let tmp = path.with_extension("tmp-write");
    std::fs::write(&tmp, text).map_err(|e| SessionError::io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| SessionError::io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;

    #[test]
    fn open_reads_meta_and_custom() {
        testutil::with_home("session-open", |home| {
            let dir = testutil::tmp_project(home, "p1", "metadata:\n  app_name: Xime\n");
            let s = ProjectSession::open(&dir).expect("open");
            assert_eq!(s.name(), "p1");
            assert_eq!(s.meta.schema_version, "ximecgen.project/1");
            assert_eq!(s.meta.target, "latest");
            assert!(s.custom_text.contains("Xime"));
        });
    }

    #[test]
    fn open_accepts_lowercase_schema_key() {
        testutil::with_home("session-alias", |home| {
            let dir = testutil::tmp_project(home, "p1", "metadata: {}\n");
            let meta_path = dir.join(".ximecgen/project.toml");
            std::fs::write(
                &meta_path,
                "schema_version = \"1\"\ntarget = \"latest\"\ncustom = \"xime.custom.yaml\"\n",
            )
            .unwrap();
            let s = ProjectSession::open(&dir).expect("open（alias）");
            assert_eq!(s.meta.schema_version, "1");
        });
    }

    #[test]
    fn save_validates_and_writes_atomically() {
        testutil::with_home("session-save", |home| {
            let dir = testutil::tmp_project(home, "p1", "metadata:\n  app_name: Xime\n");
            let s = ProjectSession::open(&dir).expect("open");
            // 校验失败拦截（不写盘）
            let bad = ProjectSession {
                custom_text: "style:\n  dark_mode: 9\n".into(),
                ..s.clone()
            };
            let err = bad.save(SaveMode::Checked).unwrap_err();
            assert!(matches!(err, SessionError::Validate { .. }), "{err}");
            // 正常保存 → 写盘 + changed
            let mut edited = s.clone();
            edited.custom_text = edited.custom_text.replace("Xime", "Yime");
            let report = edited.save(SaveMode::Checked).expect("save");
            assert!(report.changed);
            let text = std::fs::read_to_string(dir.join("xime.custom.yaml")).unwrap();
            assert!(text.contains("Yime"), "{text}");
            // 无残留临时文件
            assert!(!dir.join("xime.tmp-write").exists());
        });
    }

    #[test]
    fn save_raw_mode_writes_verbatim() {
        testutil::with_home("session-save-raw", |home| {
            let dir = testutil::tmp_project(home, "p1", "metadata: {}\n");
            let mut s = ProjectSession::open(&dir).expect("open");
            s.custom_text = "# 原样\nmetadata:\n  app_name: New\n".into();
            let report = s.save(SaveMode::Raw).expect("save raw");
            assert!(report.changed);
            assert_eq!(
                std::fs::read_to_string(dir.join("xime.custom.yaml")).unwrap(),
                s.custom_text
            );
        });
    }

    #[test]
    fn mutate_applies_validation_and_write() {
        testutil::with_home("session-mutate", |home| {
            let dir = testutil::tmp_project(home, "p1", "metadata:\n  app_name: Xime\n");
            let s = ProjectSession::open(&dir).expect("open");
            let value = s
                .mutate(|v| v["metadata"]["app_name"] = Value::String("Yime".into()))
                .expect("mutate");
            assert_eq!(value["metadata"]["app_name"], "Yime");
            let text = std::fs::read_to_string(dir.join("xime.custom.yaml")).unwrap();
            assert!(text.contains("Yime"), "{text}");
            // 非法修改 → Validate 错误（不写盘）
            let err = s
                .mutate(|v| v["style"] = serde_json::json!({"dark_mode": 9}))
                .unwrap_err();
            assert!(matches!(err, SessionError::Validate { .. }), "{err}");
        });
    }

    #[test]
    fn save_as_copies_assets_and_metadata() {
        testutil::with_home("session-save-as", |home| {
            let dir = testutil::tmp_project(home, "p1", "metadata: {}\n");
            std::fs::create_dir_all(dir.join("themes/jelly")).unwrap();
            std::fs::write(dir.join("themes/jelly/key.yaml"), "x").unwrap();
            let s = ProjectSession::open(&dir).expect("open");
            let to = home.join("p1-copy");
            let new = s.save_as(&to).expect("save_as");
            assert_eq!(new.name(), "p1-copy");
            assert!(to.join(".ximecgen/project.toml").is_file());
            assert!(to.join("xime.custom.yaml").is_file());
            assert!(to.join("themes/jelly/key.yaml").is_file());
            // 非空目标拒绝
            let err = s.save_as(&to).unwrap_err();
            assert!(matches!(err, SessionError::NotFound(_)), "{err}");
        });
    }

    #[test]
    fn rename_moves_dir() {
        testutil::with_home("session-rename", |home| {
            let dir = testutil::tmp_project(home, "p1", "metadata: {}\n");
            let new = rename(&dir, &home.join("renamed")).expect("rename");
            assert!(new.is_dir());
            assert!(!dir.exists());
            assert!(new.join("xime.custom.yaml").is_file());
            // 非空目标拒绝
            std::fs::create_dir_all(home.join("busy")).unwrap();
            std::fs::write(home.join("busy/x"), "y").unwrap();
            let err = rename(&new, &home.join("busy")).unwrap_err();
            assert!(matches!(err, SessionError::NotFound(_)), "{err}");
            // 源不存在拒绝
            let err = rename(&home.join("gone"), &home.join("x2")).unwrap_err();
            assert!(matches!(err, SessionError::NotFound(_)), "{err}");
        });
    }

    #[test]
    fn duplicate_copies_tree_excluding_history() {
        testutil::with_home("session-duplicate", |home| {
            let dir = testutil::tmp_project(home, "p1", "metadata:\n  app_name: Xime\n");
            std::fs::create_dir_all(dir.join("sounds")).unwrap();
            std::fs::write(dir.join("sounds/a.wav"), "wav").unwrap();
            // 造历史目录（duplicate 应排除）
            std::fs::create_dir_all(dir.join(".ximecgen/history")).unwrap();
            std::fs::write(dir.join(".ximecgen/history/000001.json"), "{}").unwrap();
            let to = home.join("p1-copy");
            duplicate(&dir, &to).expect("duplicate");
            assert!(to.join("xime.custom.yaml").is_file());
            assert!(to.join(".ximecgen/project.toml").is_file());
            assert!(to.join("sounds/a.wav").is_file());
            assert!(!to.join(".ximecgen/history").exists(), "history 应排除");
            // 非空目标拒绝
            let err = duplicate(&dir, &to).unwrap_err();
            assert!(matches!(err, SessionError::NotFound(_)), "{err}");
        });
    }

    #[test]
    fn delete_removes_dir() {
        testutil::with_home("session-delete", |home| {
            let dir = testutil::tmp_project(home, "p1", "metadata: {}\n");
            delete(&dir).expect("delete");
            assert!(!dir.exists());
            let err = delete(&dir).unwrap_err();
            assert!(matches!(err, SessionError::NotFound(_)), "{err}");
        });
    }
}
