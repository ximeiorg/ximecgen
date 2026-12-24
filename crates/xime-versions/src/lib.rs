//! Xime 版本目录与特性能力管理（`docs/version-model.md`、计划 §3.7）。
//!
//! 纯数据 + 能力解析，不依赖 UI / GPUI。目录数据由 `catalog/versions.toml` +
//! `catalog/features.toml` + `bases/` 快照承载（阶段 1.2 落盘，这里先提供模型与加载/解析逻辑）。

pub mod catalog;

pub use catalog::{
    BaseSnapshot, CapabilitySet, Catalog, Feature, FeatureCategory, PlatformScope, PreviewStatus,
    ResolveResult, VersionChange, XimeVersion,
};
