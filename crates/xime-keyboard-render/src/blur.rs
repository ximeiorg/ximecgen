//! 可分离 box blur（高斯近似；键帽阴影/气泡投影/背景 `blur_radius`）。
//!
//! 对 premultiplied RGBA 逐通道滑窗；水平 + 垂直各一遍为一次，
//! 3 遍逼近高斯。半径 0 跳过。滑窗记账：窗口 `[x-r, x+r] ∩ [0, w)`，
//! 初值 x=0 → 进 `x+r+1`、出 `x-r`（越界不加减，count 同步）。

use tiny_skia::Pixmap;

/// 对整张 pixmap 做 box blur（半径 = 设备像素）。
pub fn box_blur(pixmap: &mut Pixmap, radius_px: f32) {
    let r = radius_px.round() as i32;
    if r < 1 {
        return;
    }
    for _ in 0..3 {
        blur_h(pixmap, r);
        blur_v(pixmap, r);
    }
}

fn blur_h(pixmap: &mut Pixmap, r: i32) {
    let (w, h) = (pixmap.width() as i32, pixmap.height() as i32);
    let src = pixmap.data().to_vec();
    let data = pixmap.data_mut();
    for row in 0..h {
        let base = row as usize * w as usize * 4;
        let mut acc = [0u64; 4];
        // 初始窗口 x=0 → [0, min(r, w-1)]
        let hi = (r).min(w - 1) as usize;
        for c in 0..4 {
            acc[c] = 0;
            for x in 0..=hi {
                acc[c] += src[base + x * 4 + c] as u64;
            }
        }
        let mut count = (hi + 1) as u64;
        for x in 0..w {
            let o = base + x as usize * 4;
            for c in 0..4 {
                data[o + c] = (acc[c] / count) as u8;
            }
            // 滑向 x+1：进 x+r+1，出 x-r
            let add = x + r + 1;
            let rm = x - r;
            if add < w {
                for c in 0..4 {
                    acc[c] += src[base + add as usize * 4 + c] as u64;
                }
                count += 1;
            }
            if rm >= 0 {
                for c in 0..4 {
                    acc[c] -= src[base + rm as usize * 4 + c] as u64;
                }
                count -= 1;
            }
        }
    }
}

fn blur_v(pixmap: &mut Pixmap, r: i32) {
    let (w, h) = (pixmap.width() as i32, pixmap.height() as i32);
    let src = pixmap.data().to_vec();
    let data = pixmap.data_mut();
    let stride = w as usize * 4;
    for col in 0..w {
        let coloff = col as usize * 4;
        let mut acc = [0u64; 4];
        let hi = (r).min(h - 1) as usize;
        for c in 0..4 {
            acc[c] = 0;
            for y in 0..=hi {
                acc[c] += src[y * stride + coloff + c] as u64;
            }
        }
        let mut count = (hi + 1) as u64;
        for y in 0..h {
            let o = y as usize * stride + coloff;
            for c in 0..4 {
                data[o + c] = (acc[c] / count) as u8;
            }
            let add = y + r + 1;
            let rm = y - r;
            if add < h {
                for c in 0..4 {
                    acc[c] += src[add as usize * stride + coloff + c] as u64;
                }
                count += 1;
            }
            if rm >= 0 {
                for c in 0..4 {
                    acc[c] -= src[rm as usize * stride + coloff + c] as u64;
                }
                count -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    fn alpha_at(pm: &Pixmap, x: u32, y: u32) -> u8 {
        pm.pixel(x, y).map(|c| c.red()).unwrap_or(0)
    }

    #[test]
    fn blur_spreads_and_preserves_size() {
        let mut pm = Pixmap::new(16, 16).unwrap();
        // 中心白块（6..10）×（6..10）
        for y in 6..10 {
            for x in 6..10 {
                let i = (y * 16 + x) * 4;
                pm.data_mut()[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let before = pm.data().to_vec();
        box_blur(&mut pm, 2.0);
        assert_eq!(pm.data().len(), before.len());
        // 扩散曲线中心对称（行 = 列），中心最亮
        for x in 0..16 {
            assert_eq!(alpha_at(&pm, x, 8), alpha_at(&pm, 8, x), "扩散不对称");
        }
        // 4px 块 × 3 遍 r=2：中心衰减到约 78，但必须显著高于远端
        let center = alpha_at(&pm, 8, 8);
        assert!(center > 50, "中心衰减过度: {center}");
        assert!(alpha_at(&pm, 0, 8) < center, "中心应最亮");
        // 紧邻块外有衰减 alpha（水平扩散）
        let out = alpha_at(&pm, 11, 8);
        assert!(out > 0 && out < 255, "水平扩散异常: {out}");
        // 更远处单调衰减
        assert!(alpha_at(&pm, 14, 8) <= out, "远处应不亮于近处");
    }

    #[test]
    fn zero_radius_noop() {
        let mut pm = Pixmap::new(4, 4).unwrap();
        let i = 5 * 4;
        pm.data_mut()[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
        let before = pm.data().to_vec();
        box_blur(&mut pm, 0.0);
        assert_eq!(pm.data(), before.as_slice());
    }

    #[test]
    fn uniform_stays_uniform() {
        let mut pm = Pixmap::new(8, 8).unwrap();
        for i in (0..8 * 8 * 4).step_by(4) {
            pm.data_mut()[i..i + 4].copy_from_slice(&[10, 20, 30, 40]);
        }
        box_blur(&mut pm, 3.0);
        for i in (0..8 * 8 * 4).step_by(4) {
            assert_eq!(
                &pm.data()[i..i + 4],
                &[10, 20, 30, 40],
                "均匀区被 blur 改变"
            );
        }
    }
}
