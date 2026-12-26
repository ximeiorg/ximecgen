//! Xime 版本目录与特性能力管理（`docs/version-model.md`、计划 §3.7）。
//!
//! 纯数据 + 能力解析，不依赖 UI / GPUI。目录数据由 `catalog/versions.toml` +
//! `catalog/features.toml` + `fixtures/xime/base/` 快照承载：
//! - [`Catalog::builtin`]：内嵌目录（离线默认）；
//! - [`Catalog::load_dir`]：从磁盘目录加载（版本数据包更新）；
//! - [`Catalog::resolve_base`]：目标版本 → 基座快照（含 sha256 校验与近似回退）。

pub mod catalog;

pub use catalog::{
    check_version_constraint, collect_key_paths, compare_versions, normalize_version,
    pattern_matches, AnchorType, BaseSnapshot, CapabilitySet, Catalog, CatalogError, Channel,
    CoverageReport, Feature, FeatureCategory, PlatformScope, PreviewStatus, ResolveResult,
    ResolvedBase, SchemaGeneration, VersionChange, XimeVersion, ALWAYS_PATHS, DEFAULT_BASE_LICENSE,
};
