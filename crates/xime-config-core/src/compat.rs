//! 导出兼容报告（计划 §3.1 / TODO 1.3「导出兼容报告」）。
//!
//! 输入：custom 文档 + 目录 + 目标版本 → 不支持字段、资源要求、`metadata.app_version`
//! 建议、是否建议 `.xly` 打包；配套「按目标版本清理不支持字段」。

use serde::Serialize;
use serde_json::Value;
use xime_versions::Catalog;

use crate::resolved::{prune_unsupported, UnsupportedField};

/// 资源要求（sound / 背景图等引用）。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResourceRef {
    /// 配置路径。
    pub path: String,
    /// 资源类型：`sound` / `image`。
    pub kind: String,
    /// 引用值。
    pub value: String,
    /// 是否内置名（`standard`/`none` 等）或绝对路径（无需随包）。
    pub builtin: bool,
}

/// app_version 检查。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppVersionCheck {
    /// 当前约束（None = 未写）。
    pub current: Option<String>,
    /// 目标版本。
    pub target: String,
    /// 建议值（不满足时给出）。
    pub suggested: String,
    /// 是否满足。
    pub satisfied: bool,
}

/// 兼容报告。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompatReport {
    /// 规范化目标版本。
    pub target: String,
    /// 命中目录条目。
    pub resolved_entry: Option<String>,
    /// 近似来源。
    pub approximated_from: Option<String>,
    /// schema 代际。
    pub schema_generation: String,
    /// 不支持字段。
    pub unsupported: Vec<UnsupportedField>,
    /// 资源要求。
    pub resources: Vec<ResourceRef>,
    /// app_version 检查。
    pub app_version: AppVersionCheck,
    /// 建议 `.xly` 打包（有资源要求或不支持字段需清理）。
    pub needs_xly: bool,
}

/// 内置 sound 名（无需随包资源）。
const SOUND_BUILTIN: &[&str] = &["standard", "delete", "space", "enter", "none"];

/// 兼容报告。
pub fn compat_report(custom: &Value, catalog: &Catalog, target: &str) -> CompatReport {
    let resolve = catalog.resolve(target);
    let target_norm = resolve.requested.clone();
    let unsupported = crate::resolved::collect_unsupported_pub(custom, catalog, &target_norm);

    // 资源要求：sound 引用 + 背景图 src
    let mut resources = Vec::new();
    let mut paths = Vec::new();
    xime_versions::collect_key_paths(custom, "", &mut paths);
    for path in paths {
        let Some(value) = crate::ops::get_by_pointer(custom, &path) else {
            continue;
        };
        let Some(s) = value.as_str() else {
            continue;
        };
        let last = path.rsplit('/').next().unwrap_or("");
        if last == "sound" {
            let builtin =
                SOUND_BUILTIN.contains(&s) || s.starts_with("assets/") || s.starts_with("file://");
            resources.push(ResourceRef {
                path,
                kind: "sound".into(),
                value: s.to_string(),
                builtin,
            });
        } else if matches!(last, "src" | "src_dark") {
            // 图片背景：assets/ 前缀视为随包，其余（http 等）视为外部
            let builtin = s.starts_with("assets/") || s.starts_with("file://");
            resources.push(ResourceRef {
                path,
                kind: "image".into(),
                value: s.to_string(),
                builtin,
            });
        } else if path.contains("/keyboard/fonts/") {
            // 工程字体路径（裸族名不算资源）
            let ext = s.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            let looks_path =
                s.contains('/') || matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "woff" | "woff2");
            if looks_path {
                let builtin = s.starts_with("assets/") || s.starts_with("file://");
                resources.push(ResourceRef {
                    path,
                    kind: "font".into(),
                    value: s.to_string(),
                    builtin,
                });
            }
        }
    }

    // app_version
    let current = custom
        .pointer("/metadata/app_version")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let satisfied = current
        .as_deref()
        .map(|c| xime_versions::check_version_constraint(c, &target_norm))
        .unwrap_or(true);
    let major_minor: String = target_norm.split('.').take(2).collect::<Vec<_>>().join(".");
    let suggested = format!(">={major_minor}");
    let app_version = AppVersionCheck {
        current,
        target: target_norm.clone(),
        suggested,
        satisfied,
    };

    let needs_xly = resources.iter().any(|r| !r.builtin) || !unsupported.is_empty();

    CompatReport {
        target: target_norm,
        resolved_entry: resolve.entry.as_ref().map(|e| e.version.clone()),
        approximated_from: resolve.approximated_from,
        schema_generation: resolve
            .entry
            .as_ref()
            .map(|e| {
                if e.schema_generation == xime_versions::SchemaGeneration::V2 {
                    "v2"
                } else {
                    "v3"
                }
            })
            .unwrap_or("v3")
            .into(),
        unsupported,
        resources,
        app_version,
        needs_xly,
    }
}

/// 按目标版本清理不支持字段（导出选项）。
pub fn prune_for_target(
    custom: &Value,
    catalog: &Catalog,
    target: &str,
) -> (Value, Vec<UnsupportedField>) {
    let target_norm = catalog.resolve(target).requested;
    let unsupported = crate::resolved::collect_unsupported_pub(custom, catalog, &target_norm);
    let out = prune_unsupported(custom, &unsupported);
    (out, unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Catalog {
        Catalog::builtin()
    }

    #[test]
    fn latest_target_keeps_supported_fields() {
        let custom = crate::parser::yaml_to_value(
            r#"
metadata:
  app_name: Xime
keyboard:
  qwerty:
    keys:
      q:
        tap:
          value: q
"#,
        )
        .unwrap();
        let c = catalog();
        let latest = xime_versions::normalize_version(&c.latest_version().unwrap().version);
        let report = compat_report(&custom, &c, "latest");
        assert_eq!(report.target, latest);
        assert!(report.unsupported.is_empty(), "{:?}", report.unsupported);
        let (_, removed) = prune_for_target(&custom, &c, "latest");
        assert!(removed.is_empty(), "{removed:?}");
    }

    #[test]
    fn report_unsupported_and_suggestion() {
        let custom = crate::parser::yaml_to_value(
            r#"
metadata:
  app_name: Xime
  app_version: ">=3.3.0"
keyboard:
  qwerty:
    keys:
      q:
        sound: standard
      w:
        long_press:
          values: [1, 2]
"#,
        )
        .unwrap();
        let report = compat_report(&custom, &catalog(), "3.7.2");
        assert_eq!(report.target, "3.7.2");
        // sound standard 是内置名
        assert!(report
            .resources
            .iter()
            .any(|r| r.kind == "sound" && r.builtin));
        // app_version >=3.3.0 满足 3.7.2
        assert!(report.app_version.satisfied);
        assert!(report.needs_xly);
    }

    #[test]
    fn report_unsupported_fields() {
        let custom = crate::parser::yaml_to_value(
            r#"
keyboard:
  qwerty:
    keys:
      q:
        sound: standard
"#,
        )
        .unwrap();
        let report = compat_report(&custom, &catalog(), "3.5.0");
        assert!(report
            .unsupported
            .iter()
            .any(|u| u.path == "/keyboard/qwerty/keys/q/sound"));
        // 不满足 app_version（未写 → 视为满足；写了旧约束 → 不满足）
        let custom2 = crate::parser::yaml_to_value(
            r#"
metadata:
  app_version: "<3.4.0"
keyboard:
  qwerty:
    keys:
      q:
        sound: standard
"#,
        )
        .unwrap();
        let report2 = compat_report(&custom2, &catalog(), "3.7.2");
        assert!(!report2.app_version.satisfied);
        assert_eq!(report2.app_version.suggested, ">=3.7");
    }

    #[test]
    fn prune_roundtrip() {
        let custom = crate::parser::yaml_to_value(
            r#"
keyboard:
  qwerty:
    keys:
      q:
        sound: standard
        tap: "q"
"#,
        )
        .unwrap();
        let (out, removed) = prune_for_target(&custom, &catalog(), "3.5.0");
        assert_eq!(removed.len(), 1);
        assert!(out["keyboard"]["qwerty"]["keys"]["q"]
            .get("sound")
            .is_none());
        assert_eq!(out["keyboard"]["qwerty"]["keys"]["q"]["tap"], "q");
    }
}
