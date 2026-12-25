//! 基座快照管理（计划 §3.1：最新内置 + 常用历史版本）。
//!
//! - 最新基线内嵌（`fixtures/xime/base/xime.yaml`，随 crate 编译，桌面/Web 离线可用）；
//! - 历史版本从 `bases_root`（默认 `fixtures/xime/base/`）按目录加载，sha256 与
//!   `MANIFEST.json`/目录记录一致；
//! - 目标版本 → 基座选择委托 [`xime_versions::Catalog::resolve_base`]（近似回退）。

use std::path::{Path, PathBuf};

use serde_json::Value;
use xime_versions::{Catalog, CatalogError};

/// 内嵌最新基线快照（`fixtures/xime/base/xime.yaml`，HEAD eca73d57）。
pub const BUILTIN_BASE_YAML: &str = include_str!("../../../fixtures/xime/base/xime.yaml");

/// 历史基座快照内嵌（发布二进制无 fixtures 目录时仍可按目标版本解析）。
fn embedded_snapshot(snapshot_version: &str) -> Option<&'static str> {
    Some(match snapshot_version {
        "3.0.0" => include_str!("../../../fixtures/xime/base/3.0.0/xime.yaml"),
        "3.2.0" => include_str!("../../../fixtures/xime/base/3.2.0/xime.yaml"),
        "3.5.0" => include_str!("../../../fixtures/xime/base/3.5.0/xime.yaml"),
        "3.6.0" => include_str!("../../../fixtures/xime/base/3.6.0/xime.yaml"),
        "3.7.0" => include_str!("../../../fixtures/xime/base/3.7.0/xime.yaml"),
        "3.7.1" => include_str!("../../../fixtures/xime/base/3.7.1/xime.yaml"),
        "3.7.2" => include_str!("../../../fixtures/xime/base/3.7.2/xime.yaml"),
        v if v.starts_with("3.7.3") => BUILTIN_BASE_YAML,
        _ => return None,
    })
}

/// 内嵌基线的 sha256（与 MANIFEST 一致，供校验/显示）。
pub const BUILTIN_BASE_SHA256: &str =
    "c7ffe0534d6c9d63d29cdf476f911df7e022e3ed48395640aa3d06bfa5b7a746";

/// 已加载的基座。
#[derive(Debug, Clone)]
pub struct LoadedBase {
    /// 请求版本（规范化）。
    pub requested: String,
    /// 许可（目录未写时默认 GPL-3.0-or-later）。
    pub license: String,
    /// 拥有快照的目录条目版本。
    pub snapshot_version: String,
    /// sha256（目录记录）。
    pub sha256: String,
    /// 来源 commit。
    pub source_commit: Option<String>,
    /// 基座 YAML 文本。
    pub text: String,
    /// 加载后重算 sha256 与记录一致。
    pub verified: bool,
    /// 是否近似（快照版本 ≠ 请求版本）。
    pub approximated: bool,
}

impl LoadedBase {
    pub fn to_value(&self) -> Result<Value, crate::parser::ConfigError> {
        crate::parser::yaml_to_value(&self.text)
    }
}

/// 内嵌基线（最新版本，无需目录/磁盘）。
pub fn builtin_base() -> LoadedBase {
    LoadedBase {
        requested: "builtin".into(),
        snapshot_version: "3.7.3-dev.eca73d57".into(),
        sha256: BUILTIN_BASE_SHA256.into(),
        source_commit: Some("eca73d57a2fb9b4c9a4f06d677e9adca525c587d".into()),
        license: xime_versions::DEFAULT_BASE_LICENSE.into(),
        text: BUILTIN_BASE_YAML.into(),
        verified: true,
        approximated: false,
    }
}

/// 默认 bases 根：从当前目录向上找 `fixtures/xime/base`。
pub fn find_bases_root() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;
    loop {
        let candidate = dir.join("fixtures/xime/base");
        if candidate.is_dir() {
            return Some(candidate);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// 按目标版本加载基座（目录条目 + 快照文件）。
///
/// `target` 为 None 时取目录 latest。`root` 为 None 时用 [`find_bases_root`]；
/// 仍找不到时回退内嵌基线（近似提示由调用方按 `snapshot_version` 判断）。
pub fn load_base(
    catalog: &Catalog,
    target: Option<&str>,
    root: Option<&Path>,
) -> Result<LoadedBase, CatalogError> {
    let requested = target
        .map(|t| t.to_string())
        .or_else(|| catalog.latest_version().map(|v| v.version.clone()))
        .unwrap_or_else(|| "latest".into());
    let root = root.map(|p| p.to_path_buf()).or_else(find_bases_root);
    if let Some(resolved) = catalog.resolve_base(&requested, root.as_deref())? {
        let approximated =
            resolved.snapshot_version != xime_versions::normalize_version(&requested);
        let text = resolved.text.clone().unwrap_or_else(|| {
            // 目录有记录但无 base_root（发布二进制/仓库外）：按快照版本回退内嵌
            embedded_snapshot(&resolved.snapshot_version)
                .map(str::to_string)
                .unwrap_or_default()
        });
        return Ok(LoadedBase {
            requested,
            snapshot_version: resolved.snapshot_version,
            sha256: resolved.sha256,
            source_commit: resolved.source_commit,
            license: resolved
                .license
                .unwrap_or_else(|| xime_versions::DEFAULT_BASE_LICENSE.into()),
            text,
            verified: resolved.sha256_verified,
            approximated,
        });
    }
    // 目录无快照（低于最旧快照版本）→ 内嵌兜底 + 近似标记
    Ok(LoadedBase {
        requested,
        snapshot_version: "3.7.3-dev.eca73d57".into(),
        sha256: BUILTIN_BASE_SHA256.into(),
        source_commit: Some("eca73d57a2fb9b4c9a4f06d677e9adca525c587d".into()),
        license: xime_versions::DEFAULT_BASE_LICENSE.into(),
        text: BUILTIN_BASE_YAML.into(),
        verified: true,
        approximated: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_base_parses() {
        let base = builtin_base();
        let value = base.to_value().unwrap();
        assert_eq!(value["metadata"]["app_name"], "Xime");
        assert!(value["keyboard"]["qwerty"].is_object());
    }

    #[test]
    fn embedded_snapshots_work_without_fixtures() {
        let catalog = Catalog::builtin();
        for ver in ["3.0.0", "3.5.0", "3.7.2"] {
            let base = load_base(&catalog, Some(ver), None).unwrap();
            assert_eq!(base.snapshot_version, ver);
            assert!(base.to_value().is_ok(), "{ver} 内嵌基座应可解析");
        }
        let latest = load_base(&catalog, Some("latest"), None).unwrap();
        assert!(latest.to_value().is_ok());
    }

    #[test]
    fn load_from_fixtures() {
        let catalog = Catalog::builtin();
        let root = find_bases_root().expect("仓库内应能找到 fixtures/xime/base");
        let base = load_base(&catalog, Some("3.7.2"), Some(&root)).unwrap();
        assert_eq!(base.snapshot_version, "3.7.2");
        assert!(base.verified);
        assert!(!base.approximated);
        // 非 tag 3.6.1 → 近似 3.6.0
        let base = load_base(&catalog, Some("3.6.1"), Some(&root)).unwrap();
        assert_eq!(base.snapshot_version, "3.6.0");
        assert!(base.approximated);
        assert!(base.verified);
    }
}
