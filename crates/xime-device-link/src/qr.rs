//! 二维码地址解码（Xime 无线导入「扫码配对」消费端，`docs/device-push.md` §2.1）。
//!
//! 手机侧无线导入页的二维码给出 `http://<ip>:<port>`（`findAvailablePort` 的
//! 真实端口号）；桌面/CLI 把截图或照片拖进来解码即得地址，免掉 LAN 逐端口
//! 扫描与手填 URL。解码 = image 灰度化 → [`rqrr`] capstone 定位 + 纠错解码。

/// 二维码解码错误。
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum QrError {
    /// 图像读取失败（非图像/字节损坏）。
    #[error("图像读取失败：{0}")]
    Image(String),
    /// 图像可解码但没找到二维码（或全部解码失败）。
    #[error("图像中未找到可解码的二维码")]
    NoQr,
    /// 解出了内容但不是导入 URL。
    #[error("二维码内容不是导入 URL：{text:?}")]
    NotImportUrl { text: String },
}

/// 解码图像中的第一个有效导入 URL，返回规范化地址
/// `scheme://host:port`。
pub fn decode_import_qr(bytes: &[u8]) -> Result<String, QrError> {
    let img = image::load_from_memory(bytes).map_err(|e| QrError::Image(e.to_string()))?;
    let luma = img.to_luma8();
    let (w, h) = (luma.width() as usize, luma.height() as usize);
    let buf = luma.into_raw();
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| buf[y * w + x]);
    let mut decoded: Vec<String> = Vec::new();
    for grid in prepared.detect_grids() {
        if let Ok((_meta, content)) = grid.decode() {
            decoded.push(content);
        }
    }
    for text in &decoded {
        if let Ok(address) = normalize_import_url(text) {
            return Ok(address);
        }
    }
    match decoded.into_iter().next() {
        Some(text) => Err(QrError::NotImportUrl { text }),
        None => Err(QrError::NoQr),
    }
}

/// 导入 URL 规范化：接受 `http(s)://host:port[/…]` 或裸 `host:port`；
/// 端口必填（Xime 二维码总是带真实端口）。路径/查询丢弃，返回
/// `scheme://host:port`（scheme 缺省 `http`）。
pub fn normalize_import_url(text: &str) -> Result<String, QrError> {
    let t = text.trim();
    let bad = || QrError::NotImportUrl {
        text: t.to_string(),
    };
    let (scheme, rest) = match t.split_once("://") {
        Some((s @ ("http" | "https"), rest)) => (s, rest),
        _ => ("http", t),
    };
    // authority 段：host[:port]（截到首个 /?# 为止）
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains(char::is_whitespace) {
        return Err(bad());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p),
        None => return Err(bad()), // 裸 host 无端口：不猜 80
    };
    let port: u16 = port.parse().map_err(|_| bad())?;
    if host.is_empty() || host == "[::]" || port == 0 {
        return Err(bad());
    }
    Ok(format!("{scheme}://{host}:{port}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Luma};
    use qrcode::{Color, QrCode};

    /// 二维码 → 灰度 PNG 字节（4 模块静区 + 8× 放大，rqrr 最佳情形）。
    fn qr_png(text: &str) -> Vec<u8> {
        let code = QrCode::new(text).unwrap();
        let n = code.width();
        let (scale, quiet) = (8usize, 4usize);
        let size = (n + quiet * 2) * scale;
        let mut px = vec![255u8; size * size];
        for y in 0..n {
            for x in 0..n {
                if matches!(code[(x, y)], Color::Dark) {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let py = (y + quiet) * scale + dy;
                            let pxx = (x + quiet) * scale + dx;
                            px[py * size + pxx] = 0;
                        }
                    }
                }
            }
        }
        let img =
            ImageBuffer::<Luma<u8>, _>::from_raw(size as u32, size as u32, px).expect("尺寸一致");
        let mut out = Vec::new();
        image::DynamicImage::ImageLuma8(img)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn roundtrip_import_url() {
        let addr = decode_import_qr(&qr_png("http://192.168.31.115:5000")).unwrap();
        assert_eq!(addr, "http://192.168.31.115:5000");
    }

    #[test]
    fn normalize_variants() {
        assert_eq!(
            normalize_import_url("10.0.0.2:5001").unwrap(),
            "http://10.0.0.2:5001"
        );
        assert_eq!(
            normalize_import_url("https://a.b.c:123/").unwrap(),
            "https://a.b.c:123"
        );
        assert_eq!(
            normalize_import_url("http://1.2.3.4:5000/index.html?q=1").unwrap(),
            "http://1.2.3.4:5000"
        );
        assert_eq!(
            normalize_import_url("  http://9.9.9.9:5000  ").unwrap(),
            "http://9.9.9.9:5000"
        );
        // 非法形态
        assert!(matches!(
            normalize_import_url("hello world"),
            Err(QrError::NotImportUrl { .. })
        ));
        assert!(normalize_import_url("http://host:abc").is_err()); // 端口非数
        assert!(normalize_import_url("http://1.2.3.4:0").is_err()); // 端口 0
        assert!(normalize_import_url("10.0.0.2").is_err()); // 裸 host 无端口
        assert!(normalize_import_url("ftp://1.2.3.4:21").is_err()); // 非 http(s)
    }

    #[test]
    fn not_url_and_junk() {
        let err = decode_import_qr(&qr_png("hello world")).unwrap_err();
        assert!(matches!(err, QrError::NotImportUrl { text } if text == "hello world"));
        assert!(matches!(
            decode_import_qr(&[1, 2, 3, 4, 5]),
            Err(QrError::Image(_))
        ));
    }

    #[test]
    fn blank_image_is_no_qr() {
        // 全白图：图像合法但没有二维码
        let size = 96u32;
        let img = ImageBuffer::<Luma<u8>, _>::from_pixel(size, size, Luma([255u8]));
        let mut out = Vec::new();
        image::DynamicImage::ImageLuma8(img)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        assert!(matches!(decode_import_qr(&out), Err(QrError::NoQr)));
    }
}
