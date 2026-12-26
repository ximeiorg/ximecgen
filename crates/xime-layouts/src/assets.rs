//! 工程资源模型与引用校验（计划 §3.3.3；TODO 3.3）。
//!
//! 资源 = 工程内白名单目录（`sounds/ themes/ fonts/`）文件；引用来自配置：
//! - `keyboard.<段>.keys.<id>.sound`（内置名 `standard/delete/space/enter/none` 之外视为路径）
//! - `keyboard.fonts.{key_font,key_label_font,candidate_font,comment_font}`（路径含 `/` 或字体扩展名）
//! - `*.background { type: image, src: ... }`（color_schemes / keyboard 背景图）
//!
//! 校验：引用存在性 / 路径范围（相对、白名单目录）/ 未被引用的资源。

use serde::Serialize;
use serde_json::Value;

/// 资源类型（按白名单顶层目录）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetKind {
    Sound,
    Font,
    Theme,
}

impl AssetKind {
    pub fn from_top(top: &str) -> Option<Self> {
        match top {
            "sounds" => Some(Self::Sound),
            "fonts" => Some(Self::Font),
            "themes" => Some(Self::Theme),
            _ => None,
        }
    }
}

/// 资源清单条目。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AssetEntry {
    /// 工程相对路径（如 `sounds/piano/c4.ogg`）。
    pub path: String,
    pub kind: AssetKind,
    pub bytes: u64,
}

/// 配置引用。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResourceRef {
    /// 引用值（资源相对路径）。
    pub path: String,
    /// 配置 JSON Pointer。
    pub pointer: String,
    pub kind: AssetKind,
}

/// 内置音效名（非路径）。
const BUILTIN_SOUNDS: &[&str] = &["standard", "delete", "space", "enter", "none"];

/// 字体扩展名（值判定为路径用）。
const FONT_EXTS: &[&str] = &["ttf", "otf", "ttc", "woff", "woff2"];

/// 引用路径分类（按前缀白名单；不匹配 = 越界/未知 → 引用无效）。
fn classify(path: &str) -> Option<AssetKind> {
    let top = path.split('/').next().unwrap_or("");
    if path.starts_with('/')
        || path.contains('\\')
        || path
            .split('/')
            .any(|s| s == ".." || s == "." || s.is_empty())
    {
        return None; // 绝对路径/反斜杠/穿越
    }
    AssetKind::from_top(top)
}

/// sound 引用是否路径（内置名之外）。
fn is_sound_path(v: &str) -> bool {
    !v.is_empty() && !BUILTIN_SOUNDS.contains(&v)
}

/// 字体值是否路径（含 `/` 或字体扩展名；裸字体族名不算）。
fn is_font_path(v: &str) -> bool {
    if v.is_empty() {
        return false;
    }
    if v.contains('/') {
        return true;
    }
    let ext = v.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    FONT_EXTS.contains(&ext.as_str())
}

/// 递归收集配置引用（sound / fonts / image 背景）。
pub fn collect_refs(value: &Value) -> Vec<ResourceRef> {
    let mut out = Vec::new();
    walk_refs(value, "", &mut out);
    out.sort_by(|a, b| a.path.cmp(&b.path).then(a.pointer.cmp(&b.pointer)));
    out
}

fn walk_refs(v: &Value, pointer: &str, out: &mut Vec<ResourceRef>) {
    match v {
        Value::Object(map) => {
            // image 背景对象：{type: image, src: ...}（越界路径也收集，check 分流 invalid）
            if map.get("type").and_then(|t| t.as_str()) == Some("image") {
                for key in ["src", "src_dark"] {
                    if let Some(src) = map.get(key).and_then(|s| s.as_str()) {
                        if !src.is_empty() {
                            out.push(ResourceRef {
                                path: src.to_string(),
                                pointer: format!("{pointer}/{key}"),
                                kind: classify(src).unwrap_or(AssetKind::Theme),
                            });
                        }
                    }
                }
            }
            for (k, child) in map {
                let child_pointer = format!("{pointer}/{k}");
                if k == "sound" {
                    if let Some(s) = child.as_str() {
                        if is_sound_path(s) {
                            out.push(ResourceRef {
                                path: s.to_string(),
                                pointer: child_pointer,
                                kind: classify(s).unwrap_or(AssetKind::Sound),
                            });
                        }
                    }
                } else if k == "fonts" {
                    if let Some(obj) = child.as_object() {
                        for (fk, fv) in obj {
                            let Some(s) = fv.as_str() else { continue };
                            if !is_font_path(s) {
                                continue;
                            }
                            out.push(ResourceRef {
                                path: s.to_string(),
                                pointer: format!("{child_pointer}/{fk}"),
                                kind: classify(s).unwrap_or(AssetKind::Font),
                            });
                        }
                    }
                } else {
                    walk_refs(child, &child_pointer, out);
                }
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                walk_refs(item, &format!("{pointer}/{i}"), out);
            }
        }
        _ => {}
    }
}

/// 资源清单 + 引用校验报告。
#[derive(Debug, Clone, Default, Serialize)]
pub struct ResourceReport {
    /// 磁盘资源清单（相对路径排序）。
    pub assets: Vec<AssetEntry>,
    /// 配置引用（排序）。
    pub refs: Vec<ResourceRef>,
    /// 引用了但磁盘缺失。
    pub missing: Vec<ResourceRef>,
    /// 磁盘有但无引用。
    pub unreferenced: Vec<AssetEntry>,
    /// 越界/未知引用路径（绝对/穿越/非白名单目录）。
    pub invalid: Vec<ResourceRef>,
    pub total_bytes: u64,
}

/// 扫描工程白名单资源目录。
pub fn scan_assets(root: &std::path::Path) -> Vec<AssetEntry> {
    let mut out = Vec::new();
    for (dir, kind) in [
        ("sounds", AssetKind::Sound),
        ("themes", AssetKind::Theme),
        ("fonts", AssetKind::Font),
    ] {
        let base = root.join(dir);
        if base.is_dir() {
            scan_dir(&base, root, kind, &mut out);
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

fn scan_dir(
    dir: &std::path::Path,
    root: &std::path::Path,
    kind: AssetKind,
    out: &mut Vec<AssetEntry>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir(&path, root, kind, out);
        } else if let Ok(meta) = entry.metadata() {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(AssetEntry {
                path: rel,
                kind,
                bytes: meta.len(),
            });
        }
    }
}

/// 引用校验：存在性 / 越界 / 未引用。
pub fn check_resources(root: &std::path::Path, custom: &Value) -> ResourceReport {
    let assets = scan_assets(root);
    let total_bytes = assets.iter().map(|a| a.bytes).sum();
    let all_refs = collect_refs(custom);
    let mut report = ResourceReport {
        assets,
        total_bytes,
        ..Default::default()
    };
    report.refs = all_refs
        .iter()
        .filter(|r| classify(&r.path).is_some())
        .cloned()
        .collect();
    report.invalid = all_refs
        .iter()
        .filter(|r| classify(&r.path).is_none())
        .cloned()
        .collect();
    let on_disk: std::collections::HashSet<String> =
        report.assets.iter().map(|a| a.path.clone()).collect();
    report.missing = report
        .refs
        .iter()
        .filter(|r| !on_disk.contains(r.path.as_str()))
        .cloned()
        .collect();
    let referenced: std::collections::HashSet<&str> =
        report.refs.iter().map(|r| r.path.as_str()).collect();
    report.unreferenced = report
        .assets
        .iter()
        .filter(|a| !referenced.contains(a.path.as_str()))
        .cloned()
        .collect();
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn classify_paths() {
        assert!(classify("sounds/a.ogg").is_some());
        assert!(classify("fonts/K.ttf").is_some());
        assert!(classify("themes/bg.png").is_some());
        assert!(classify("/etc/passwd").is_none());
        assert!(classify("themes/../evil.png").is_none());
        assert!(classify("images/x.png").is_none());
    }

    #[test]
    fn collect_from_config() {
        let v = json!({
            "keyboard": {
                "qwerty": {
                    "keys": {
                        "q": { "sound": "sounds/piano/c4.ogg" },
                        "w": { "sound": "standard" },
                        "e": { "sound": "none" },
                    }
                },
                "fonts": {
                    "key_font": "fonts/Maple.ttf",
                    "candidate_font": "System Sans",
                }
            },
            "color_schemes": {
                "s1": { "background": { "type": "image", "src": "themes/bg.png" } },
                "s2": { "background": { "type": "solid" } },
            }
        });
        let refs = collect_refs(&v);
        let paths: Vec<_> = refs.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(
            paths,
            vec!["fonts/Maple.ttf", "sounds/piano/c4.ogg", "themes/bg.png"]
        );
        // pointer 定位
        assert!(refs
            .iter()
            .any(|r| r.pointer == "/keyboard/qwerty/keys/q/sound"));
        assert!(refs
            .iter()
            .any(|r| r.pointer == "/color_schemes/s1/background/src"));
    }

    #[test]
    fn invalid_and_missing() {
        let v = json!({
            "keyboard": { "qwerty": { "keys": { "q": { "sound": "sounds/gone.ogg" } } } },
            "color_schemes": {
                "s1": { "background": { "type": "image", "src": "/abs/bg.png" } }
            }
        });
        let report = check_resources(std::path::Path::new("/nonexistent"), &v);
        assert_eq!(report.missing.len(), 1);
        assert_eq!(report.missing[0].path, "sounds/gone.ogg");
        assert_eq!(report.invalid.len(), 1);
        assert_eq!(report.invalid[0].path, "/abs/bg.png");
    }
}
