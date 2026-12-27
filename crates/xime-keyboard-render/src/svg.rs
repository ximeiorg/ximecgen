//! SVG 光栅化（resvg）：工具栏/logo/按键图标等 SVG 资源进普通图片缓存。
//!
//! 按内在尺寸超采样一次（≤1024 长边），之后走既有 fit 缩放路径；
//! 无 system-fonts feature，`<text>` 元素依赖宿主字体解析（图标语料以路径为主）。

use image::RgbaImage;

/// SVG 超采样上限（长边像素）。
const SVG_MAX_SIDE: u32 = 1024;

/// SVG 字节 → RGBA 位图（内在尺寸超采样，长边封顶 [`SVG_MAX_SIDE`]）。
pub fn rasterize_svg(bytes: &[u8]) -> Option<RgbaImage> {
    let opts = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(bytes, &opts).ok()?;
    let intrinsic = tree.size();
    let (mut w, mut h) = (intrinsic.width(), intrinsic.height());
    if w <= 0.0 || h <= 0.0 {
        // 无内在尺寸（缺 width/height/viewBox）：兜底 256
        w = 256.0;
        h = 256.0;
    }
    let scale = (SVG_MAX_SIDE as f32 / w.max(h)).clamp(1.0, 4.0);
    let (dw, dh) = ((w * scale).ceil() as u32, (h * scale).ceil() as u32);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(dw, dh)?;
    let transform = resvg::tiny_skia::Transform::from_scale(dw as f32 / w, dh as f32 / h);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    RgbaImage::from_raw(dw, dh, pixmap.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CIRCLE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><circle cx="12" cy="12" r="10" fill="#E08A72"/></svg>"##;

    #[test]
    fn rasterizes_with_alpha() {
        let img = rasterize_svg(CIRCLE_SVG).expect("rasterize");
        assert_eq!(img.width(), 96, "24 × 4 超采样");
        assert_eq!(img.height(), 96);
        // 中心不透明、角落透明
        let c = img.get_pixel(48, 48);
        assert_eq!(&c.0, &[0xE0, 0x8A, 0x72, 0xFF]);
        let corner = img.get_pixel(2, 2);
        assert_eq!(corner.0[3], 0);
    }

    #[test]
    fn garbage_returns_none() {
        assert!(rasterize_svg(b"not an svg").is_none());
    }
}
