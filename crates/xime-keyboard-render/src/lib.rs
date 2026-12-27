//! 共享渲染器（计划 §3.2「共享渲染器」、`docs/preview-pipeline.md`）：
//! `KeyboardScene`（+ 可选 `InteractionFrame` overlay）→ RGBA 位图。
//!
//! 所有端（GPUI / Web / CLI / 测试）显示同一套像素：
//! - 图元：圆角矩形（纯色/线性渐变/图片）、文本（cosmic-text + SwashCache）、
//!   内置矢量图标、气泡、overlay、Group transform、Clip、硬边阴影、rim 高光边、
//!   box blur（背景/阴影模糊近似）。
//! - 逻辑 dp → 设备像素：`context.scale`；PNG 黄金管线 `XIMECGEN_BLESS=1`。
//! - SVG 不参与预览/基线（`docs/scene-ir.md` §8 约定）。
//! - 合成：tiny-skia 0.11 无 `Pixmap::draw`，premultiplied source-over 手工合成。

pub mod blur;
pub mod cache;
pub mod icons;
pub mod nine_patch;
pub mod render_cache;
pub mod svg;
pub mod text;

pub use render_cache::{RenderCache, RevisionGate};

pub use blur::box_blur;
pub use cache::ImageCache;
pub use text::{FontStore, TextParams};

/// 图片类型 re-export（宿主 CLI/GPUI 免直依赖 image 版本）。
pub use image::RgbaImage;

use cosmic_text::{Attrs, Buffer, Color as CtColor, Metrics, Shaping, SwashCache};
use text::{ShapeCache, ShapeKey, ShapedGlyph, ShapedRun};
use tiny_skia::{FillRule, IntRect, IntSize, Paint, PathBuilder, Pixmap, Transform as SkTransform};
use xime_keyboard_core::{
    Fill, GradientStop, IconId, IconNode, ImageFit, ImageNode, InteractionFrame, KeyboardScene,
    KeycapNode, Node, Rect, RoundedRectNode, ShadowParams, TextAlign, TextNode, TextVAlign,
};

use nine_patch::draw_nine_patch;

/// 气泡配色（宿主从 `KeyboardPalette` 提取；缺省特殊键近似）。
#[derive(Debug, Clone, PartialEq)]
pub struct BubbleColors {
    /// 气泡底色（specialKeyLight/Dark 原色）。
    pub bg: u32,
    /// 气泡文字色。
    pub text: u32,
    /// 选中项背景。
    pub selected_bg: u32,
    /// 选中项文字色。
    pub selected_text: u32,
}

impl Default for BubbleColors {
    fn default() -> Self {
        Self {
            bg: 0xFF8F_73E2,
            text: 0xFF_FF_FF,
            selected_bg: 0x33_FF_FF,
            selected_text: 0xFF_FF_FF,
        }
    }
}

/// 渲染环境：字体 + 字形缓存 + shaping 缓存 + 图片缓存 + 气泡配色。
pub struct RenderEnv {
    pub fonts: FontStore,
    pub swash: SwashCache,
    /// 文本 shaping 缓存（键 = 文本 + 排版参数 + 字体纪元）。
    pub shaping: ShapeCache,
    pub images: ImageCache,
    pub bubble: BubbleColors,
}

impl Default for RenderEnv {
    fn default() -> Self {
        Self {
            fonts: FontStore::new(),
            swash: SwashCache::new(),
            shaping: ShapeCache::default(),
            images: ImageCache::new(),
            bubble: BubbleColors::default(),
        }
    }
}

impl RenderEnv {
    /// 字形缓存上限清理（LRU 近似；超出即整清，宿主可自控）。
    pub fn evict_glyphs_if_over(&mut self, limit: usize) {
        if self.swash.image_cache.len() > limit {
            self.swash.image_cache.clear();
        }
    }
}

/// dp → 像素（取整）。
fn dp_px(dp: f32, scale: f32) -> u32 {
    (dp * scale).round().max(0.0) as u32
}

/// 0xRRGGBB / 0xAARRGGBB → (r, g, b, a)（高字节 0 视为不透明）。
fn color_bytes(c: u32) -> (u8, u8, u8, u8) {
    let a_hi = ((c >> 24) & 0xFF) as u8;
    let a = if a_hi == 0 { 255 } else { a_hi };
    (
        ((c >> 16) & 0xFF) as u8,
        ((c >> 8) & 0xFF) as u8,
        (c & 0xFF) as u8,
        a,
    )
}

/// 颜色整体乘以透明度（保留 alpha 编码约定：opacity > 0 时 alpha 至少 1）。
fn with_opacity(c: u32, opacity: f32) -> u32 {
    if opacity >= 1.0 {
        return c;
    }
    let (r, g, b, a) = color_bytes(c);
    let a = ((a as f32 * opacity.clamp(0.0, 1.0)).round() as u32).clamp(1, 255);
    (a << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

/// premultiplied source-over 合成（tiny-skia 0.11 无 `Pixmap::draw`）。
pub(crate) fn composite(dst: &mut Pixmap, src: &Pixmap, x: i32, y: i32) {
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let (sw, sh) = (src.width(), src.height());
    let sd = src.data();
    let dd = dst.data_mut();
    for sy in 0..sh as i32 {
        let dy = y + sy;
        if dy < 0 || dy >= dh {
            continue;
        }
        for sx in 0..sw as i32 {
            let dx = x + sx;
            if dx < 0 || dx >= dw {
                continue;
            }
            let si = (sy as usize * sw as usize + sx as usize) * 4;
            let a = sd[si + 3];
            if a == 0 {
                continue;
            }
            let di = (dy as usize * dw as usize + dx as usize) * 4;
            if a == 255 {
                dd[di..di + 4].copy_from_slice(&sd[si..si + 4]);
            } else {
                let ia = (255 - a) as u32;
                for c in 0..4 {
                    dd[di + c] = (sd[si + c] as u32 + dd[di + c] as u32 * ia / 255) as u8;
                }
            }
        }
    }
}

/// 渲染器：pixmap + env + 累计 dp 变换（px = (dp × s + o) × scale）。
struct R<'e> {
    pixmap: Pixmap,
    env: &'e mut RenderEnv,
    scale: f32,
    s: f32,
    ox: f32,
    oy: f32,
}

impl<'e> R<'e> {
    /// dp x → px（含 ox）。
    fn px_x(&self, v: f32) -> f32 {
        (v * self.s + self.ox) * self.scale
    }

    /// dp y → px（含 oy）。
    fn px_y(&self, v: f32) -> f32 {
        (v * self.s + self.oy) * self.scale
    }

    fn rect_px(&self, r: &Rect) -> tiny_skia::Rect {
        let x = self.px_x(r.x);
        let y = self.px_y(r.y);
        let w = r.w * self.s * self.scale;
        let h = r.h * self.s * self.scale;
        tiny_skia::Rect::from_xywh(x, y, w, h)
            .unwrap_or_else(|| tiny_skia::Rect::from_ltrb(0.0, 0.0, 0.0, 0.0).expect("zero rect"))
    }

    fn render_nodes(&mut self, nodes: &[Node]) {
        for n in nodes {
            self.render_node(n);
        }
    }

    fn render_node(&mut self, node: &Node) {
        match node {
            Node::Group(g) => {
                let (s0, o0, p0) = (self.s, self.ox, self.oy);
                if let Some(t) = g.transform {
                    self.s *= t.scale;
                    self.ox = self.ox * t.scale + t.offset_x;
                    self.oy = self.oy * t.scale + t.offset_y;
                }
                self.render_nodes(&g.children);
                (self.s, self.ox, self.oy) = (s0, o0, p0);
            }
            Node::Clip(c) => self.render_clip(&c.rect, &c.content),
            Node::RoundedRect(rr) => self.render_round_rect(rr),
            Node::Keycap(k) => self.render_keycap(k),
            Node::Text(t) => self.render_text(t),
            Node::Icon(i) => self.render_icon_node(i),
            Node::Image(img) => self.render_image_node(img),
            Node::Bubble(b) => self.render_bubble(b),
            Node::Overlay(o) => self.render_nodes(&o.content),
        }
    }

    /// Clip：临时 pixmap 渲染内容再合成（swap 技巧避开双重借用）。
    fn render_clip(&mut self, rect: &Rect, content: &[Node]) {
        let r = self.rect_px(rect);
        let (w, h) = (r.width().round() as u32, r.height().round() as u32);
        if w == 0 || h == 0 {
            return;
        }
        let mut canvas = match Pixmap::new(w, h) {
            Some(p) => p,
            None => return,
        };
        let (ox0, oy0) = (self.ox, self.oy);
        std::mem::swap(&mut self.pixmap, &mut canvas);
        // 子坐标：rect 左上角 → (0,0)
        self.ox = -rect.x * self.s;
        self.oy = -rect.y * self.s;
        self.render_nodes(content);
        self.ox = ox0;
        self.oy = oy0;
        std::mem::swap(&mut self.pixmap, &mut canvas);
        composite(
            &mut self.pixmap,
            &canvas,
            r.left().round() as i32,
            r.top().round() as i32,
        );
    }

    /// 圆角矩形（阴影 → 填充 → 模糊 → rim）。
    fn render_round_rect(&mut self, rr: &RoundedRectNode) {
        let r = self.rect_px(&rr.rect);
        if r.width() <= 0.0 || r.height() <= 0.0 {
            return;
        }
        let radii = [
            rr.radii[0] * self.s * self.scale,
            rr.radii[1] * self.s * self.scale,
            rr.radii[2] * self.s * self.scale,
            rr.radii[3] * self.s * self.scale,
        ];

        // 硬边阴影：同尺寸圆角矩形下移 elevation（crisp 色，不模糊）
        if let Some(sh) = &rr.shadow {
            self.draw_shadow_rect(r, sh);
        }

        // 键帽填充（纯色 / 渐变遮罩 / 图片）
        let opacity = rr.opacity.clamp(0.0, 1.0);
        match &rr.fill {
            Fill::Color(c) => {
                if let Some(path) =
                    rounded_rect_path(r.left(), r.top(), r.width(), r.height(), &radii)
                {
                    let (cr, cg, cb, ca) = color_bytes(*c);
                    let a = ((ca as f32) * opacity).round() as u8;
                    let mut paint = Paint::default();
                    paint.set_color_rgba8(cr, cg, cb, a);
                    self.pixmap.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        SkTransform::identity(),
                        None,
                    );
                }
            }
            Fill::Gradient { stops, angle } => {
                self.fill_gradient(r, &radii, stops, *angle, opacity);
            }
            Fill::Image { src, fit, tint } => {
                self.fill_image(r, &radii, src, *fit, opacity, *tint);
            }
        }

        // 背景 blur_radius（box blur 近似）
        if let Some(blur) = rr.blur_radius {
            let radius = blur * self.scale;
            if radius >= 1.0 {
                let (w, h) = (r.width().round() as u32, r.height().round() as u32);
                if w > 0 && h > 0 {
                    let x0 = r.left().round() as i32;
                    let y0 = r.top().round() as i32;
                    if let Some(ir) = IntRect::from_ltrb(x0, y0, x0 + w as i32, y0 + h as i32) {
                        if let Some(mut patch) = self.pixmap.clone_rect(ir) {
                            box_blur(&mut patch, radius);
                            composite(&mut self.pixmap, &patch, x0, y0);
                        }
                    }
                }
            }
        }

        // rim 高光边（0.85dp；顶白 0.40×s / 底白 0.17×s 近似，玻璃态由宿主置值）
        if let Some(rim) = rr.rim {
            if rim > 0.0 {
                self.draw_rim(r, rim);
            }
        }
    }

    /// 硬边阴影：同尺寸圆角矩形下移 elevation（crisp 色，不模糊）。
    fn draw_shadow_rect(&mut self, r: tiny_skia::Rect, sh: &ShadowParams) {
        let elev = sh.elevation * self.scale;
        let sr = tiny_skia::Rect::from_ltrb(r.left(), r.top() + elev, r.right(), r.bottom() + elev);
        if let Some(sr) = sr {
            let shape_r = sh.shape_radius * self.scale;
            if let Some(path) =
                rounded_rect_path(sr.left(), sr.top(), sr.width(), sr.height(), &[shape_r; 4])
            {
                let (cr, cg, cb, ca) = color_bytes(sh.color);
                let a = ((ca as f32) * sh.alpha).round().clamp(0.0, 255.0) as u8;
                let mut paint = Paint::default();
                paint.set_color_rgba8(cr, cg, cb, a);
                self.pixmap.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    SkTransform::identity(),
                    None,
                );
            }
        }
    }

    /// rim 高光边（0.85dp；上下同色近似取顶值主导；阶段 5 精细化）。
    fn draw_rim(&mut self, r: tiny_skia::Rect, rim: f32) {
        let t = (0.85_f32 * self.scale).max(1.0);
        let mut pb = PathBuilder::new();
        let top_a = (0.40 * rim * 255.0).round() as u8;
        let add_bar = |pb: &mut PathBuilder, y: f32| {
            pb.move_to(r.left(), y);
            pb.line_to(r.right(), y);
            pb.line_to(r.right(), y + t);
            pb.line_to(r.left(), y + t);
            pb.close();
        };
        add_bar(&mut pb, r.top());
        add_bar(&mut pb, r.bottom() - t);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color_rgba8(255, 255, 255, top_a);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                SkTransform::identity(),
                None,
            );
        }
    }

    /// 键帽单元（Q-37）：轮廓阴影（蒙版九宫格）+ 填充区纯色底 + 九宫格图片；
    /// 缺图回退纯色键帽。对照 Xime `keyFaceBackground` + `keyCapShadowModifier`。
    fn render_keycap(&mut self, k: &KeycapNode) {
        let r = self.rect_px(&k.rect);
        if r.width() <= 0.0 || r.height() <= 0.0 {
            return;
        }
        let radii = [
            k.radii[0] * self.s * self.scale,
            k.radii[1] * self.s * self.scale,
            k.radii[2] * self.s * self.scale,
            k.radii[3] * self.s * self.scale,
        ];
        let src = k.image.clone();
        let Some(decoded) = self.env.images.get_key_bg(&src) else {
            // 缺图 → 纯色键帽兜底
            if let Some(sh) = &k.shadow {
                self.draw_shadow_rect(r, sh);
            }
            if let Some(path) = rounded_rect_path(r.left(), r.top(), r.width(), r.height(), &radii)
            {
                let (cr, cg, cb, ca) = color_bytes(k.base);
                let mut paint = Paint::default();
                paint.set_color_rgba8(cr, cg, cb, ca);
                self.pixmap.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    SkTransform::identity(),
                    None,
                );
            }
            if let Some(rim) = k.rim {
                if rim > 0.0 {
                    self.draw_rim(r, rim);
                }
            }
            return;
        };
        let (x0, y0) = (r.left().round() as i32, r.top().round() as i32);
        let (dw, dh) = (r.width().round() as i32, r.height().round() as i32);
        // 阴影：键帽轮廓蒙版九宫格（下移 elevation）；无蒙版 → 矩形
        if let Some(sh) = &k.shadow {
            let elev = (sh.elevation * self.scale).round() as i32;
            let (cr, cg, cb, ca) = color_bytes(sh.color);
            let sa = ((ca as f32) * sh.alpha).round().clamp(0.0, 255.0) as u8;
            match decoded.shadow_mask.as_deref() {
                Some(mask) => draw_nine_patch(
                    &mut self.pixmap,
                    &decoded.pix,
                    &decoded.nine,
                    Some(mask),
                    x0,
                    y0 + elev,
                    dw,
                    dh,
                    Some(([cr, cg, cb], sa)),
                ),
                None => self.draw_shadow_rect(r, sh),
            }
        }
        // 纯色底：填充区蒙版 tint（避免溢出切角），无蒙版整键面
        let (br, bgc, bb, ba) = color_bytes(k.base);
        match decoded.fill_mask.as_deref() {
            Some(mask) => draw_nine_patch(
                &mut self.pixmap,
                &decoded.pix,
                &decoded.nine,
                Some(mask),
                x0,
                y0,
                dw,
                dh,
                Some(([br, bgc, bb], ba)),
            ),
            None => {
                if let Some(rect) = tiny_skia::Rect::from_ltrb(
                    x0 as f32,
                    y0 as f32,
                    (x0 + dw) as f32,
                    (y0 + dh) as f32,
                ) {
                    let mut paint = Paint::default();
                    paint.set_color_rgba8(br, bgc, bb, ba);
                    self.pixmap
                        .fill_rect(rect, &paint, SkTransform::identity(), None);
                }
            }
        }
        // 图片叠层（九宫格，最近邻）
        draw_nine_patch(
            &mut self.pixmap,
            &decoded.pix,
            &decoded.nine,
            None,
            x0,
            y0,
            dw,
            dh,
            None,
        );
        // rim 高光边
        if let Some(rim) = k.rim {
            if rim > 0.0 {
                self.draw_rim(r, rim);
            }
        }
    }

    /// 线性渐变（遮罩法：路径 alpha × 角度投影插值；0=左→右、90=下→上）。
    fn fill_gradient(
        &mut self,
        r: tiny_skia::Rect,
        radii: &[f32; 4],
        stops: &[GradientStop],
        angle: f32,
        opacity: f32,
    ) {
        if stops.len() < 2 {
            return;
        }
        let (w, h) = (r.width().round() as u32, r.height().round() as u32);
        if w == 0 || h == 0 {
            return;
        }
        let x0 = r.left().round() as i32;
        let y0 = r.top().round() as i32;

        let mut mask = match Pixmap::new(w, h) {
            Some(p) => p,
            None => return,
        };
        let path = match rounded_rect_path(0.0, 0.0, w as f32, h as f32, radii) {
            Some(p) => p,
            None => return,
        };
        let mut white = Paint::default();
        white.set_color_rgba8(255, 255, 255, 255);
        mask.fill_path(
            &path,
            &white,
            FillRule::Winding,
            SkTransform::identity(),
            None,
        );

        let rad = angle.to_radians();
        let dx = rad.cos();
        let dy = -rad.sin();
        let diag = (r.width() * dx.abs() + r.height() * dy.abs()).max(1.0);
        let cx = r.left() + r.width() / 2.0;
        let cy = r.top() + r.height() / 2.0;

        // 色标预解析（premultiplied 字节）
        let pre: Vec<(f32, [u8; 4])> = stops
            .iter()
            .map(|s| {
                let (cr, cg, cb, ca) = color_bytes(s.color);
                let a = (ca as f32) * opacity;
                (
                    s.position.clamp(0.0, 1.0),
                    [
                        (cr as f32 * a / 255.0) as u8,
                        (cg as f32 * a / 255.0) as u8,
                        (cb as f32 * a / 255.0) as u8,
                        a.round() as u8,
                    ],
                )
            })
            .collect();

        let data = mask.data_mut();
        for py in 0..h as i32 {
            for px in 0..w as i32 {
                let idx = (py as usize * w as usize + px as usize) * 4;
                let a = data[idx + 3];
                if a == 0 {
                    continue;
                }
                let gx = x0 + px;
                let gy = y0 + py;
                let t = ((gx as f32 - cx) * dx + (gy as f32 - cy) * dy) / diag + 0.5;
                let t = t.clamp(0.0, 1.0);
                let (c0, c1) = match pre.windows(2).position(|w2| t <= w2[1].0) {
                    Some(i) => (pre[i], pre[i + 1]),
                    None => (*pre.last().unwrap(), *pre.last().unwrap()),
                };
                let span = (c1.0 - c0.0).max(1e-6);
                let f = ((t - c0.0) / span).clamp(0.0, 1.0);
                for ch in 0..4 {
                    data[idx + ch] =
                        (c1.1[ch] as f32 * f + c0.1[ch] as f32 * (1.0 - f)).round() as u8;
                }
            }
        }
        composite(&mut self.pixmap, &mask, x0, y0);
    }

    /// 图片填充（fit 缩放 + 圆角遮罩裁剪；`tint` = 单色 tint，
    /// `ColorFilter.tint` 同语义：RGB ← tint 色、A ← 原 alpha × tint alpha）。
    fn fill_image(
        &mut self,
        r: tiny_skia::Rect,
        radii: &[f32; 4],
        src: &str,
        fit: ImageFit,
        opacity: f32,
        tint: Option<u32>,
    ) {
        let Some(img) = self.env.images.get(src).cloned() else {
            return; // 缺图：布局层兜底色
        };
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        if iw <= 0.0 || ih <= 0.0 {
            return;
        }
        let (dw, dh) = (r.width(), r.height());
        let (sw, sh) = match fit {
            ImageFit::Cover => {
                let s = (dw / iw).max(dh / ih);
                (iw * s, ih * s)
            }
            ImageFit::None => (iw, ih),
            ImageFit::Contain => {
                let s = (dw / iw).min(dh / ih);
                (iw * s, ih * s)
            }
            ImageFit::Fill => (dw, dh),
            ImageFit::FitWidth => {
                let s = dw / iw;
                (dw, ih * s)
            }
            ImageFit::FitHeight => {
                let s = dh / ih;
                (iw * s, dh)
            }
        };
        let dx = r.left() + (dw - sw) / 2.0;
        let dy = r.top() + (dh - sh) / 2.0;
        let (w, h) = (dw.round() as u32, dh.round() as u32);
        if w == 0 || h == 0 {
            return;
        }
        let x0 = r.left().round() as i32;
        let y0 = r.top().round() as i32;

        let mut tmp = match Pixmap::new(w, h) {
            Some(p) => p,
            None => return,
        };
        let (sw_px, sh_px) = (sw.round().max(1.0) as u32, sh.round().max(1.0) as u32);
        let scaled =
            image::imageops::resize(&img, sw_px, sh_px, image::imageops::FilterType::Triangle);
        // 单色 tint：预乘输出（composite 约定，同 render_icon_image）。
        let scaled = match tint {
            Some(t) => {
                let (tr, tg, tb, ta) = color_bytes(t);
                let ta = ta as f32 / 255.0;
                let mut out = vec![0u8; scaled.as_raw().len()];
                for (p, o) in scaled.pixels().zip(out.chunks_mut(4)) {
                    let a = p[3] as f32 * ta;
                    o[0] = (tr as f32 * a / 255.0).round() as u8;
                    o[1] = (tg as f32 * a / 255.0).round() as u8;
                    o[2] = (tb as f32 * a / 255.0).round() as u8;
                    o[3] = a.round() as u8;
                }
                image::RgbaImage::from_raw(scaled.width(), scaled.height(), out)
                    .expect("tint buffer size")
            }
            None => scaled,
        };
        if let Some(pm) = Pixmap::from_vec(
            scaled.into_raw(),
            IntSize::from_wh(sw_px, sh_px).expect("icon size"),
        ) {
            composite(
                &mut tmp,
                &pm,
                (dx - r.left()).round() as i32,
                (dy - r.top()).round() as i32,
            );
        }
        // 圆角遮罩
        if let Some(path) = rounded_rect_path(0.0, 0.0, w as f32, h as f32, radii) {
            let mut mask = Pixmap::new(w, h).expect("mask");
            let mut white = Paint::default();
            white.set_color_rgba8(255, 255, 255, 255);
            mask.fill_path(
                &path,
                &white,
                FillRule::Winding,
                SkTransform::identity(),
                None,
            );
            let data = tmp.data_mut();
            let md = mask.data();
            for i in 0..data.len() / 4 {
                let a = (data[i * 4 + 3] as u32 * md[i * 4 + 3] as u32) / 255;
                data[i * 4 + 3] = (a as f32 * opacity) as u8;
            }
        }
        composite(&mut self.pixmap, &tmp, x0, y0);
    }

    /// 图标节点：自定义 src（Q-35 `keys.<id>.icon`）优先，缺图回退内置矢量。
    fn render_icon_node(&mut self, i: &IconNode) {
        if let Some(src) = &i.src {
            if let Some(img) = self.env.images.get(src).cloned() {
                self.render_icon_image(&img, &i.rect, i.color);
                return;
            }
        }
        self.render_icon(i.icon, &i.rect, i.color);
    }

    /// 自定义图标位图：contain 居中，单色随 `color` 着色（app IconKeyButton
    /// `tint = iconColor` 同规则）；空格宽幅插画走 `Node::Image` Fill。
    fn render_icon_image(&mut self, img: &RgbaImage, rect: &Rect, color: u32) {
        let r = self.rect_px(rect);
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        if iw <= 0.0 || ih <= 0.0 || r.width() <= 0.0 || r.height() <= 0.0 {
            return;
        }
        let s = r.width().min(r.height()) / iw.max(ih);
        let (sw, sh) = (iw * s, ih * s);
        let x0 = (r.left() + (r.width() - sw) / 2.0).round() as i32;
        let y0 = (r.top() + (r.height() - sh) / 2.0).round() as i32;
        let (dw, dh) = (sw.round().max(1.0) as u32, sh.round().max(1.0) as u32);
        let scaled = image::imageops::resize(img, dw, dh, image::imageops::FilterType::Triangle);
        // 单色 tint + premultiply（composite 约定）
        let (cr, cg, cb, _) = color_bytes(color);
        let mut out = vec![0u8; (dw as usize) * (dh as usize) * 4];
        for (p, o) in scaled.pixels().zip(out.chunks_mut(4)) {
            let a = p[3];
            o[0] = (cr as u32 * a as u32 / 255) as u8;
            o[1] = (cg as u32 * a as u32 / 255) as u8;
            o[2] = (cb as u32 * a as u32 / 255) as u8;
            o[3] = a;
        }
        let Some(size) = IntSize::from_wh(dw, dh) else {
            return;
        };
        if let Some(pm) = Pixmap::from_vec(out, size) {
            composite(&mut self.pixmap, &pm, x0, y0);
        }
    }

    /// 图标（24×24 设计空间等比缩放居中）。
    fn render_icon(&mut self, icon: IconId, rect: &Rect, color: u32) {
        let Some(path) = icons::icon_path(icon) else {
            return;
        };
        // 24×24 设计视口整格缩放（Xime iconSize 同规则：24dp 视口缩到 rect，
        // 字形内边距保留——按 bounds 撑满会把 ⌃/小箭头拉伸放大）
        let k = rect.w.min(rect.h) / 24.0 * self.s * self.scale;
        let cx = self.px_x(rect.x + rect.w / 2.0);
        let cy = self.px_y(rect.y + rect.h / 2.0);
        let tx = cx - 12.0 * k;
        let ty = cy - 12.0 * k;
        // p' = k·p + t
        let m = SkTransform::from_row(k, 0.0, 0.0, k, tx, ty);
        let (cr, cg, cb, ca) = color_bytes(color);
        let mut paint = Paint::default();
        paint.set_color_rgba8(cr, cg, cb, ca);
        // nonzero 绕向挖空（Material 数据与浏览器 SVG 同规则）
        self.pixmap
            .fill_path(&path, &paint, FillRule::Winding, m, None);
    }

    /// 独立图片节点。
    fn render_image_node(&mut self, img: &ImageNode) {
        let r = self.rect_px(&img.rect);
        let opacity = img.overlay_alpha.unwrap_or(1.0).clamp(0.0, 1.0);
        self.fill_image(r, &[0.0; 4], &img.src, img.fit, opacity, None);
    }

    /// 文本整形 + 字形合成（SwashCache 复用）。
    fn render_text(&mut self, t: &TextNode) {
        let size_px = t.font_size * self.s * self.scale;
        if size_px < 1.0 {
            return;
        }
        // 无字体 → 跳过整形（cosmic-text 空库 panic 防护；命中图/无字体宿主契约）
        if self.env.fonts.is_empty() {
            return;
        }
        let line_h = size_px * text::LINE_HEIGHT_FACTOR;
        let w = (t.rect.w * self.s * self.scale).max(1.0);
        let h = (t.rect.h * self.s * self.scale).max(line_h);
        // 文本原点整数对齐（shaping 缓存原点无关 blit 的前提；px 网格确定性）
        let x0 = self.px_x(t.rect.x).round();
        let y0 = self.px_y(t.rect.y).round();

        let align = match t.align {
            TextAlign::Left => cosmic_text::Align::Left,
            TextAlign::Center => cosmic_text::Align::Center,
            TextAlign::Right => cosmic_text::Align::Right,
        };
        let wrap = t.ellipsize || t.max_lines > 1;

        // 整形（shaping 缓存命中跳过 harfrust；miss 时整形并提取相对字形）
        let key = ShapeKey {
            text: t.text.clone(),
            family: t.font_family.clone(),
            size_px: size_px.round() as u32,
            bold: t.bold,
            align: match t.align {
                TextAlign::Left => 0,
                TextAlign::Center => 1,
                TextAlign::Right => 2,
            },
            wrap,
            ellipsize: t.ellipsize,
            max_lines: t.max_lines.min(255) as u8,
            w_px: w.round() as u32,
            h_px: h.round() as u32,
            v_align: match t.vertical {
                TextVAlign::Top => 0,
                TextVAlign::Center => 1,
                TextVAlign::Bottom => 2,
            },
        };
        let epoch = self.env.fonts.epoch();
        let runs: Vec<ShapedRun> = match self.env.shaping.get(&key, epoch) {
            Some(v) => v.clone(),
            None => {
                // 路径形字体值（`fonts/X.ttf`）反查载入登记的族名
                let family = self.env.fonts.family_for(t.font_family.as_deref());
                let fs = self.env.fonts.system_mut();
                let mut buffer = Buffer::new(fs, Metrics::new(size_px, line_h));
                buffer.set_size(Some(w), Some(h));
                buffer.set_wrap(if wrap {
                    cosmic_text::Wrap::Glyph
                } else {
                    cosmic_text::Wrap::None
                });
                if t.ellipsize {
                    buffer.set_ellipsize(cosmic_text::Ellipsize::End(
                        cosmic_text::EllipsizeHeightLimit::Lines(t.max_lines.max(1) as usize),
                    ));
                }
                let attrs = Attrs::new()
                    .family(family)
                    .weight(cosmic_text::Weight(if t.bold { 700 } else { 400 }));
                buffer.set_text(&t.text, &attrs, Shaping::Advanced, Some(align));
                buffer.shape_until_scroll(fs, false);

                // 纵向锚点（total_h 由行数决定，两路一致）
                let total_h: f32 = buffer.layout_runs().count().max(1) as f32 * line_h;
                let y_off = match t.vertical {
                    TextVAlign::Top => 0.0,
                    TextVAlign::Center => ((h - total_h) / 2.0).max(0.0),
                    TextVAlign::Bottom => (h - total_h).max(0.0),
                };

                // 相对原点 (0, y_off) 提取：CacheKey 子像素 binning 保证
                // 整数平移不换 key，blit 时叠加 (x0, y0) 即可
                let mut runs = Vec::new();
                for run in buffer.layout_runs() {
                    let mut glyphs = Vec::new();
                    for glyph in run.glyphs {
                        let pg = glyph.physical((0.0, y_off + run.line_y), 1.0);
                        glyphs.push(ShapedGlyph {
                            cache_key: pg.cache_key,
                            x: pg.x,
                            y: pg.y,
                        });
                    }
                    runs.push(ShapedRun { glyphs });
                }
                self.env.shaping.insert(key, runs.clone());
                runs
            }
        };

        let (cr, cg, cb, ca) = color_bytes(t.color);
        let base =
            CtColor(((ca as u32) << 24) | ((cr as u32) << 16) | ((cg as u32) << 8) | cb as u32);
        let base_rgb = [cr, cg, cb];
        // 不相交字段借用：fonts / swash / pixmap
        let cache = &mut self.env.swash;
        let pw = self.pixmap.width();
        let ph = self.pixmap.height();
        let fs2 = self.env.fonts.system_mut();
        for run in &runs {
            for g in &run.glyphs {
                let (bx, by) = (x0 as i32 + g.x, y0 as i32 + g.y);
                cache.with_pixels(fs2, g.cache_key, base, |gx, gy, c| {
                    let a = c.0 >> 24;
                    if a == 0 {
                        return;
                    }
                    let x = bx + gx;
                    let y = by + gy;
                    if x < 0 || y < 0 || x >= pw as i32 || y >= ph as i32 {
                        return;
                    }
                    let idx = (y as usize * pw as usize + x as usize) * 4;
                    let data = self.pixmap.data_mut();
                    let af = a as f32 / 255.0;
                    for ch in 0..3 {
                        data[idx + ch] = (base_rgb[ch] as f32 * af
                            + data[idx + ch] as f32 * (1.0 - af))
                            .round() as u8;
                    }
                    data[idx + 3] = (a + data[idx + 3] as u32 * (255 - a) / 255).min(255) as u8;
                });
            }
        }
    }

    /// 气泡（主体 + items 等分 + 选中高亮）；支持整体透明度（淡入动画）。
    fn render_bubble(&mut self, b: &xime_keyboard_core::BubbleNode) {
        let opacity = b.opacity.clamp(0.0, 1.0);
        if opacity <= 0.0 {
            return;
        }
        let r = self.rect_px(&b.rect);
        let radii = [8.0 * self.scale; 4];
        // 气泡投影（4dp 近似：下移 + 半透明黑底；真实模糊在阶段 5 精细化）
        let shadow_dy = 2.0 * self.scale;
        if let Some(sr) =
            tiny_skia::Rect::from_xywh(r.left(), r.top() + shadow_dy, r.width(), r.height())
        {
            if let Some(path) =
                rounded_rect_path(sr.left(), sr.top(), sr.width(), sr.height(), &radii)
            {
                let mut paint = Paint::default();
                paint.set_color_rgba8(0, 0, 0, (56.0 * opacity).round() as u8);
                self.pixmap.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    SkTransform::identity(),
                    None,
                );
            }
        }
        if let Some(path) = rounded_rect_path(r.left(), r.top(), r.width(), r.height(), &radii) {
            let (cr, cg, cb, ca) = color_bytes(self.env.bubble.bg);
            let ca = (ca as f32 * opacity).round() as u8;
            let mut paint = Paint::default();
            paint.set_color_rgba8(cr, cg, cb, ca);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                SkTransform::identity(),
                None,
            );
        }
        let n = b.items.len().max(1);
        let iw = b.rect.w / n as f32;
        for (i, item) in b.items.iter().enumerate() {
            let selected = b.selected == Some(i);
            let ir = Rect {
                x: b.rect.x + i as f32 * iw,
                y: b.rect.y,
                w: iw,
                h: b.rect.h,
            };
            if selected {
                let sr = self.rect_px(&ir);
                if let Some(path) = rounded_rect_path(
                    sr.left(),
                    sr.top(),
                    sr.width(),
                    sr.height(),
                    &[6.0 * self.scale; 4],
                ) {
                    let (cr, cg, cb, ca) = color_bytes(self.env.bubble.selected_bg);
                    let ca = (ca as f32 * opacity).round() as u8;
                    let mut paint = Paint::default();
                    paint.set_color_rgba8(cr, cg, cb, ca);
                    self.pixmap.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        SkTransform::identity(),
                        None,
                    );
                }
            }
            let color = if selected {
                self.env.bubble.selected_text
            } else {
                self.env.bubble.text
            };
            let color = with_opacity(color, opacity);
            let size = if selected { 20.0 } else { 16.0 };
            let icon_pad = if item.icon.is_some() { size * 1.4 } else { 0.0 };
            if let Some(icon) = item.icon {
                let isz = size * 1.15;
                let ir_icon = Rect {
                    x: ir.x + (ir.w - icon_pad) / 2.0 - isz / 2.0,
                    y: ir.y + (ir.h - isz) / 2.0,
                    w: isz,
                    h: isz,
                };
                self.render_icon(icon, &ir_icon, with_opacity(color, opacity));
            }
            self.render_text(&TextNode {
                text: item.label.clone(),
                rect: Rect {
                    x: ir.x + icon_pad / 2.0,
                    y: ir.y,
                    w: ir.w - icon_pad,
                    h: ir.h,
                },
                font_family: None,
                font_size: size,
                bold: selected,
                color,
                align: TextAlign::Center,
                vertical: TextVAlign::Center,
                max_lines: 1,
                ellipsize: true,
            });
        }
    }
}

/// 圆角矩形路径（每角独立，自动夹取）。
fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radii: &[f32; 4]) -> Option<tiny_skia::Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = [
        radii[0].min(w / 2.0).min(h / 2.0).max(0.0),
        radii[1].min(w / 2.0).min(h / 2.0).max(0.0),
        radii[2].min(w / 2.0).min(h / 2.0).max(0.0),
        radii[3].min(w / 2.0).min(h / 2.0).max(0.0),
    ];
    let mut pb = PathBuilder::new();
    pb.move_to(x + r[0], y);
    pb.line_to(x + w - r[1], y);
    if r[1] > 0.0 {
        pb.quad_to(x + w, y, x + w, y + r[1]);
    } else {
        pb.line_to(x + w, y);
    }
    pb.line_to(x + w, y + h - r[2]);
    if r[2] > 0.0 {
        pb.quad_to(x + w, y + h, x + w - r[2], y + h);
    } else {
        pb.line_to(x + w, y + h);
    }
    pb.line_to(x + r[3], y + h);
    if r[3] > 0.0 {
        pb.quad_to(x, y + h, x, y + h - r[3]);
    } else {
        pb.line_to(x, y + h);
    }
    pb.line_to(x, y + r[0]);
    if r[0] > 0.0 {
        pb.quad_to(x, y, x + r[0], y);
    } else {
        pb.line_to(x, y);
    }
    pb.close();
    pb.finish()
}

pub(crate) fn scene_size(scene: &KeyboardScene) -> (u32, u32) {
    let scale = scene.context.scale;
    (
        dp_px(scene.context.width_dp, scale).max(1),
        dp_px(scene.context.height_dp, scale).max(1),
    )
}

/// 一组节点 → 独立透明画布位图（层缓存 / overlay 分层；`RenderCache` 用）。
pub(crate) fn raster_nodes(
    nodes: &[Node],
    w: u32,
    h: u32,
    scale: f32,
    env: &mut RenderEnv,
) -> RgbaImage {
    let pixmap = Pixmap::new(w, h).expect("pixmap");
    let mut r = R {
        pixmap,
        env,
        scale,
        s: 1.0,
        ox: 0.0,
        oy: 0.0,
    };
    r.render_nodes(nodes);
    let (w, h) = (r.pixmap.width(), r.pixmap.height());
    RgbaImage::from_raw(w, h, r.pixmap.data().to_vec()).expect("dimensions match")
}

/// 场景 → RGBA（无环境：无字体文本落空、图片缺省）。
pub fn render_scene(scene: &KeyboardScene) -> RgbaImage {
    let mut env = RenderEnv::default();
    render_scene_with(scene, None, &mut env)
}

/// 场景（+ 交互帧 overlay）→ RGBA。
pub fn render_scene_with(
    scene: &KeyboardScene,
    frame: Option<&InteractionFrame>,
    env: &mut RenderEnv,
) -> RgbaImage {
    let (w, h) = scene_size(scene);
    let pixmap = Pixmap::new(w, h).expect("pixmap");
    let scale = scene.context.scale;
    let mut r = R {
        pixmap,
        env,
        scale,
        s: 1.0,
        ox: 0.0,
        oy: 0.0,
    };
    r.render_nodes(&scene.layers.background);
    r.render_nodes(&scene.layers.candidate_bar);
    r.render_nodes(&scene.layers.keys);
    r.render_nodes(&scene.layers.overlays);
    if let Some(frame) = frame {
        r.render_nodes(&frame.overlays);
    }
    let w = r.pixmap.width();
    let h = r.pixmap.height();
    let data = r.pixmap.data().to_vec();
    drop(r);
    env.evict_glyphs_if_over(4096);
    RgbaImage::from_raw(w, h, data).expect("dimensions match")
}

/// 交互帧 overlay → 独立 RGBA 位图（透明底、与场景同尺寸）。
///
/// 组件把它合成在基础帧之上：交互中只重绘 overlay 位图（少量圆角矩形/气泡），
/// 不重栅格化整个场景——60fps 按压/气泡动画的像素来源仍是共享渲染器。
pub fn render_overlay(
    scene: &KeyboardScene,
    frame: &InteractionFrame,
    env: &mut RenderEnv,
) -> RgbaImage {
    render_overlay_nodes(scene, &frame.overlays, env)
}

/// 任意 overlay 节点集 → 透明底位图（组件合成的 Active 高亮/动画缩放图元用）。
pub fn render_overlay_nodes(
    scene: &KeyboardScene,
    nodes: &[Node],
    env: &mut RenderEnv,
) -> RgbaImage {
    let (w, h) = scene_size(scene);
    let pixmap = Pixmap::new(w, h).expect("pixmap");
    let scale = scene.context.scale;
    let mut r = R {
        pixmap,
        env,
        scale,
        s: 1.0,
        ox: 0.0,
        oy: 0.0,
    };
    r.render_nodes(nodes);
    let w = r.pixmap.width();
    let h = r.pixmap.height();
    RgbaImage::from_raw(w, h, r.pixmap.data().to_vec()).expect("dimensions match")
}

/// 节点集 dp 包围盒（只用于 overlay 脏区裁剪；忽略阴影/模糊外扩）。
pub fn nodes_bounds_dp(nodes: &[Node]) -> Option<Rect> {
    fn add(out: &mut Option<Rect>, r: &Rect) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        *out = Some(match *out {
            None => *r,
            Some(b) => {
                let x0 = b.x.min(r.x);
                let y0 = b.y.min(r.y);
                let x1 = (b.x + b.w).max(r.x + r.w);
                let y1 = (b.y + b.h).max(r.y + r.h);
                Rect {
                    x: x0,
                    y: y0,
                    w: x1 - x0,
                    h: y1 - y0,
                }
            }
        });
    }
    fn walk(n: &Node, out: &mut Option<Rect>) {
        match n {
            Node::Group(g) => {
                let (ox, oy, s) = g
                    .transform
                    .map(|t| (t.offset_x, t.offset_y, t.scale))
                    .unwrap_or((0.0, 0.0, 1.0));
                let mut inner = None;
                for c in &g.children {
                    walk(c, &mut inner);
                }
                if let Some(r) = inner {
                    add(
                        out,
                        &Rect {
                            x: r.x * s + ox,
                            y: r.y * s + oy,
                            w: r.w * s,
                            h: r.h * s,
                        },
                    );
                }
            }
            Node::Clip(c) => {
                let mut inner = None;
                for n in &c.content {
                    walk(n, &mut inner);
                }
                if let Some(r) = inner {
                    let x0 = r.x.max(c.rect.x);
                    let y0 = r.y.max(c.rect.y);
                    let x1 = (r.x + r.w).min(c.rect.x + c.rect.w);
                    let y1 = (r.y + r.h).min(c.rect.y + c.rect.h);
                    add(
                        out,
                        &Rect {
                            x: x0,
                            y: y0,
                            w: (x1 - x0).max(0.0),
                            h: (y1 - y0).max(0.0),
                        },
                    );
                }
            }
            Node::RoundedRect(r) => add(out, &r.rect),
            Node::Keycap(k) => add(out, &k.rect),
            Node::Text(t) => add(out, &t.rect),
            Node::Icon(i) => add(out, &i.rect),
            Node::Image(i) => add(out, &i.rect),
            Node::Bubble(b) => add(out, &b.rect),
            Node::Overlay(o) => {
                for n in &o.content {
                    walk(n, out);
                }
            }
        }
    }
    let mut out = None;
    for n in nodes {
        walk(n, &mut out);
    }
    out
}

/// 脏区裁剪的 overlay 渲染：只栅格化节点包围盒区域，返回（位图, 场景像素原点）。
/// 与全幅 `render_overlay_nodes` 像素一致；无内容或越界返回 None。
pub fn render_overlay_region(
    scene: &KeyboardScene,
    nodes: &[Node],
    env: &mut RenderEnv,
) -> Option<(RgbaImage, (u32, u32))> {
    let bounds = nodes_bounds_dp(nodes)?;
    let (full_w, full_h) = scene_size(scene);
    let scale = scene.context.scale;
    if scale <= 0.0 {
        return None;
    }
    let x0 = (bounds.x * scale).floor().max(0.0) as u32;
    let y0 = (bounds.y * scale).floor().max(0.0) as u32;
    let x1 = ((bounds.x + bounds.w) * scale)
        .ceil()
        .clamp(0.0, full_w as f32) as u32;
    let y1 = ((bounds.y + bounds.h) * scale)
        .ceil()
        .clamp(0.0, full_h as f32) as u32;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (w, h) = (x1 - x0, y1 - y0);
    let pixmap = Pixmap::new(w, h)?;
    let mut r = R {
        pixmap,
        env,
        scale,
        s: 1.0,
        ox: -(x0 as f32) / scale,
        oy: -(y0 as f32) / scale,
    };
    r.render_nodes(nodes);
    let img = RgbaImage::from_raw(w, h, r.pixmap.data().to_vec())?;
    Some((img, (x0, y0)))
}

/// 命中图（调试/自动化）：每键黄金角色相编码。
pub fn render_hitmap(scene: &KeyboardScene) -> RgbaImage {
    let (w, h) = scene_size(scene);
    let pixmap = Pixmap::new(w, h).expect("pixmap");
    let scale = scene.context.scale;
    let mut env = RenderEnv::default();
    let mut r = R {
        pixmap,
        env: &mut env,
        scale,
        s: 1.0,
        ox: 0.0,
        oy: 0.0,
    };
    for (i, key) in scene.keys.iter().enumerate() {
        let hue = (i as f32 * 137.508) % 360.0;
        let (cr, cg, cb) = hsv_rgb(hue, 0.85, 0.95);
        let rect = r.rect_px(&key.hit_rect);
        if let Some(path) = rounded_rect_path(
            rect.left(),
            rect.top(),
            rect.width(),
            rect.height(),
            &[6.0 * scale; 4],
        ) {
            let mut paint = Paint::default();
            paint.set_color_rgba8(cr, cg, cb, 235);
            r.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                SkTransform::identity(),
                None,
            );
        }
    }
    let w = r.pixmap.width();
    let h = r.pixmap.height();
    RgbaImage::from_raw(w, h, r.pixmap.data().to_vec()).expect("dimensions match")
}

fn hsv_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (rr, gg, bb) = match h / 60.0 {
        0.0..1.0 => (c, x, 0.0),
        1.0..2.0 => (x, c, 0.0),
        2.0..3.0 => (0.0, c, x),
        3.0..4.0 => (0.0, x, c),
        4.0..5.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((rr + m) * 255.0).round() as u8,
        ((gg + m) * 255.0).round() as u8,
        ((bb + m) * 255.0).round() as u8,
    )
}

/// PNG 编码（黄金管线）。
pub fn png_bytes(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("png encode");
    out
}

/// 场景 → PNG 字节。
pub fn render_scene_png(scene: &KeyboardScene) -> Vec<u8> {
    png_bytes(&render_scene(scene))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use xime_keyboard_core::{GroupNode, KeyMeta, PreviewContext, Transform};

    fn scene_with(rect: Rect, color: u32) -> KeyboardScene {
        let mut scene = KeyboardScene::new(PreviewContext::default());
        scene
            .layers
            .background
            .push(Node::RoundedRect(RoundedRectNode {
                rect,
                radii: [0.0; 4],
                fill: Fill::Color(color),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            }));
        scene
    }

    #[test]
    fn renders_solid_rect() {
        let scene = scene_with(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            0xFF0000,
        );
        let img = render_scene(&scene);
        assert_eq!(img.width(), 1080);
        assert_eq!(img.height(), 1920);
        let px = img.get_pixel(15, 15);
        assert_eq!(*px, Rgba([255, 0, 0, 255]));
        assert_eq!(img.get_pixel(500, 15)[3], 0);
    }

    #[test]
    fn gradient_rect() {
        let mut scene = scene_with(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 20.0,
                h: 20.0,
            },
            0,
        );
        scene.layers.background[0] = Node::RoundedRect(RoundedRectNode {
            rect: Rect {
                x: 0.0,
                y: 0.0,
                w: 20.0,
                h: 20.0,
            },
            radii: [0.0; 4],
            fill: Fill::Gradient {
                stops: vec![
                    GradientStop {
                        position: 0.0,
                        color: 0xFF00_0000,
                    },
                    GradientStop {
                        position: 1.0,
                        color: 0xFF_FFFF,
                    },
                ],
                angle: 0.0,
            },
            opacity: 1.0,
            shadow: None,
            rim: None,
            blur_radius: None,
        });
        let img = render_scene(&scene);
        let left = img.get_pixel(5, 15);
        let right = img.get_pixel(55, 15);
        assert!(
            right[0] as i32 - left[0] as i32 > 100,
            "渐变未展开 {left:?} {right:?}"
        );
    }

    #[test]
    fn group_transform_offset() {
        let mut scene = KeyboardScene::new(PreviewContext::default());
        scene.layers.background.push(Node::Group(GroupNode {
            children: vec![Node::RoundedRect(RoundedRectNode {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
                radii: [0.0; 4],
                fill: Fill::Color(0xFF00_FF00),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            })],
            transform: Some(Transform {
                offset_x: 100.0,
                offset_y: 50.0,
                scale: 1.0,
            }),
        }));
        let img = render_scene(&scene);
        // 偏移后 (100,50)dp = (300,150)px
        assert_eq!(img.get_pixel(305, 155)[1], 255);
        assert_eq!(img.get_pixel(15, 15)[1], 0);
    }

    #[test]
    fn hitmap_covers_keys() {
        let mut scene = KeyboardScene::new(PreviewContext::default());
        scene.keys.push(KeyMeta {
            key_id: "a".into(),
            section: "s".into(),
            hit_rect: Rect {
                x: 0.0,
                y: 0.0,
                w: 30.0,
                h: 40.0,
            },
            gesture_regions: vec![],
            config_pointer: None,
        });
        let img = render_hitmap(&scene);
        assert_eq!(img.get_pixel(15, 15)[3], 235);
    }
}
