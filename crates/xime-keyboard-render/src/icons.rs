//! 内置矢量图标（13 个 `IconId`，24×24 设计空间；`docs/scene-ir.md` §3）。
//!
//! 形状为近似矢量（真机 drawable 对齐在阶段 5 parity 核对）；主题图片资源
//! 可经 `Fill::Image` 覆盖背景，图标暂不支持资源替换。

use tiny_skia::PathBuilder;
use xime_keyboard_core::IconId;

/// 圆逼近系数（4 段 cubic）。
const K: f32 = 0.5523;

/// 圆（CW/CCW 由 `ccw` 控制，用于 even-odd/winding 环）。
fn circle(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32, ccw: bool) {
    if ccw {
        pb.move_to(cx, cy - r);
        pb.cubic_to(cx - K * r, cy - r, cx - r, cy - K * r, cx - r, cy);
        pb.cubic_to(cx - r, cy + K * r, cx - K * r, cy + r, cx, cy + r);
        pb.cubic_to(cx + K * r, cy + r, cx + r, cy + K * r, cx + r, cy);
        pb.cubic_to(cx + r, cy - K * r, cx + K * r, cy - r, cx, cy - r);
    } else {
        pb.move_to(cx, cy - r);
        pb.cubic_to(cx + K * r, cy - r, cx + r, cy - K * r, cx + r, cy);
        pb.cubic_to(cx + r, cy + K * r, cx + K * r, cy + r, cx, cy + r);
        pb.cubic_to(cx - K * r, cy + r, cx - r, cy + K * r, cx - r, cy);
        pb.cubic_to(cx - r, cy - K * r, cx - K * r, cy - r, cx, cy - r);
    }
    pb.close();
}

fn rect(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32) {
    pb.move_to(x, y);
    pb.line_to(x + w, y);
    pb.line_to(x + w, y + h);
    pb.line_to(x, y + h);
    pb.close();
}

fn round_rect(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let r = r.min(w / 2.0).min(h / 2.0);
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
}

/// 斜条（X 形的一臂）：中心线 a→b、宽 `t`。
fn bar(pb: &mut PathBuilder, ax: f32, ay: f32, bx: f32, by: f32, t: f32) {
    let dx = bx - ax;
    let dy = by - ay;
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let nx = -dy / len * t / 2.0;
    let ny = dx / len * t / 2.0;
    pb.move_to(ax + nx, ay + ny);
    pb.line_to(bx + nx, by + ny);
    pb.line_to(bx - nx, by - ny);
    pb.line_to(ax - nx, ay - ny);
    pb.close();
}

/// 图标路径（24×24 设计空间）。
pub fn icon_path(icon: IconId) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    match icon {
        IconId::Shift => {
            pb.move_to(12.0, 3.0);
            pb.line_to(21.0, 12.5);
            pb.line_to(16.0, 12.5);
            pb.line_to(16.0, 21.0);
            pb.line_to(8.0, 21.0);
            pb.line_to(8.0, 12.5);
            pb.line_to(3.0, 12.5);
            pb.close();
        }
        IconId::ShiftCaps => {
            pb.move_to(12.0, 2.0);
            pb.line_to(20.0, 10.5);
            pb.line_to(15.5, 10.5);
            pb.line_to(15.5, 17.0);
            pb.line_to(8.5, 17.0);
            pb.line_to(8.5, 10.5);
            pb.line_to(4.0, 10.5);
            pb.close();
            rect(&mut pb, 6.0, 19.5, 12.0, 2.0);
        }
        IconId::Delete => {
            // 键体（带回舌）
            pb.move_to(9.0, 5.0);
            pb.line_to(20.5, 5.0);
            pb.quad_to(22.0, 5.0, 22.0, 6.5);
            pb.line_to(22.0, 17.5);
            pb.quad_to(22.0, 19.0, 20.5, 19.0);
            pb.line_to(9.0, 19.0);
            pb.line_to(2.0, 12.0);
            pb.close();
            // X 挖空（even-odd）
            bar(&mut pb, 13.0, 8.5, 19.0, 15.5, 1.8);
            bar(&mut pb, 19.0, 8.5, 13.0, 15.5, 1.8);
        }
        IconId::Enter => {
            pb.move_to(20.0, 4.0);
            pb.line_to(20.0, 10.0);
            pb.quad_to(20.0, 13.0, 17.0, 13.0);
            pb.line_to(9.5, 13.0);
            pb.line_to(9.5, 17.0);
            pb.line_to(3.5, 12.0);
            pb.line_to(9.5, 7.0);
            pb.line_to(9.5, 11.0);
            pb.line_to(14.5, 11.0);
            pb.quad_to(15.5, 11.0, 15.5, 10.0);
            pb.line_to(15.5, 4.0);
            pb.close();
        }
        IconId::Space => {
            rect(&mut pb, 3.0, 14.0, 18.0, 2.5);
            rect(&mut pb, 3.0, 10.5, 2.0, 3.5);
            rect(&mut pb, 19.0, 10.5, 2.0, 3.5);
        }
        IconId::Earth => {
            circle(&mut pb, 12.0, 12.0, 9.5, false); // 外圆 CW
            circle(&mut pb, 12.0, 12.0, 8.0, true); // 内圆 CCW → 环
                                                    // 赤道 + 子午线（CW 实心）
            rect(&mut pb, 3.5, 11.2, 17.0, 1.6);
            rect(&mut pb, 11.2, 3.5, 1.6, 17.0);
        }
        IconId::Symbol => {
            round_rect(&mut pb, 4.0, 4.0, 7.0, 7.0, 1.5);
            round_rect(&mut pb, 13.0, 4.0, 7.0, 7.0, 1.5);
            round_rect(&mut pb, 4.0, 13.0, 7.0, 7.0, 1.5);
            round_rect(&mut pb, 13.0, 13.0, 7.0, 7.0, 1.5);
        }
        IconId::Emoji => {
            circle(&mut pb, 12.0, 12.0, 9.5, false);
            circle(&mut pb, 12.0, 12.0, 8.0, true);
            circle(&mut pb, 8.8, 9.8, 1.3, false);
            circle(&mut pb, 15.2, 9.8, 1.3, false);
            // 微笑弧带
            pb.move_to(7.5, 13.5);
            pb.quad_to(12.0, 18.5, 16.5, 13.5);
            pb.quad_to(12.0, 16.3, 7.5, 13.5);
            pb.close();
        }
        IconId::Voice => {
            round_rect(&mut pb, 9.8, 2.5, 4.4, 10.0, 2.2);
            // 支架弧带
            pb.move_to(6.8, 10.5);
            pb.quad_to(6.8, 16.5, 12.0, 16.5);
            pb.quad_to(17.2, 16.5, 17.2, 10.5);
            pb.line_to(15.4, 10.5);
            pb.quad_to(15.4, 14.8, 12.0, 14.8);
            pb.quad_to(8.6, 14.8, 8.6, 10.5);
            pb.close();
            rect(&mut pb, 11.2, 16.5, 1.6, 3.0);
            rect(&mut pb, 8.0, 19.5, 8.0, 1.8);
        }
        IconId::CursorLeft => {
            rect(&mut pb, 4.0, 5.0, 2.0, 14.0);
            pb.move_to(19.0, 5.0);
            pb.line_to(9.0, 12.0);
            pb.line_to(19.0, 19.0);
            pb.close();
        }
        IconId::CursorRight => {
            rect(&mut pb, 18.0, 5.0, 2.0, 14.0);
            pb.move_to(5.0, 5.0);
            pb.line_to(15.0, 12.0);
            pb.line_to(5.0, 19.0);
            pb.close();
        }
        IconId::Back => {
            pb.move_to(14.5, 4.0);
            pb.line_to(7.0, 12.0);
            pb.line_to(14.5, 20.0);
            pb.line_to(17.2, 17.3);
            pb.line_to(12.4, 12.0);
            pb.line_to(17.2, 6.7);
            pb.close();
        }
        IconId::OpenSymbols => {
            // "?123" 列表意象：三条递减横条
            rect(&mut pb, 4.0, 5.0, 16.0, 3.0);
            rect(&mut pb, 4.0, 10.5, 11.0, 3.0);
            rect(&mut pb, 4.0, 16.0, 6.0, 3.0);
        }
    }
    pb.finish()
}

/// 需要 even-odd 填充的图标（挖空）。
pub fn uses_even_odd(icon: IconId) -> bool {
    matches!(icon, IconId::Delete | IconId::Earth | IconId::Emoji)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_icons_have_paths() {
        for icon in [
            IconId::Shift,
            IconId::ShiftCaps,
            IconId::Delete,
            IconId::Enter,
            IconId::Space,
            IconId::Earth,
            IconId::Symbol,
            IconId::Emoji,
            IconId::Voice,
            IconId::CursorLeft,
            IconId::CursorRight,
            IconId::Back,
            IconId::OpenSymbols,
        ] {
            assert!(icon_path(icon).is_some(), "{icon:?}");
        }
    }
}
