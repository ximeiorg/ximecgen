//! 版本目录数据模型与加载（骨架，阶段 1.2 扩展）。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 一个受支持的 Xime 版本条目。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XimeVersion {
    /// 形如 `3.7.0`（不带 `v` 前缀亦可，加载时规范化）。
    pub version: String,
    /// 对应 Xime 提交。
    #[serde(default)]
    pub commit: Option<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub config_version: Option<String>,
    /// 基座快照引用（`bases/` 内路径 + 哈希）。
    #[serde(default)]
    pub base_snapshot: Option<BaseSnapshot>,
    #[serde(default)]
    pub summary: Option<String>,
    /// 是否为目录内最新版本。
    #[serde(default)]
    pub latest: bool,
    /// 已停止维护。
    #[serde(default)]
    pub eol: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaseSnapshot {
    /// 相对 `bases/` 的路径。
    pub path: String,
    /// 快照文件 sha256。
    pub sha256: String,
    #[serde(default)]
    pub source_commit: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PlatformScope {
    #[default]
    Both,
    AndroidOnly,
    PcOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PreviewStatus {
    /// 已按 Xime 行为复刻。
    Replicated,
    /// 预览近似（如动态取色、窗口模糊）。
    Approximate,
    #[default]
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FeatureCategory {
    Theme,
    Background,
    KeyStyle,
    Layout,
    Gesture,
    Action,
    Panel,
    T9,
    Stroke,
    Handwriting,
    Tablet,
    Glass,
    Font,
    Sound,
    Package,
    #[default]
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VersionChange {
    pub version: String,
    pub note: String,
}

/// 一个特性条目（版本 → 配置路径 → 源码依据 的载体）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Feature {
    /// 稳定 id，如 `key.appearance-override`。
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub category: FeatureCategory,
    #[serde(default)]
    pub description: String,
    /// 引入版本（含）。
    pub introduced_in: String,
    /// 变更/废弃记录。
    #[serde(default)]
    pub changed_in: Vec<VersionChange>,
    /// 配置路径模式（JSON Pointer 前缀/通配）。
    #[serde(default)]
    pub path_patterns: Vec<String>,
    /// 影响的键盘 section。
    #[serde(default)]
    pub sections: Vec<String>,
    #[serde(default)]
    pub platforms: PlatformScope,
    #[serde(default)]
    pub preview_status: PreviewStatus,
    /// 源码定位（文件:类/函数）。
    #[serde(default)]
    pub source_ref: Option<String>,
}

/// 版本目录：版本条目 + 特性条目。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    pub versions: Vec<XimeVersion>,
    #[serde(default)]
    pub features: Vec<Feature>,
}

/// 目标版本解析结果。
#[derive(Debug, Clone, PartialEq)]
pub struct ResolveResult {
    /// 命中的版本条目；目录为空时 `version` 原样回填、条目为 None。
    pub entry: Option<XimeVersion>,
    /// 规范化后的目标版本。
    pub requested: String,
    /// 非精确命中时，实际采用的最近不高于目标的快照版本（「基于最近快照近似」提示）。
    pub approximated_from: Option<String>,
}

/// 由目标版本计算的能力集。
#[derive(Debug, Clone, PartialEq)]
pub struct CapabilitySet {
    pub version: String,
    /// 非精确命中时的近似来源版本。
    pub approximated_from: Option<String>,
    /// 该版本支持的特性 id（`introduced_in <= version`）。
    pub supported_features: Vec<String>,
    /// 目标版本 > 目录最新版本的提示（按最新能力工作）。
    pub beyond_catalog: bool,
}

impl Catalog {
    /// 从 TOML（`versions.toml` + `features.toml` 合并格式或单文件）加载。
    pub fn from_toml_str(input: &str) -> Result<Catalog, toml::de::Error> {
        toml::from_str(input)
    }

    pub fn from_toml_file(path: &str) -> Result<Catalog, Box<dyn std::error::Error>> {
        let text = std::fs::read_to_string(path)?;
        Ok(Catalog::from_toml_str(&text)?)
    }

    /// 目录内最新版本（显式 `latest` 标记优先，否则取最大版本号）。
    pub fn latest_version(&self) -> Option<&XimeVersion> {
        self.versions.iter().find(|v| v.latest).or_else(|| {
            self.versions
                .iter()
                .max_by(|a, b| compare_versions(&a.version, &b.version))
        })
    }

    /// 解析目标版本：精确命中，或回退到不高于目标的最近版本（近似）。
    pub fn resolve(&self, requested: &str) -> ResolveResult {
        let requested = normalize_version(requested);
        let exact = self
            .versions
            .iter()
            .find(|v| normalize_version(&v.version) == requested)
            .cloned();
        if exact.is_some() {
            return ResolveResult {
                entry: exact,
                requested,
                approximated_from: None,
            };
        }
        let nearest = self
            .versions
            .iter()
            .filter(|v| compare_versions(&v.version, &requested) != std::cmp::Ordering::Greater)
            .max_by(|a, b| compare_versions(&a.version, &b.version))
            .cloned();
        let approximated_from = nearest.as_ref().map(|v| v.version.clone());
        ResolveResult {
            entry: nearest,
            requested,
            approximated_from,
        }
    }

    /// 目标版本 → 能力集（骨架：按引入版本门控特性）。
    pub fn capabilities(&self, requested: &str) -> CapabilitySet {
        let resolve = self.resolve(requested);
        // 能力按目标版本规则计算；基座快照可为近似（不高于目标的最近快照）。
        let gate = resolve.requested.clone();
        let mut supported: Vec<String> = self
            .features
            .iter()
            .filter(|f| compare_versions(&f.introduced_in, &gate) != std::cmp::Ordering::Greater)
            .map(|f| f.id.clone())
            .collect();
        supported.sort();
        let beyond_catalog = self
            .latest_version()
            .map(|latest| compare_versions(&gate, &latest.version) == std::cmp::Ordering::Greater)
            .unwrap_or(false);
        CapabilitySet {
            version: gate,
            approximated_from: resolve.approximated_from,
            supported_features: supported,
            beyond_catalog,
        }
    }

    /// 引用完整性检查：特性 `introduced_in` / `changed_in` 必须指向目录内版本。
    pub fn check_integrity(&self) -> Vec<String> {
        let known: BTreeMap<String, ()> = self
            .versions
            .iter()
            .map(|v| (normalize_version(&v.version), ()))
            .collect();
        let mut issues = Vec::new();
        if self.versions.iter().filter(|v| v.latest).count() > 1 {
            issues.push("多个版本标记 latest".into());
        }
        for f in &self.features {
            if !known.contains_key(&normalize_version(&f.introduced_in)) {
                issues.push(format!(
                    "feature `{}` introduced_in `{}` 不在版本目录",
                    f.id, f.introduced_in
                ));
            }
            for c in &f.changed_in {
                if !known.contains_key(&normalize_version(&c.version)) {
                    issues.push(format!(
                        "feature `{}` changed_in `{}` 不在版本目录",
                        f.id, c.version
                    ));
                }
            }
        }
        issues
    }
}

fn normalize_version(v: &str) -> String {
    let v = v.trim().trim_start_matches(['v', 'V']);
    // 去掉预发布后缀（3.5.0-alpha.1 → 3.5.0）
    v.split(['-', '+']).next().unwrap_or(v).to_string()
}

/// 数值三段比较；无法解析的段按 0 处理。
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let pa = parse_version(a);
    let pb = parse_version(b);
    pa.cmp(&pb)
}

fn parse_version(v: &str) -> (u64, u64, u64) {
    let v = normalize_version(v);
    let mut parts = v.split('.');
    let seg = |p: Option<&str>| p.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    (seg(parts.next()), seg(parts.next()), seg(parts.next()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOG: &str = r#"
[[versions]]
version = "3.0.0"
summary = "新版键盘 schema"

[[versions]]
version = "3.5.0"
summary = "按键级外观"

[[versions]]
version = "3.6.0"
summary = "keyboard.background"

[[versions]]
version = "3.7.0"

[[versions]]
version = "3.7.2"
latest = true

[[features]]
id = "keyboard.new-schema"
name = "新版键盘 schema"
introduced_in = "3.0.0"

[[features]]
id = "key.appearance-override"
name = "按键级外观覆盖"
introduced_in = "3.5.0"
path_patterns = ["/keyboard/*/keys/*"]

[[features]]
id = "keyboard.background"
name = "键盘背景玻璃"
introduced_in = "3.6.0"
"#;

    fn catalog() -> Catalog {
        Catalog::from_toml_str(CATALOG).unwrap()
    }

    #[test]
    fn parse_and_latest() {
        let c = catalog();
        assert_eq!(c.versions.len(), 5);
        assert_eq!(c.latest_version().unwrap().version, "3.7.2");
    }

    #[test]
    fn resolve_exact_and_approximate() {
        let c = catalog();
        let r = c.resolve("v3.5.0");
        assert!(r.approximated_from.is_none());
        // 未知中间版本 → 不高于目标的最近版本（3.6.1 → 3.6.0）
        let r = c.resolve("3.6.1");
        assert_eq!(r.approximated_from.as_deref(), Some("3.6.0"));
        // 低于目录最旧版本 → 无近似来源
        let r = c.resolve("2.9.0");
        assert!(r.approximated_from.is_none());
    }

    #[test]
    fn capability_gating() {
        let c = catalog();
        let cap = c.capabilities("3.5.0");
        assert_eq!(
            cap.supported_features,
            vec!["key.appearance-override", "keyboard.new-schema"]
        );
        let cap = c.capabilities("3.7.0");
        assert_eq!(cap.supported_features.len(), 3);
        assert!(!cap.beyond_catalog);
        let cap = c.capabilities("4.0.0");
        assert!(cap.beyond_catalog);
    }

    #[test]
    fn integrity() {
        let mut c = catalog();
        assert!(c.check_integrity().is_empty());
        c.features.push(Feature {
            id: "broken".into(),
            name: "broken".into(),
            introduced_in: "9.9.9".into(),
            ..Default::default()
        });
        assert!(!c.check_integrity().is_empty());
    }

    #[test]
    fn version_compare() {
        assert_eq!(
            compare_versions("v3.7.2", "3.7.2"),
            std::cmp::Ordering::Equal
        );
        assert_eq!(
            compare_versions("3.10.0", "3.9.9"),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            compare_versions("3.6.0-alpha.1", "3.6.0"),
            std::cmp::Ordering::Equal
        );
    }
}
