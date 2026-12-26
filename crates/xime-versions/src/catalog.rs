//! 版本目录数据模型与加载（阶段 1.2 落库）。
//!
//! 数据文件：`catalog/versions.toml` + `catalog/features.toml`（随 crate 内嵌，
//! `Catalog::builtin()` 离线可用；`Catalog::load_dir()` 从磁盘目录加载，便于数据包更新）。
//! 基座快照文件在 `fixtures/xime/base/`（[MANIFEST](../../../fixtures/xime/base/MANIFEST.json)），
//! 由消费方传入 `base_root` 解析。规格：`docs/version-model.md`、计划 §3.7。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;
use std::path::Path;

/// 一个受支持的 Xime 版本条目。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XimeVersion {
    /// 形如 `3.7.0`（不带 `v` 前缀亦可，加载时规范化）；支持预发布后缀与快照伪版本
    /// （如 `3.7.3-dev.eca73d57`）。
    pub version: String,
    /// 上游 git tag（非 tag 发布为空，如 `3.6.1`）。
    #[serde(default)]
    pub tag: Option<String>,
    /// 上游完整 commit（tag 指向或发布构建提交）。
    #[serde(default)]
    pub commit: Option<String>,
    /// 发布日期（`creatordate:short`）。
    #[serde(default)]
    pub tag_date: Option<String>,
    /// 提交时间。
    #[serde(default)]
    pub commit_date: Option<String>,
    /// `metadata.config_version` 当前值（基座中为 1；与 schema 代际区分）。
    #[serde(default)]
    pub config_version: Option<String>,
    /// 键盘 schema 代际：`<3.0.0` 旧 schema，`>=3.0.0` 新 schema（破坏性）。
    #[serde(default)]
    pub schema_generation: SchemaGeneration,
    /// 发布通道；目录默认只收稳定版。
    #[serde(default)]
    pub channel: Channel,
    /// 基座快照引用（相对 `base_root` 的路径 + 哈希）。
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
    /// 本版本的特性锚点：base-diff 区段或 commit 短 hash。
    #[serde(default)]
    pub source_refs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaseSnapshot {
    /// 相对 `base_root`（默认 `fixtures/xime/base`）的路径。
    pub path: String,
    /// 快照文件 sha256。
    pub sha256: String,
    #[serde(default)]
    pub source_commit: Option<String>,
    /// 许可（省略时默认 [`DEFAULT_BASE_LICENSE`]，与上游 Xime 同）。
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub bytes: Option<u64>,
    #[serde(default)]
    pub lines: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SchemaGeneration {
    /// 旧键盘 schema（<3.0.0）。
    V2,
    /// 新键盘 schema（>=3.0.0，破坏性）。
    #[default]
    V3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Channel {
    #[default]
    Stable,
    Prerelease,
    /// 未发版 HEAD 快照。
    UnreleasedSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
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
#[serde(rename_all = "kebab-case")]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AnchorType {
    /// 基座 `xime.yaml` 键路径差分锚点（字段引入）。
    BaseDiff,
    /// Kotlin 源码提交锚点（解析器/渲染层行为特性）。
    KotlinCommit,
    Doc,
    #[default]
    Mixed,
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
    /// 引入版本（含）；未发版特性使用快照伪版本。
    pub introduced_in: String,
    /// 变更/废弃记录。
    #[serde(default)]
    pub changed_in: Vec<VersionChange>,
    /// 废弃/移除版本（如旧 `style` PC 字段 v2.4.0 移除）。
    #[serde(default)]
    pub removed_in: Option<String>,
    /// 配置路径模式（JSON Pointer 段 + `*` 段内通配）。
    #[serde(default)]
    pub path_patterns: Vec<String>,
    /// 影响的键盘 section。
    #[serde(default)]
    pub sections: Vec<String>,
    #[serde(default)]
    pub platforms: PlatformScope,
    #[serde(default)]
    pub preview_status: PreviewStatus,
    #[serde(default)]
    pub anchor_type: AnchorType,
    /// 源码定位（`file:function` 或 commit 短 hash）。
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

/// 基座快照解析结果（`resolve_base`）。
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedBase {
    /// 规范化后的请求版本。
    pub requested: String,
    /// 拥有快照的目录条目版本（可能低于请求版本 → 近似）。
    pub snapshot_version: String,
    /// 快照文件 sha256（目录记录值）。
    pub sha256: String,
    /// 快照来源 commit。
    pub source_commit: Option<String>,
    /// 许可（省略时默认 [`DEFAULT_BASE_LICENSE`]）。
    pub license: Option<String>,
    /// 基座 YAML 文本（`base_root` 未提供时为 None）。
    pub text: Option<String>,
    /// 加载后重算的 sha256 与目录记录一致。
    pub sha256_verified: bool,
}

/// 由目标版本计算的能力集。
#[derive(Debug, Clone, PartialEq)]
pub struct CapabilitySet {
    pub version: String,
    /// 非精确命中时的近似来源版本。
    pub approximated_from: Option<String>,
    /// 该版本支持的特性 id（`introduced_in <= version`）。
    pub supported_features: Vec<String>,
    /// 支持特性覆盖的配置路径模式（编辑器/导出门控用）。
    pub supported_paths: Vec<String>,
    /// 尚不支持的特性覆盖的配置路径模式（`unsupported_fields` 判定依据）。
    pub unsupported_paths: Vec<String>,
    /// 目标版本 > 目录最新版本的提示（按最新能力工作）。
    pub beyond_catalog: bool,
}

/// 基座字段覆盖检查报告（CI：每个键路径至少映射一个 Feature 或显式 `always`）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CoverageReport {
    /// 基座全部键路径。
    pub total: usize,
    /// 未映射到任何 Feature 的路径。
    pub unmapped: Vec<String>,
}

/// 基座快照默认许可（目录未写 `license` 时；与上游 Xime 同）。
pub const DEFAULT_BASE_LICENSE: &str = "GPL-3.0-or-later";

/// 不依赖任何 Feature 的结构性路径（覆盖检查显式豁免）。
pub const ALWAYS_PATHS: &[&str] = &[
    "/keyboard", // 纯结构容器：子路径由各键盘 Feature 覆盖
];

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error("读取 {path} 失败: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("解析 {path} 失败: {source}")]
    Toml {
        path: String,
        source: toml::de::Error,
    },
    #[error("读取基座快照 {path} 失败: {source}")]
    BaseIo {
        path: String,
        source: std::io::Error,
    },
}

#[derive(Debug, Deserialize)]
struct VersionsFile {
    #[serde(default)]
    versions: Vec<XimeVersion>,
}

#[derive(Debug, Deserialize)]
struct FeaturesFile {
    #[serde(default)]
    features: Vec<Feature>,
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

    /// 从目录加载（`versions.toml` + `features.toml` 两个文件）。
    pub fn load_dir(dir: &Path) -> Result<Catalog, CatalogError> {
        let read = |name: &str| -> Result<String, CatalogError> {
            std::fs::read_to_string(dir.join(name)).map_err(|e| CatalogError::Io {
                path: dir.join(name).display().to_string(),
                source: e,
            })
        };
        let versions_text = read("versions.toml")?;
        let features_text = read("features.toml")?;
        let versions: VersionsFile =
            toml::from_str(&versions_text).map_err(|e| CatalogError::Toml {
                path: "versions.toml".into(),
                source: e,
            })?;
        let features: FeaturesFile =
            toml::from_str(&features_text).map_err(|e| CatalogError::Toml {
                path: "features.toml".into(),
                source: e,
            })?;
        Ok(Catalog {
            versions: versions.versions,
            features: features.features,
        })
    }

    /// 内嵌目录（crate 自带的 `catalog/*.toml`，离线可用）。
    ///
    /// TOML 解析只跑一次（`OnceLock` 进程级缓存）——桌面表单每行都取
    /// catalog 算特性徽标，逐次解析会把滚动帧吃光。
    pub fn builtin() -> Catalog {
        static CACHE: std::sync::OnceLock<Catalog> = std::sync::OnceLock::new();
        CACHE.get_or_init(Catalog::build_builtin).clone()
    }

    fn build_builtin() -> Catalog {
        let versions_text = include_str!("../catalog/versions.toml");
        let features_text = include_str!("../catalog/features.toml");
        let versions: VersionsFile = toml::from_str(versions_text).expect("内嵌 versions.toml");
        let features: FeaturesFile = toml::from_str(features_text).expect("内嵌 features.toml");
        Catalog {
            versions: versions.versions,
            features: features.features,
        }
    }

    /// 按版本号升序排列的条目。
    pub fn versions_sorted(&self) -> Vec<&XimeVersion> {
        let mut v: Vec<&XimeVersion> = self.versions.iter().collect();
        v.sort_by(|a, b| compare_versions(&a.version, &b.version));
        v
    }

    /// 目录内最新版本（显式 `latest` 标记优先，否则取最大版本号）。
    pub fn latest_version(&self) -> Option<&XimeVersion> {
        self.versions.iter().find(|v| v.latest).or_else(|| {
            self.versions
                .iter()
                .max_by(|a, b| compare_versions(&a.version, &b.version))
        })
    }

    /// 目标版本规范化：`latest`/空 → 目录最新版本号。
    pub fn canonical_requested(&self, requested: &str) -> String {
        let norm = normalize_version(requested);
        if norm.is_empty() || norm.eq_ignore_ascii_case("latest") {
            self.latest_version()
                .map(|v| normalize_version(&v.version))
                .unwrap_or(norm)
        } else {
            norm
        }
    }

    /// 解析目标版本：精确命中，或回退到不高于目标的最近版本（近似）。
    pub fn resolve(&self, requested: &str) -> ResolveResult {
        let requested = self.canonical_requested(requested);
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
            .filter(|v| compare_versions(&v.version, &requested) != Ordering::Greater)
            .max_by(|a, b| compare_versions(&a.version, &b.version))
            .cloned();
        let approximated_from = nearest.as_ref().map(|v| v.version.clone());
        ResolveResult {
            entry: nearest,
            requested,
            approximated_from,
        }
    }

    /// 解析基座快照：目标版本 → 不高于目标的最近「带快照文件」条目。
    ///
    /// `base_root` 提供时读取快照文件并重算 sha256；不提供时只返回目录元数据。
    pub fn resolve_base(
        &self,
        requested: &str,
        base_root: Option<&Path>,
    ) -> Result<Option<ResolvedBase>, CatalogError> {
        let requested = self.canonical_requested(requested);
        // 从近到远找第一个带快照且不高于目标的条目
        let mut candidates: Vec<&XimeVersion> = self
            .versions
            .iter()
            .filter(|v| v.base_snapshot.is_some())
            .filter(|v| compare_versions(&v.version, &requested) != Ordering::Greater)
            .collect();
        candidates.sort_by(|a, b| compare_versions(&b.version, &a.version));
        let Some(entry) = candidates.first() else {
            return Ok(None); // 低于最旧快照版本：仅按语法解析
        };
        let snapshot = entry.base_snapshot.as_ref().unwrap();
        let snapshot_version = normalize_version(&entry.version);
        let (text, sha256_verified) = match base_root {
            Some(root) => {
                let path = root.join(&snapshot.path);
                let bytes = std::fs::read(&path).map_err(|e| CatalogError::BaseIo {
                    path: path.display().to_string(),
                    source: e,
                })?;
                let actual = sha256_hex(&bytes);
                let verified = actual == snapshot.sha256;
                (Some(String::from_utf8_lossy(&bytes).into_owned()), verified)
            }
            None => (None, false),
        };
        Ok(Some(ResolvedBase {
            requested,
            snapshot_version,
            sha256: snapshot.sha256.clone(),
            source_commit: snapshot.source_commit.clone(),
            license: snapshot.license.clone(),
            text,
            sha256_verified,
        }))
    }

    /// 目标版本 → 能力集（按引入版本门控特性 + 路径模式）。
    pub fn capabilities(&self, requested: &str) -> CapabilitySet {
        let resolve = self.resolve(requested);
        let gate = resolve.requested.clone();
        let mut supported: Vec<String> = Vec::new();
        let mut supported_paths: Vec<String> = Vec::new();
        let mut unsupported_paths: Vec<String> = Vec::new();
        for f in &self.features {
            if compare_versions(&f.introduced_in, &gate) != Ordering::Greater {
                supported.push(f.id.clone());
                supported_paths.extend(f.path_patterns.iter().cloned());
            } else {
                unsupported_paths.extend(f.path_patterns.iter().cloned());
            }
        }
        supported.sort();
        supported_paths.sort();
        unsupported_paths.sort();
        unsupported_paths.retain(|p| !supported_paths.contains(p));
        let beyond_catalog = self
            .latest_version()
            .map(|latest| compare_versions(&gate, &latest.version) == Ordering::Greater)
            .unwrap_or(false);
        CapabilitySet {
            version: gate,
            approximated_from: resolve.approximated_from,
            supported_features: supported,
            supported_paths,
            unsupported_paths,
            beyond_catalog,
        }
    }

    /// 引用完整性检查：特性 `introduced_in` / `changed_in` / `removed_in` 必须指向目录内版本；
    /// `latest` 至多一个。
    pub fn check_integrity(&self) -> Vec<String> {
        let known: std::collections::BTreeMap<String, ()> = self
            .versions
            .iter()
            .map(|v| (normalize_version(&v.version), ()))
            .collect();
        let mut issues = Vec::new();
        if self.versions.iter().filter(|v| v.latest).count() > 1 {
            issues.push("多个版本标记 latest".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for v in &self.versions {
            let key = normalize_version(&v.version);
            if !seen.insert(key.clone()) {
                issues.push(format!("版本 `{key}` 重复"));
            }
        }
        for f in &self.features {
            if !known.contains_key(&normalize_version(&f.introduced_in)) {
                issues.push(format!(
                    "feature `{}` introduced_in `{}` 不在版本目录",
                    f.id, f.introduced_in
                ));
            }
            if let Some(r) = &f.removed_in {
                if !known.contains_key(&normalize_version(r)) {
                    issues.push(format!(
                        "feature `{}` removed_in `{}` 不在版本目录",
                        f.id, r
                    ));
                }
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

    /// 路径 → 直接命中的 Feature（直接匹配，用于编辑器字段高亮/预览）。
    pub fn features_for_path(&self, path: &str) -> Vec<&Feature> {
        self.features
            .iter()
            .filter(|f| f.path_patterns.iter().any(|p| pattern_matches(p, path)))
            .collect()
    }

    /// 基座字段覆盖检查：每个键路径至少映射到一个 Feature 或直接/祖先模式命中，
    /// 或在 `ALWAYS_PATHS` 显式豁免。
    pub fn check_base_coverage(&self, base: &Value) -> CoverageReport {
        let mut paths = Vec::new();
        collect_key_paths(base, "", &mut paths);
        let mut unmapped = Vec::new();
        for path in &paths {
            if ALWAYS_PATHS.contains(&path.as_str()) {
                continue;
            }
            let mapped = ancestors(path).any(|anc| {
                self.features
                    .iter()
                    .any(|f| f.path_patterns.iter().any(|p| pattern_matches(p, anc)))
            });
            if !mapped {
                unmapped.push(path.clone());
            }
        }
        CoverageReport {
            total: paths.len(),
            unmapped,
        }
    }
}

/// 版本约束检查（Xime `checkVersionConstraint` 语义）：支持 `>= <= > < ^ ~` 前缀；
/// 无操作符恒 true。用于模板 `metadata.app_version` 兼容性。
pub fn check_version_constraint(constraint: &str, version: &str) -> bool {
    let c = constraint.trim();
    if c.is_empty() {
        return true;
    }
    let (op, rest) = if let Some(r) = c.strip_prefix(">=") {
        ("≥", r)
    } else if let Some(r) = c.strip_prefix("<=") {
        ("≤", r)
    } else if let Some(r) = c.strip_prefix("==") {
        ("=", r)
    } else if let Some(r) = c.strip_prefix('>') {
        (">", r)
    } else if let Some(r) = c.strip_prefix('<') {
        ("<", r)
    } else if let Some(r) = c.strip_prefix('^') {
        ("^", r)
    } else if let Some(r) = c.strip_prefix('~') {
        ("~", r)
    } else {
        return true; // 无操作符：恒 true
    };
    let target = parse_version(rest.trim());
    let v = parse_version(version);
    match op {
        "≥" => v >= target,
        "≤" => v <= target,
        ">" => v > target,
        "<" => v < target,
        "=" => v == target,
        "^" => {
            // 同 major 且 >=
            let t = parse_version(rest.trim());
            v.0 == t.0 && v >= target
        }
        "~" => {
            // 同 major.minor 且 >=
            let t = parse_version(rest.trim());
            v.0 == t.0 && v.1 == t.1 && v >= target
        }
        _ => true,
    }
}

/// 键路径收集（与 `scripts/research/version_diff.py` 同规则）：映射节点自身记为叶子并展开
/// `a/b/c`；列表与标量整体记为叶子。
pub fn collect_key_paths(value: &Value, prefix: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if !prefix.is_empty() {
                out.push(prefix.to_string());
            }
            for (k, v) in map {
                let path = if prefix.is_empty() {
                    format!("/{k}")
                } else {
                    format!("{prefix}/{k}")
                };
                collect_key_paths(v, &path, out);
            }
        }
        _ => out.push(prefix.to_string()),
    }
}

/// 路径自身 + 各级祖先（不含空根）。
fn ancestors(path: &str) -> impl Iterator<Item = &str> {
    let mut end = path.len();
    std::iter::from_fn(move || {
        if end == 0 {
            return None;
        }
        let cut = path[..end].rfind('/').unwrap_or(0);
        let candidate = &path[..end];
        end = cut;
        if candidate.is_empty() {
            None
        } else {
            Some(candidate)
        }
    })
}

/// 路径模式匹配：按 `/` 分段，段内支持 `*` 通配（如 `qwerty*`、`*_tablet`）；
/// 模式段数 ≤ 路径段数且逐段命中。
pub fn pattern_matches(pattern: &str, path: &str) -> bool {
    let pat: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if pat.is_empty() || pat.len() > segs.len() {
        return false;
    }
    pat.iter()
        .enumerate()
        .all(|(i, p)| segment_match(p, segs[i]))
}

fn segment_match(pattern: &str, seg: &str) -> bool {
    if !pattern.contains('*') {
        return pattern == seg;
    }
    // 简单 glob：按 * 切分，逐段前后缀匹配
    let parts: Vec<&str> = pattern.split('*').collect();
    let mut pos = 0;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if i == 0 {
            if !seg.starts_with(part) {
                return false;
            }
            pos = part.len();
        } else if i == parts.len() - 1 {
            if !seg.ends_with(part) || seg.len() - part.len() < pos {
                return false;
            }
        } else if let Some(idx) = seg[pos..].find(part) {
            pos += idx + part.len();
        } else {
            return false;
        }
    }
    true
}

/// 规范化版本号：去 `v` 前缀与预发布/快照后缀（`3.7.3-dev.eca73d57` → `3.7.3`）。
pub fn normalize_version(v: &str) -> String {
    let v = v.trim().trim_start_matches(['v', 'V']);
    // 去掉预发布后缀（3.5.0-alpha.1 → 3.5.0；3.7.3-dev.eca73d57 → 3.7.3）
    v.split(['-', '+']).next().unwrap_or(v).to_string()
}

/// 数值三段比较；无法解析的段按 0 处理。
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    parse_version(a).cmp(&parse_version(b))
}

fn parse_version(v: &str) -> (u64, u64, u64) {
    let v = normalize_version(v);
    let mut parts = v.split('.');
    let seg = |p: Option<&str>| p.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    (seg(parts.next()), seg(parts.next()), seg(parts.next()))
}

/// sha256 → hex（目录记录与加载校验用，避免引入 hex crate）。
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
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
        assert_eq!(compare_versions("v3.7.2", "3.7.2"), Ordering::Equal);
        assert_eq!(compare_versions("3.10.0", "3.9.9"), Ordering::Greater);
        assert_eq!(compare_versions("3.6.0-alpha.1", "3.6.0"), Ordering::Equal);
    }

    #[test]
    fn pattern_matching() {
        assert!(pattern_matches(
            "/keyboard/*/keys/*",
            "/keyboard/qwerty/keys/q"
        ));
        assert!(!pattern_matches(
            "/keyboard/*/keys/*",
            "/keyboard/qwerty/keys"
        ));
        assert!(!pattern_matches("/keyboard/*/keys/*", "/keyboard/qwerty"));
        assert!(pattern_matches("/keyboard/qwerty*", "/keyboard/qwerty_en"));
        assert!(pattern_matches(
            "/keyboard/*_tablet",
            "/keyboard/qwerty_tablet"
        ));
        assert!(!pattern_matches("/keyboard/*_tablet", "/keyboard/qwerty"));
        assert!(pattern_matches(
            "/color_schemes/*/dynamic_color",
            "/color_schemes/dynamic/dynamic_color"
        ));
    }

    #[test]
    fn version_constraint() {
        assert!(check_version_constraint(">=3.0.0", "3.7.2"));
        assert!(!check_version_constraint(">=3.6.1", "3.6.0"));
        assert!(check_version_constraint(">=3.6.1", "3.6.1"));
        assert!(check_version_constraint(">=3.6.1", "3.7.0"));
        assert!(check_version_constraint("^3.5.0", "3.5.9"));
        assert!(check_version_constraint("^3.5.0", "3.6.0")); // caret：同 major 即满足
        assert!(!check_version_constraint("^3.5.0", "4.0.0"));
        assert!(check_version_constraint("~3.5.0", "3.5.9"));
        assert!(!check_version_constraint("~3.5.0", "3.6.0"));
        assert!(check_version_constraint("", "2.0.0"));
        assert!(check_version_constraint("3.0.0", "3.0.0")); // 无操作符恒 true
    }

    #[test]
    fn key_paths_rule() {
        let v: Value =
            serde_json::from_str(r#"{"a": {"b": 1}, "c": [1, 2], "d": {"e": {"f": 2}}}"#).unwrap();
        let mut paths = Vec::new();
        collect_key_paths(&v, "", &mut paths);
        assert_eq!(paths, vec!["/a", "/a/b", "/c", "/d", "/d/e", "/d/e/f"]);
    }
}
