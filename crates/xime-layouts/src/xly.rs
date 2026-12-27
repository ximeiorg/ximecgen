//! `.xly` 布局包导出/导入（计划 §3.3.4；TODO 3.2/3.3）。
//!
//! `.xly` = zip：根级 `xime.custom.yaml` + 白名单资源目录（`sounds/ themes/ fonts/`，
//! 不含 `images/` 预览图）。安全校验（拒绝绝对路径、`..`、符号链接、超限大小、
//! 压缩炸弹；扩展名按目录白名单）。
//!
//! 导入流式读取带上限（声明尺寸可撒谎，读取按 `take` 截断核对）。

use std::io::{Cursor, Read, Write};

use zip::{write::FileOptions, CompressionMethod, ZipArchive, ZipWriter};

/// `.xly` 资源目录扩展名白名单（计划 §3.3.4）。
pub mod ext {
    pub const SOUNDS: &[&str] = &["ogg", "mp3", "wav", "m4a", "aac", "flac", "opus"];
    pub const FONTS: &[&str] = &["ttf", "otf", "ttc", "woff", "woff2"];
    /// fonts/ 随包许可文本（如 OFL.txt）。
    pub const FONTS_LICENSE: &[&str] = &["txt", "md"];
    /// svg = 单色图标（Xime 候选栏 logo/工具栏/键面图标）。
    pub const THEMES: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "avif", "svg"];
}

/// 解包限制（zip 炸弹防护）。
#[derive(Debug, Clone)]
pub struct XlyLimits {
    /// 解压后总字节上限（默认 128MiB）。
    pub max_total_bytes: u64,
    /// 条目数上限（默认 512）。
    pub max_entries: usize,
    /// 单条目压缩比上限（默认 200:1；小于 64KiB 不计）。
    pub max_ratio: u32,
}

impl Default for XlyLimits {
    fn default() -> Self {
        Self {
            max_total_bytes: 128 * 1024 * 1024,
            max_entries: 512,
            max_ratio: 200,
        }
    }
}

/// 解包出的资源。
#[derive(Debug, Clone, PartialEq)]
pub struct XlyAsset {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// 解包结果（yaml + 资源 + 被拒条目）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct XlyContents {
    pub yaml: Option<Vec<u8>>,
    pub assets: Vec<XlyAsset>,
    /// 被拒条目：(路径, 原因)。
    pub skipped: Vec<(String, String)>,
}

/// 目录扩展名白名单校验（根 `xime.custom.yaml` 不查扩展名）。
pub fn asset_ext_allowed(path: &str) -> Result<(), String> {
    let mut parts = path.split('/');
    let top = parts.next().unwrap_or("");
    let allowed: &[&str] = match top {
        "sounds" => ext::SOUNDS,
        "fonts" => {
            if ext::FONTS.contains(
                &path
                    .rsplit('.')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
            ) {
                ext::FONTS
            } else {
                // fonts/ 随包许可文本（如 OFL.txt）
                ext::FONTS_LICENSE
            }
        }
        "themes" => ext::THEMES,
        _ => return Ok(()), // 非资源目录（校验器已挡）
    };
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if allowed.contains(&ext.as_str()) {
        Ok(())
    } else {
        Err(format!("扩展名 `{ext}` 不在 {top}/ 白名单: {path}"))
    }
}

/// 导出 `.xly`：根级 `xime.custom.yaml` + 白名单资源（导出前全量校验）。
pub fn export_xly(yaml: &[u8], assets: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    // 导出侧先全量校验（导入侧同样挡）
    crate::validate_xly_entry("xime.custom.yaml", yaml.len() as u64).and_then(|_| {
        for (path, bytes) in assets {
            crate::validate_xly_entry(path, bytes.len() as u64)?;
            asset_ext_allowed(path)?;
        }
        Ok(())
    })?;

    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let options = || -> FileOptions<()> {
            FileOptions::default().compression_method(CompressionMethod::Deflated)
        };
        zip.start_file("xime.custom.yaml", options())
            .map_err(|e| format!("写 xime.custom.yaml: {e}"))?;
        zip.write_all(yaml)
            .map_err(|e| format!("写 xime.custom.yaml: {e}"))?;
        let mut sorted: Vec<_> = assets.iter().collect();
        sorted.sort_by(|a, b| a.0.cmp(b.0));
        for (path, bytes) in sorted {
            zip.start_file(path, options())
                .map_err(|e| format!("写 {path}: {e}"))?;
            zip.write_all(bytes)
                .map_err(|e| format!("写 {path}: {e}"))?;
        }
        zip.finish().map_err(|e| format!("zip finish: {e}"))?;
    }
    Ok(buf.into_inner())
}

/// 导出多工程捆绑包（zip：`manifest.json` + `<id>/xime.custom.yaml` + 白名单资源）。
/// 与 `.xly` 不同：允许多个 `<id>/` 子目录；id 仅字母数字 `_-.`，资源仍走扩展名白名单。
pub type BundleProject = (String, Vec<u8>, Vec<(String, Vec<u8>)>);

pub fn export_bundle(manifest: &[u8], projects: &[BundleProject]) -> Result<Vec<u8>, String> {
    for (id, yaml, assets) in projects {
        let id_ok = !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
            && !id.contains("..");
        if !id_ok {
            return Err(format!("非法工程 id: {id}"));
        }
        let _ = yaml;
        for (rel, bytes) in assets {
            crate::validate_xly_entry(rel, bytes.len() as u64)?;
            asset_ext_allowed(rel)?;
        }
    }
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let options = || -> FileOptions<()> {
            FileOptions::default().compression_method(CompressionMethod::Deflated)
        };
        zip.start_file("manifest.json", options())
            .map_err(|e| format!("写 manifest.json: {e}"))?;
        zip.write_all(manifest)
            .map_err(|e| format!("写 manifest.json: {e}"))?;
        for (id, yaml, assets) in projects {
            let ypath = format!("{id}/xime.custom.yaml");
            zip.start_file(&ypath, options())
                .map_err(|e| format!("写 {ypath}: {e}"))?;
            zip.write_all(yaml)
                .map_err(|e| format!("写 {ypath}: {e}"))?;
            let mut sorted: Vec<_> = assets.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            for (rel, bytes) in sorted {
                let path = format!("{id}/{rel}");
                zip.start_file(&path, options())
                    .map_err(|e| format!("写 {path}: {e}"))?;
                zip.write_all(bytes)
                    .map_err(|e| format!("写 {path}: {e}"))?;
            }
        }
        zip.finish().map_err(|e| format!("zip finish: {e}"))?;
    }
    Ok(buf.into_inner())
}

/// 解包 `.xly`（安全校验 + 上限；非白名单/坏扩展名条目记入 `skipped` 不中断）。
pub fn unpack_xly(bytes: &[u8], limits: &XlyLimits) -> Result<XlyContents, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("zip 打开: {e}"))?;
    let mut out = XlyContents::default();
    let mut total: u64 = 0;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("条目 {i}: {e}"))?;
        let name = entry
            .name()
            .map_err(|e| format!("条目 {i} 名称: {e}"))?
            .trim_start_matches("./")
            .to_string();

        // 条目数上限
        if out.assets.len() + out.skipped.len() + usize::from(out.yaml.is_some())
            >= limits.max_entries
        {
            return Err(format!("条目数超上限 {}（{name} 起）", limits.max_entries));
        }

        // 目录条目跳过（.xly 不写目录项）
        if entry.is_dir() {
            out.skipped.push((name, "目录条目".into()));
            continue;
        }

        // 符号链接（unix mode S_IFLNK）
        if let Some(mode) = entry.unix_mode() {
            if mode & 0o170_000 == 0o120_000 {
                out.skipped.push((name, "符号链接".into()));
                continue;
            }
        }

        // 声明尺寸（撒谎则由读取上限兜底）
        let declared = entry.compressed_size().max(1);
        if let Err(reason) = crate::validate_xly_entry(&name, entry.size()) {
            out.skipped.push((name, reason));
            continue;
        }
        if let Err(reason) = asset_ext_allowed(&name) {
            out.skipped.push((name, reason));
            continue;
        }

        // 流式读取（上限截断 + 压缩比检查）
        let cap = limits.max_total_bytes.saturating_sub(total);
        let mut limited = entry.by_ref().take(cap + 1);
        let mut buf = Vec::new();
        limited
            .read_to_end(&mut buf)
            .map_err(|e| format!("读 {name}: {e}"))?;
        if buf.len() as u64 > cap {
            return Err(format!(
                "解压后总量超上限 {} bytes（{name}）",
                limits.max_total_bytes
            ));
        }
        if buf.len() >= 64 * 1024
            && (buf.len() as u64) > declared.saturating_mul(limits.max_ratio as u64)
        {
            out.skipped.push((
                name,
                format!("压缩炸弹嫌疑（{}:1）", buf.len() as u64 / declared),
            ));
            continue;
        }
        total += buf.len() as u64;

        if name == "xime.custom.yaml" {
            if out.yaml.is_some() {
                out.skipped.push((name, "重复的 xime.custom.yaml".into()));
                continue;
            }
            out.yaml = Some(buf);
        } else {
            out.assets.push(XlyAsset {
                path: name,
                bytes: buf,
            });
        }
    }

    out.assets.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// 从内存 zip 字节嗅探 `.xly`（`PK\x03\x04` local file header 魔数）。
pub fn looks_like_xly(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ext_whitelist() {
        assert!(asset_ext_allowed("sounds/a.ogg").is_ok());
        assert!(asset_ext_allowed("sounds/a.mp3").is_ok());
        assert!(asset_ext_allowed("fonts/Key.ttf").is_ok());
        assert!(asset_ext_allowed("themes/bg.PNG").is_ok());
        assert!(asset_ext_allowed("sounds/evil.sh").is_err());
        assert!(asset_ext_allowed("fonts/a.ogg").is_err());
        assert!(asset_ext_allowed("themes/a.ttf").is_err());
        assert!(asset_ext_allowed("xime.custom.yaml").is_ok());
    }
}
