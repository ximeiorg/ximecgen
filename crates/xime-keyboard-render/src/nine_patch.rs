//! 键帽背景图九宫格（Q-37，对照 Xime `KeyBackground.kt`）。
//!
//! 解码链：资源位图 → 引导线解析（`.9.png` 上边黑线 = 横向拉伸区、左边 = 纵向）→
//! 填充区蒙版（内容区边缘 BFS 扩散，alpha < 64 为可扩散；未到达的内部区 = 键帽内部；
//! 内部 < 5% 视为无封闭边框 → 空蒙版回退整铺）+ 阴影蒙版（填充 ∪ alpha ≥ 8）→
//! 3×3 九宫格 blit（固定角 1:1 最近邻，避免像素风发糊）。

use image::RgbaImage;
use tiny_skia::Pixmap;

/// 填充区扩散屏障：alpha 低于此值视为「可扩散」（Xime KEY_FILL_ALPHA_BARRIER）。
const FILL_ALPHA_BARRIER: u8 = 64;
/// 内部区占比下限：低于 5% 视为无封闭边框（Xime KEY_FILL_MIN_RATIO）。
const FILL_MIN_RATIO: f64 = 0.05;
/// 阴影蒙版门槛：alpha ≥ 8 计入轮廓（Xime buildKeyMasks silhouette）。
const SHADOW_ALPHA_MIN: u8 = 8;

/// 九宫格切片（坐标相对去掉 1px 引导边后的内容区）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NinePatchInfo {
    /// 1 = `.9.png` 引导边；0 = 普通图片整体拉伸。
    pub border: i32,
    pub content_w: i32,
    pub content_h: i32,
    pub left: i32,
    pub stretch_w: i32,
    pub right: i32,
    pub top: i32,
    pub stretch_h: i32,
    pub bottom: i32,
}

impl NinePatchInfo {
    /// 无引导边：整图（内容区）拉伸。
    fn whole(w: i32, h: i32) -> Self {
        Self {
            border: 0,
            content_w: w,
            content_h: h,
            left: 0,
            stretch_w: w,
            right: 0,
            top: 0,
            stretch_h: h,
            bottom: 0,
        }
    }
}

/// 引导像素：纯黑 `#FF000000`（alpha 255 且 RGB 全 0）。
fn is_guide_pixel(data: &[u8], w: i32, x: i32, y: i32) -> bool {
    let i = ((y * w + x) as usize) * 4;
    data[i + 3] == 0xFF && data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 0
}

/// 解析九宫格引导线（对照 `parseNinePatchInfo`）。
pub fn parse_nine_patch(data: &[u8], w: i32, h: i32, is_nine: bool) -> NinePatchInfo {
    if !is_nine || w <= 2 || h <= 2 {
        return NinePatchInfo::whole(w, h);
    }
    let content_w = w - 2;
    let content_h = h - 2;
    let mut x_first = -1i32;
    let mut x_last = -1i32;
    for x in 1..w - 1 {
        if is_guide_pixel(data, w, x, 0) {
            if x_first < 0 {
                x_first = x;
            }
            x_last = x;
        }
    }
    let mut y_first = -1i32;
    let mut y_last = -1i32;
    for y in 1..h - 1 {
        if is_guide_pixel(data, w, 0, y) {
            if y_first < 0 {
                y_first = y;
            }
            y_last = y;
        }
    }
    let stretch_x = if x_first >= 0 { x_first - 1 } else { 0 };
    let stretch_w_raw = if x_first >= 0 {
        (x_last - x_first + 1).min(content_w - stretch_x)
    } else {
        content_w
    };
    let stretch_y = if y_first >= 0 { y_first - 1 } else { 0 };
    let stretch_h_raw = if y_first >= 0 {
        (y_last - y_first + 1).min(content_h - stretch_y)
    } else {
        content_h
    };
    NinePatchInfo {
        border: 1,
        content_w,
        content_h,
        left: stretch_x,
        stretch_w: stretch_w_raw.max(1),
        right: (content_w - stretch_x - stretch_w_raw).max(0),
        top: stretch_y,
        stretch_h: stretch_h_raw.max(1),
        bottom: (content_h - stretch_y - stretch_h_raw).max(0),
    }
}

/// 已解码的键帽背景图。
#[derive(Debug, Clone)]
pub struct DecodedKeyBg {
    /// premultiplied 位图（含引导边）。
    pub pix: Pixmap,
    pub nine: NinePatchInfo,
    /// 边框内部填充区蒙版（RGBA 网格 0/255，与 pix 同尺寸）；None = 无封闭边框。
    pub fill_mask: Option<Vec<u8>>,
    /// 键帽完整轮廓蒙版（fill ∪ alpha ≥ 8）。
    pub shadow_mask: Option<Vec<u8>>,
}

/// 计算填充区蒙版（对照 `computeKeyFillMask`）：None = 空蒙版/无封闭边框。
fn compute_fill_mask(w: i32, h: i32, data: &[u8], border: i32) -> Option<Vec<u8>> {
    let inset = border.clamp(0, w.min(h) - 1);
    let (left, right) = (inset, w - 1 - inset);
    let (top, bottom) = (inset, h - 1 - inset);
    if right <= left || bottom <= top {
        return None;
    }
    let alpha_at = |x: i32, y: i32| data[((y * w + x) as usize) * 4 + 3];
    let fillable = |x: i32, y: i32| alpha_at(x, y) < FILL_ALPHA_BARRIER;
    // 边缘种子 BFS（4 邻域，限制在内容矩形内）
    let mut reachable = vec![false; (w * h) as usize];
    let mut queue: Vec<(i32, i32)> = Vec::with_capacity(64);
    let push = |x: i32, y: i32, reachable: &mut Vec<bool>, queue: &mut Vec<(i32, i32)>| {
        let idx = (y * w + x) as usize;
        if !reachable[idx] && fillable(x, y) {
            reachable[idx] = true;
            queue.push((x, y));
        }
    };
    for x in left..=right {
        push(x, top, &mut reachable, &mut queue);
        push(x, bottom, &mut reachable, &mut queue);
    }
    for y in top..=bottom {
        push(left, y, &mut reachable, &mut queue);
        push(right, y, &mut reachable, &mut queue);
    }
    let mut head = 0;
    while head < queue.len() {
        let (x, y) = queue[head];
        head += 1;
        if x > left {
            push(x - 1, y, &mut reachable, &mut queue);
        }
        if x < right {
            push(x + 1, y, &mut reachable, &mut queue);
        }
        if y > top {
            push(x, y - 1, &mut reachable, &mut queue);
        }
        if y < bottom {
            push(x, y + 1, &mut reachable, &mut queue);
        }
    }
    // 未到达的可扩散像素 = 内部区
    let mut mask = vec![0u8; (w * h * 4) as usize];
    let mut interior = 0i64;
    for y in top..=bottom {
        for x in left..=right {
            let idx = (y * w + x) as usize;
            if !reachable[idx] && fillable(x, y) {
                let i = idx * 4;
                mask[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                interior += 1;
            }
        }
    }
    let total = ((right - left + 1) * (bottom - top + 1)) as f64;
    if (interior as f64) < total * FILL_MIN_RATIO {
        return None;
    }
    Some(mask)
}

/// 解码键帽背景图（对照 `decodeKeyBackgroundImage` + `buildKeyMasks`）。
///
/// `img` 为 straight-alpha 位图；`is_nine` 按扩展名 `.9.png` 判定。
pub fn decode_key_bg(img: &RgbaImage, is_nine: bool) -> Option<DecodedKeyBg> {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if w <= 0 || h <= 0 {
        return None;
    }
    // straight → premultiplied（composite 约定）
    let mut straight = img.clone();
    for px in straight.pixels_mut() {
        let a = px[3] as u32;
        if a != 255 {
            px[0] = (px[0] as u32 * a / 255) as u8;
            px[1] = (px[1] as u32 * a / 255) as u8;
            px[2] = (px[2] as u32 * a / 255) as u8;
        }
    }
    let data = straight.into_raw();
    let nine = parse_nine_patch(&data, w, h, is_nine);
    let pix = Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w as u32, h as u32)?)?;
    // 蒙版基于 alpha 判定（premultiply 只改 rgb 不改 alpha，等价 Xime getPixels）
    let fill = compute_fill_mask(w, h, pix.data(), nine.border);
    let (fill_mask, shadow_mask) = match fill {
        None => (None, None),
        Some(fill) => {
            let mut shadow = vec![0u8; (w * h * 4) as usize];
            for p in 0..(w * h) as usize {
                let i = p * 4;
                let in_fill = fill[i + 3] > 0;
                if in_fill || pix.data()[i + 3] >= SHADOW_ALPHA_MIN {
                    shadow[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
            (Some(fill), Some(shadow))
        }
    };
    Some(DecodedKeyBg {
        pix,
        nine,
        fill_mask,
        shadow_mask,
    })
}

/// 目标尺寸切分 [固定起点, 可拉伸中段, 固定终点]（对照 `splitAxis`；过小按比例压缩）。
pub fn split_axis(total: i32, start: i32, end: i32) -> [i32; 3] {
    if total <= 0 {
        return [0, 0, 0];
    }
    let fixed = start + end;
    if fixed <= 0 {
        return [0, total, 0];
    }
    if total >= fixed {
        return [start, total - fixed, end];
    }
    let scale = total as f32 / fixed as f32;
    let a = (start as f32 * scale).round() as i32;
    let a = a.clamp(0, total);
    let c = (end as f32 * scale).round() as i32;
    let c = c.clamp(0, total - a);
    [a, total - a - c, c]
}

/// 最近邻裁剪缩放（RGBA 网格；premultiplied 数据安全——最近邻无混色）。
#[allow(clippy::too_many_arguments)]
fn crop_resize(
    data: &[u8],
    sw: i32,
    sh: i32,
    sx: i32,
    sy: i32,
    cw: i32,
    ch: i32,
    dw: i32,
    dh: i32,
) -> Vec<u8> {
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        let syi = (sy + (y * ch) / dh).clamp(0, sh - 1);
        for x in 0..dw {
            let sxi = (sx + (x * cw) / dw).clamp(0, sw - 1);
            let si = ((syi * sw + sxi) as usize) * 4;
            let di = ((y * dw + x) as usize) * 4;
            out[di..di + 4].copy_from_slice(&data[si..si + 4]);
        }
    }
    out
}

/// 蒙版网格 → tinted premultiplied RGBA（rgb = 颜色，alpha = 蒙版 × tint_alpha）。
#[allow(clippy::too_many_arguments)]
fn tint_mask(
    grid: &[u8],
    gw: i32,
    gh: i32,
    sx: i32,
    sy: i32,
    cw: i32,
    ch: i32,
    dw: i32,
    dh: i32,
    tint: [u8; 3],
    tint_alpha: u8,
) -> Vec<u8> {
    let cells = crop_resize(grid, gw, gh, sx, sy, cw, ch, dw, dh);
    let mut out = Vec::with_capacity(cells.len());
    for p in cells.chunks(4) {
        let a = (p[3] as u32 * tint_alpha as u32) / 255;
        out.push((tint[0] as u32 * a / 255) as u8);
        out.push((tint[1] as u32 * a / 255) as u8);
        out.push((tint[2] as u32 * a / 255) as u8);
        out.push(a as u8);
    }
    out
}

/// 九宫格 blit 到目标 pixmap（对照 `drawNinePatch`；最近邻）。
///
/// - `tint = None`：图片原样（pix 已 premultiplied）；
/// - `tint = Some((rgb, alpha))`：按蒙版/图片 alpha 着色（fill 底、阴影、按压遮罩）。
#[allow(clippy::too_many_arguments)]
pub fn draw_nine_patch(
    dst: &mut Pixmap,
    pix: &Pixmap,
    nine: &NinePatchInfo,
    mask: Option<&[u8]>,
    x0: i32,
    y0: i32,
    dw: i32,
    dh: i32,
    tint: Option<([u8; 3], u8)>,
) {
    if dw <= 0 || dh <= 0 || nine.content_w <= 0 || nine.content_h <= 0 {
        return;
    }
    let dst_xs = split_axis(dw, nine.left, nine.right);
    let dst_ys = split_axis(dh, nine.top, nine.bottom);
    let src_x_starts = [
        nine.border,
        nine.border + nine.left,
        nine.border + nine.left + nine.stretch_w,
    ];
    let src_x_widths = [nine.left, nine.stretch_w, nine.right];
    let src_y_starts = [
        nine.border,
        nine.border + nine.top,
        nine.border + nine.top + nine.stretch_h,
    ];
    let src_y_heights = [nine.top, nine.stretch_h, nine.bottom];
    // 蒙版与 pix 同尺寸（解码期保证）
    let (pw, ph) = (pix.width() as i32, pix.height() as i32);
    let mut dy = y0;
    for row in 0..3 {
        let dst_h = dst_ys[row];
        let src_h = src_y_heights[row];
        let mut dx = x0;
        for col in 0..3 {
            let dst_w = dst_xs[col];
            let src_w = src_x_widths[col];
            if dst_w > 0 && src_h > 0 && src_w > 0 {
                let sx = src_x_starts[col];
                let sy = src_y_starts[row];
                let bytes = match mask {
                    Some(grid) => tint_mask(
                        grid,
                        pw,
                        ph,
                        sx,
                        sy,
                        src_w,
                        src_h,
                        dst_w,
                        dst_h,
                        tint.map(|(c, _)| c).unwrap_or([0, 0, 0]),
                        tint.map(|(_, a)| a).unwrap_or(255),
                    ),
                    None => {
                        let cells =
                            crop_resize(pix.data(), pw, ph, sx, sy, src_w, src_h, dst_w, dst_h);
                        match tint {
                            Some((c, a)) => {
                                let mut out = Vec::with_capacity(cells.len());
                                for p in cells.chunks(4) {
                                    let pa = (p[3] as u32 * a as u32) / 255;
                                    out.push((c[0] as u32 * pa / 255) as u8);
                                    out.push((c[1] as u32 * pa / 255) as u8);
                                    out.push((c[2] as u32 * pa / 255) as u8);
                                    out.push(pa as u8);
                                }
                                out
                            }
                            None => cells,
                        }
                    }
                };
                if let (Some(size), true) = (
                    tiny_skia::IntSize::from_wh(dst_w as u32, dst_h as u32),
                    !bytes.is_empty(),
                ) {
                    if let Some(pm) = Pixmap::from_vec(bytes, size) {
                        crate::composite(dst, &pm, dx, dy);
                    }
                }
            }
            dx += dst_w;
        }
        dy += dst_h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 6×6 合成 .9.png：上边引导线 x∈[2,4]、左边 y∈[2,3]；中心透明、边框黑。
    fn synth_nine_patch() -> (Vec<u8>, i32, i32) {
        let (w, h) = (6i32, 6i32);
        let mut data = vec![0u8; (w * h * 4) as usize];
        let mut set = |x: i32, y: i32, r: u8, g: u8, b: u8, a: u8| {
            let i = ((y * w + x) as usize) * 4;
            data[i] = r;
            data[i + 1] = g;
            data[i + 2] = b;
            data[i + 3] = a;
        };
        // 边框（内容区外圈）白色不透明
        for x in 0..w {
            set(x, 0, 255, 255, 255, 255); // 引导行先铺白，再画黑线
            set(x, h - 1, 255, 255, 255, 255);
        }
        for y in 0..h {
            set(0, y, 255, 255, 255, 255);
            set(w - 1, y, 255, 255, 255, 255);
        }
        // 上边引导线 x∈[2,4]（内容坐标 1..3）
        for x in 2..=4 {
            set(x, 0, 0, 0, 0, 255);
        }
        // 左边引导线 y∈[2,3]（内容坐标 1..2）
        for y in 2..=3 {
            set(0, y, 0, 0, 0, 255);
        }
        // 下边/右边引导位保持白（非线）
        (data, w, h)
    }

    #[test]
    fn parse_guides() {
        let (data, w, h) = synth_nine_patch();
        let nine = parse_nine_patch(&data, w, h, true);
        assert_eq!(nine.border, 1);
        assert_eq!(nine.content_w, 4);
        assert_eq!(nine.content_h, 4);
        // 上黑线 x∈[2,4]：stretchX = 1，stretchW = 3，right = 0
        assert_eq!((nine.left, nine.stretch_w, nine.right), (1, 3, 0));
        // 左黑线 y∈[2,3]：stretchY = 1，stretchH = 2，bottom = 1
        assert_eq!((nine.top, nine.stretch_h, nine.bottom), (1, 2, 1));
    }

    #[test]
    fn parse_plain_image() {
        let (data, w, h) = synth_nine_patch();
        let nine = parse_nine_patch(&data, w, h, false);
        assert_eq!(nine.border, 0);
        assert_eq!((nine.stretch_w, nine.stretch_h), (w, h));
    }

    #[test]
    fn fill_mask_detects_interior() {
        // 8×8：外圈不透明边框 + 内部透明 → 内部区被蒙版覆盖
        let (w, h) = (8i32, 8i32);
        let mut data = vec![0u8; (w * h * 4) as usize];
        for x in 0..w {
            for y in 0..h {
                let border = x == 0 || y == 0 || x == w - 1 || y == h - 1;
                let i = ((y * w + x) as usize) * 4;
                if border {
                    data[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
        let mask = compute_fill_mask(w, h, &data, 0).expect("内部区蒙版");
        assert_eq!(mask[(3 * 8 + 3) as usize * 4 + 3], 255);
        assert_eq!(mask[3], 0, "边框不扩散");
    }

    #[test]
    fn fill_mask_open_border_returns_none() {
        // 8×8：只有上边一条线（开放）→ 内部 < 5% 或全扩散 → None
        let (w, h) = (8i32, 8i32);
        let data = vec![0u8; (w * h * 4) as usize];
        assert!(compute_fill_mask(w, h, &data, 0).is_none(), "全透明全扩散");
    }

    #[test]
    fn split_axis_cases() {
        assert_eq!(split_axis(10, 3, 3), [3, 4, 3]);
        assert_eq!(split_axis(4, 3, 3), [2, 0, 2], "过小按比例压缩");
        assert_eq!(split_axis(10, 0, 0), [0, 10, 0]);
        assert_eq!(split_axis(0, 1, 1), [0, 0, 0]);
    }

    #[test]
    fn decode_and_blit() {
        // 9×9 .9.png：引导线在 0 行/列（上 x∈[1,7]、左 y∈[1,7] 黑线），
        // 红色边框环在内容区 [1..7] 内圈，(2..6)² 透明内部。
        let (w, h) = (9i32, 9i32);
        let mut img = image::RgbaImage::new(w as u32, h as u32);
        for x in 1..8 {
            img.put_pixel(x as u32, 0, image::Rgba([0, 0, 0, 255]));
            img.put_pixel(0, x as u32, image::Rgba([0, 0, 0, 255]));
        }
        for x in 1..8 {
            for y in 1..8 {
                if x == 1 || y == 1 || x == 7 || y == 7 {
                    img.put_pixel(x as u32, y as u32, image::Rgba([200, 30, 30, 255]));
                }
            }
        }
        let decoded = decode_key_bg(&img, true).expect("decode");
        assert_eq!(decoded.nine.border, 1);
        assert!(decoded.fill_mask.is_some(), "封闭边框 → 内部蒙版");
        assert!(decoded.shadow_mask.is_some());
        // blit 到 27×27 目标
        let mut dst = Pixmap::new(27, 27).unwrap();
        draw_nine_patch(
            &mut dst,
            &decoded.pix,
            &decoded.nine,
            None,
            0,
            0,
            27,
            27,
            None,
        );
        // 中心 = 透明（键帽中心）；边框环区域有红色
        let c = dst.data();
        assert_eq!(c[(13 * 27 + 13) * 4 + 3], 0, "中心透明");
        assert!(c[(2 * 27 + 2) * 4 + 3] > 0, "边框环区不透明");
    }
}
