//! `.xly` 导出/导入测试（TODO 3.2/3.3）：往返、恶意条目、压缩炸弹、
//! 扩展名白名单、上限。

use std::io::{Cursor, Write};

use xime_layouts::{export_xly, looks_like_xly, unpack_xly, XlyLimits};
use zip::{write::FileOptions, CompressionMethod, ZipWriter};

fn yaml_bytes() -> &'static [u8] {
    b"metadata:\n  app_name: Xime\nkeyboard:\n  qwerty:\n    keys: {}\n"
}

fn assets() -> Vec<(String, Vec<u8>)> {
    vec![
        (
            "sounds/piano/c4.ogg".to_string(),
            vec![0x4F, 0x67, 0x67, 0x53, 1, 2, 3],
        ),
        ("themes/bg.png".to_string(), vec![9, 8, 7, 6]),
        ("fonts/Key.ttf".to_string(), vec![1, 0, 0, 0]),
    ]
}

/// 导出 → 解包往返：yaml + 资源逐字节一致。
#[test]
fn roundtrip() {
    let owned = assets();
    let list: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let xly = export_xly(yaml_bytes(), &list).expect("导出");
    assert!(looks_like_xly(&xly), "PK 魔数");
    let contents = unpack_xly(&xly, &XlyLimits::default()).expect("解包");
    assert_eq!(contents.yaml.as_deref(), Some(yaml_bytes()));
    assert_eq!(contents.assets.len(), 3);
    assert_eq!(contents.skipped.len(), 0, "skipped: {:?}", contents.skipped);
    for (path, want) in &owned {
        let got = contents
            .assets
            .iter()
            .find(|a| &a.path == path)
            .unwrap_or_else(|| panic!("缺 {path}"));
        assert_eq!(&got.bytes, want, "{path} 字节");
    }
}

/// 纯 yaml 包（无资源）。
#[test]
fn yaml_only() {
    let xly = export_xly(yaml_bytes(), &[]).expect("导出");
    let contents = unpack_xly(&xly, &XlyLimits::default()).unwrap();
    assert_eq!(contents.yaml.as_deref(), Some(yaml_bytes()));
    assert!(contents.assets.is_empty());
}

/// 手工构造恶意 zip 条目（绕过导出侧校验）。
fn raw_zip(entries: &[(&str, &[u8], CompressionMethod)]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        for (name, bytes, method) in entries {
            let opts: zip::write::FileOptions<()> =
                FileOptions::default().compression_method(*method);
            zip.start_file(*name, opts).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }
    buf.into_inner()
}

/// 非白名单路径 → skipped（不中断其余条目）。
#[test]
fn malicious_paths_skipped() {
    let zip = raw_zip(&[
        (
            "xime.custom.yaml",
            yaml_bytes(),
            CompressionMethod::Deflated,
        ),
        ("images/preview.png", b"png-ish", CompressionMethod::Stored),
        ("README.md", b"hi", CompressionMethod::Stored),
        ("sounds/a.ogg", b"OGGS", CompressionMethod::Deflated),
    ]);
    let contents = unpack_xly(&zip, &XlyLimits::default()).expect("解包");
    assert_eq!(contents.yaml.as_deref(), Some(yaml_bytes()));
    assert_eq!(
        contents
            .assets
            .iter()
            .map(|a| a.path.as_str())
            .collect::<Vec<_>>(),
        vec!["sounds/a.ogg"]
    );
    assert_eq!(contents.skipped.len(), 2, "{:?}", contents.skipped);
    assert!(contents
        .skipped
        .iter()
        .all(|(_, why)| why.contains("白名单") || why.contains("穿越") || why.contains("绝对")));
}

/// 扩展名白名单（sounds/ 里放 .sh）。
#[test]
fn bad_extension_skipped() {
    let zip = raw_zip(&[
        (
            "xime.custom.yaml",
            yaml_bytes(),
            CompressionMethod::Deflated,
        ),
        ("sounds/evil.sh", b"#!/bin/sh", CompressionMethod::Stored),
        ("sounds/ok.ogg", b"OGGS", CompressionMethod::Deflated),
    ]);
    let contents = unpack_xly(&zip, &XlyLimits::default()).unwrap();
    assert_eq!(contents.assets.len(), 1);
    assert_eq!(contents.assets[0].path, "sounds/ok.ogg");
    assert!(contents
        .skipped
        .iter()
        .any(|(p, w)| p == "sounds/evil.sh" && w.contains("扩展名")));
}

/// 符号链接条目（zip add_symlink 写 S_IFLNK）→ skipped。
#[test]
fn symlink_skipped() {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts: zip::write::FileOptions<()> = FileOptions::default();
        zip.start_file("xime.custom.yaml", opts).unwrap();
        zip.write_all(yaml_bytes()).unwrap();
        let sym: zip::write::FileOptions<()> = FileOptions::default();
        zip.add_symlink("sounds/link.ogg", "../../etc/passwd", sym)
            .unwrap();
        zip.finish().unwrap();
    }
    let contents = unpack_xly(&buf.into_inner(), &XlyLimits::default()).unwrap();
    assert!(contents.assets.is_empty());
    assert!(
        contents
            .skipped
            .iter()
            .any(|(p, w)| p == "sounds/link.ogg" && w.contains("符号链接")),
        "{:?}",
        contents.skipped
    );
}

/// 压缩炸弹：声明极小、解压超限比 → skipped。
#[test]
fn bomb_skipped() {
    // 1MiB 零块 deflate 后极小（比例 > 200:1 且 ≥ 64KiB）
    let big = vec![0u8; 1024 * 1024];
    let zip = raw_zip(&[
        (
            "xime.custom.yaml",
            yaml_bytes(),
            CompressionMethod::Deflated,
        ),
        ("sounds/bomb.ogg", &big, CompressionMethod::Deflated),
    ]);
    let contents = unpack_xly(&zip, &XlyLimits::default()).unwrap();
    assert!(contents.assets.is_empty());
    assert!(
        contents
            .skipped
            .iter()
            .any(|(p, w)| p == "sounds/bomb.ogg" && w.contains("炸弹")),
        "{:?}",
        contents.skipped
    );
}

/// 总量上限：解出内容超 max_total_bytes → Err（高熵数据过压缩比检查）。
#[test]
fn total_limit_exceeded() {
    // 简单 LCG 伪随机（不可压缩，比值 ~1:1）
    let mut big = Vec::with_capacity(200 * 1024);
    let mut state: u32 = 0x1234_5678;
    for _ in 0..200 * 1024 {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        big.push((state >> 16) as u8);
    }
    let zip = raw_zip(&[
        (
            "xime.custom.yaml",
            yaml_bytes(),
            CompressionMethod::Deflated,
        ),
        ("sounds/a.ogg", &big, CompressionMethod::Deflated),
        ("sounds/b.ogg", &big, CompressionMethod::Deflated),
        ("sounds/c.ogg", &big, CompressionMethod::Deflated),
    ]);
    let limits = XlyLimits {
        max_total_bytes: 300 * 1024,
        ..Default::default()
    };
    let err = unpack_xly(&zip, &limits).unwrap_err();
    assert!(err.contains("超上限"), "{err}");
}

/// 单资源 64MiB 上限（validate_xly_entry 声明尺寸即挡）。
#[test]
fn entry_size_limit() {
    assert!(xime_layouts::validate_xly_entry("sounds/big.ogg", 64 * 1024 * 1024).is_ok());
    assert!(xime_layouts::validate_xly_entry("sounds/big.ogg", 64 * 1024 * 1024 + 1).is_err());
}

/// 非 zip 输入 → Err。
#[test]
fn not_a_zip() {
    assert!(!looks_like_xly(b"metadata:\n  app_name: Xime\n"));
    let err = unpack_xly(b"not a zip at all", &XlyLimits::default()).unwrap_err();
    assert!(err.contains("zip"), "{err}");
}
