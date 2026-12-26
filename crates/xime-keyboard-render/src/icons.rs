//! 内置矢量图标（13 个 `IconId`，24×24 设计空间；`docs/scene-ir.md` §3）。
//!
//! 真源（Xime Compose `material-icons-core/extended` 同源）：`icons/*.svg` =
//! npm `@material-design-icons/svg` 0.14.15 filled 变体（Apache-2.0，LICENSE
//! 随目录；重新同步 = 从包复制）。`include_str!` 编译期嵌入、零运行时依赖
//! （WASM 友好）；`d` 属性走内置迷你解析器（M/L/H/V/C/S/Q/T/Z/A 及相对式，
//! 弧线按 SVG 规范 F.6 三次逼近）。
//!
//! 对位要点：shift OFF = keyboard_control_key（Xime `ShiftCapsKeyButton`
//! TwoTone 同源轮廓）、delete = backspace（X 挖空 nonzero）、earth = language、
//! symbol = keyboard_alt、emoji = emoji_emotions、back = arrow_back。

use tiny_skia::PathBuilder;
use xime_keyboard_core::IconId;

/// SVG 资源（`icons/*.svg`，@material-design-icons/svg 0.14.15 filled，
/// Apache-2.0，LICENSE 随目录）→ `d` 属性。
const SHIFT_SVG: &str = include_str!("icons/keyboard_control_key.svg");
const SHIFT_CAPS_SVG: &str = include_str!("icons/keyboard_capslock.svg");
const TAB_SVG: &str = include_str!("icons/keyboard_tab.svg");
const DELETE_SVG: &str = include_str!("icons/backspace.svg");
const ENTER_SVG: &str = include_str!("icons/keyboard_return.svg");
const SPACE_SVG: &str = include_str!("icons/space_bar.svg");
const EARTH_SVG: &str = include_str!("icons/language.svg");
const SYMBOL_SVG: &str = include_str!("icons/keyboard_alt.svg");
const EMOJI_SVG: &str = include_str!("icons/emoji_emotions.svg");
const VOICE_SVG: &str = include_str!("icons/mic.svg");
const CURSOR_LEFT_SVG: &str = include_str!("icons/keyboard_arrow_left.svg");
const CURSOR_RIGHT_SVG: &str = include_str!("icons/keyboard_arrow_right.svg");
const BACK_SVG: &str = include_str!("icons/arrow_back.svg");

/// 首个 `<path d="…">` 的 d 属性。
fn svg_d(svg: &str) -> Option<&str> {
    let start = svg.find("d=\"")? + 3;
    let end = svg[start..].find('"')? + start;
    Some(&svg[start..end])
}

/// 图标路径（24×24 设计空间）。
pub fn icon_path(icon: IconId) -> Option<tiny_skia::Path> {
    let svg = match icon {
        IconId::Shift => SHIFT_SVG,
        IconId::ShiftCaps => SHIFT_CAPS_SVG,
        IconId::Tab => TAB_SVG,
        IconId::Delete => DELETE_SVG,
        IconId::Enter => ENTER_SVG,
        IconId::Space => SPACE_SVG,
        IconId::Earth => EARTH_SVG,
        IconId::Symbol => SYMBOL_SVG,
        IconId::Emoji => EMOJI_SVG,
        IconId::Voice => VOICE_SVG,
        IconId::CursorLeft => CURSOR_LEFT_SVG,
        IconId::CursorRight => CURSOR_RIGHT_SVG,
        IconId::Back => BACK_SVG,
        // Xime open_symbols = PanelTextCell(icon "symbol") → KeyboardAlt
        IconId::OpenSymbols => SYMBOL_SVG,
    };
    let d = svg_d(svg)?;
    let mut pb = PathBuilder::new();
    svg_path(d, &mut pb);
    pb.finish()
}

/// 迷你 SVG path 解析（数据所需子集：M/m L/l H/h V/v C/c S/s Q/q T/t Z/z
/// A/a + 逗号/空白分隔；M 后隐式转 L；S/T 反射上一控制点）。
/// 弧线按 SVG F.6 端点→中心参数化，逐 ≤90° 段三次逼近。
fn svg_path(d: &str, pb: &mut PathBuilder) {
    let b = d.as_bytes();
    let mut i = 0usize;
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut last_c: Option<(f32, f32)> = None;
    let mut cmd = b'M';
    while i < b.len() {
        while i < b.len() && (b[i] == b' ' || b[i] == b',' || b[i] == b'\n' || b[i] == b'\t') {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let c = b[i];
        if c.is_ascii_alphabetic() {
            cmd = c;
            i += 1;
            // Z 无参数：后随空白/下一命令/行尾即生效
            let mut j = i;
            while j < b.len() && (b[j] == b' ' || b[j] == b',') {
                j += 1;
            }
            if (j >= b.len() || b[j].is_ascii_alphabetic()) && (cmd | 0x20) == b'z' {
                pb.close();
                (cx, cy) = (sx, sy);
            }
            continue;
        }
        let rel = cmd.is_ascii_lowercase();
        let n = |i: &mut usize, b: &[u8]| -> f32 {
            while *i < b.len()
                && (b[*i] == b' ' || b[*i] == b',' || b[*i] == b'\n' || b[*i] == b'\t')
            {
                *i += 1;
            }
            let start = *i;
            if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
                *i += 1;
            }
            // SVG 数字语法：最多一个小数点；`.68.06` 是 `.68` 和 `.06` 两数
            // （无分隔合法），第二个 `.` 必开新数字
            while *i < b.len() && b[*i].is_ascii_digit() {
                *i += 1;
            }
            if *i < b.len() && b[*i] == b'.' {
                *i += 1;
                while *i < b.len() && b[*i].is_ascii_digit() {
                    *i += 1;
                }
            }
            std::str::from_utf8(&b[start..*i])
                .unwrap_or("0")
                .parse()
                .unwrap_or(0.0)
        };
        // 弧线旗标：规范为单字符 0/1（无分隔，如 `0 0 0-1.38`）
        let flag = |i: &mut usize, b: &[u8]| -> bool {
            while *i < b.len()
                && (b[*i] == b' ' || b[*i] == b',' || b[*i] == b'\n' || b[*i] == b'\t')
            {
                *i += 1;
            }
            let one = *i < b.len() && b[*i] == b'1';
            if *i < b.len() && (b[*i] == b'0' || b[*i] == b'1') {
                *i += 1;
            }
            one
        };
        match cmd.to_ascii_uppercase() as char {
            'M' | 'L' => {
                let x0 = n(&mut i, b);
                let y0 = n(&mut i, b);
                let (x, y) = if rel { (cx + x0, cy + y0) } else { (x0, y0) };
                if cmd == b'M' || cmd == b'm' {
                    pb.move_to(x, y);
                    (sx, sy) = (x, y);
                    cmd = if rel { b'l' } else { b'L' };
                } else {
                    pb.line_to(x, y);
                }
                (cx, cy) = (x, y);
                last_c = None;
            }
            'H' => {
                let x0 = n(&mut i, b);
                let x = if rel { cx + x0 } else { x0 };
                pb.line_to(x, cy);
                cx = x;
                last_c = None;
            }
            'V' => {
                let y0 = n(&mut i, b);
                let y = if rel { cy + y0 } else { y0 };
                pb.line_to(cx, y);
                cy = y;
                last_c = None;
            }
            'C' => {
                let (x1, y1) = (n(&mut i, b), n(&mut i, b));
                let (x2, y2) = (n(&mut i, b), n(&mut i, b));
                let (x, y) = (n(&mut i, b), n(&mut i, b));
                let (x1, y1, x2, y2, x, y) = if rel {
                    (x1 + cx, y1 + cy, x2 + cx, y2 + cy, x + cx, y + cy)
                } else {
                    (x1, y1, x2, y2, x, y)
                };
                pb.cubic_to(x1, y1, x2, y2, x, y);
                last_c = Some((x2, y2));
                (cx, cy) = (x, y);
            }
            'S' => {
                let (x2, y2) = (n(&mut i, b), n(&mut i, b));
                let (x, y) = (n(&mut i, b), n(&mut i, b));
                let (x2, y2, x, y) = if rel {
                    (x2 + cx, y2 + cy, x + cx, y + cy)
                } else {
                    (x2, y2, x, y)
                };
                let (x1, y1) = match last_c {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                pb.cubic_to(x1, y1, x2, y2, x, y);
                last_c = Some((x2, y2));
                (cx, cy) = (x, y);
            }
            'Q' => {
                let (x1, y1) = (n(&mut i, b), n(&mut i, b));
                let (x, y) = (n(&mut i, b), n(&mut i, b));
                let (x1, y1, x, y) = if rel {
                    (x1 + cx, y1 + cy, x + cx, y + cy)
                } else {
                    (x1, y1, x, y)
                };
                pb.quad_to(x1, y1, x, y);
                last_c = Some((x1, y1));
                (cx, cy) = (x, y);
            }
            'T' => {
                let (x, y) = (n(&mut i, b), n(&mut i, b));
                let (x, y) = if rel { (x + cx, y + cy) } else { (x, y) };
                let (x1, y1) = match last_c {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                pb.quad_to(x1, y1, x, y);
                last_c = Some((x1, y1));
                (cx, cy) = (x, y);
            }
            'Z' => {
                pb.close();
                (cx, cy) = (sx, sy);
                last_c = None;
            }
            'A' => {
                let rx = n(&mut i, b);
                let ry = n(&mut i, b);
                let phi = n(&mut i, b);
                let fa = flag(&mut i, b);
                let fs = flag(&mut i, b);
                let (x, y) = (n(&mut i, b), n(&mut i, b));
                let (x, y) = if rel { (x + cx, y + cy) } else { (x, y) };
                arc_to(
                    pb,
                    (cx, cy),
                    (x, y),
                    &ArcSpec {
                        rx,
                        ry,
                        phi_deg: phi,
                        large: fa,
                        sweep: fs,
                    },
                );
                (cx, cy) = (x, y);
                last_c = None;
            }
            _ => {
                i += 1; // 未知命令：跳字节防死循环
            }
        }
    }
}

/// 弧参数（rx/ry/旋转/双标志）。
#[derive(Clone, Copy)]
struct ArcSpec {
    rx: f32,
    ry: f32,
    phi_deg: f32,
    large: bool,
    sweep: bool,
}

/// 弧线（端点式）→ 中心参数化 → 逐 ≤90° 段三次贝塞尔（SVG 规范 F.6）。
fn arc_to(pb: &mut PathBuilder, (x1, y1): (f32, f32), (x2, y2): (f32, f32), spec: &ArcSpec) {
    if (x1 - x2).abs() < f32::EPSILON && (y1 - y2).abs() < f32::EPSILON {
        return;
    }
    let rx = spec.rx.abs();
    let ry = spec.ry.abs();
    if rx < f32::EPSILON || ry < f32::EPSILON {
        pb.line_to(x2, y2);
        return;
    }
    let phi = spec.phi_deg.to_radians();
    let (cp, sp) = (phi.cos(), phi.sin());
    let dx = (x1 - x2) / 2.0;
    let dy = (y1 - y2) / 2.0;
    let x1p = cp * dx + sp * dy;
    let y1p = -sp * dx + cp * dy;
    // 半径过小 → 等比放大
    let lam = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    let (rx, ry) = if lam > 1.0 {
        let s = lam.sqrt();
        (rx * s, ry * s)
    } else {
        (rx, ry)
    };
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let co = if den.abs() < f32::EPSILON {
        0.0
    } else {
        (num / den).max(0.0)
    };
    let sq = co.sqrt() * if spec.large != spec.sweep { 1.0 } else { -1.0 };
    let cxp = sq * rx * y1p / ry;
    let cyp = -sq * ry * x1p / rx;
    let cx = cp * cxp - sp * cyp + (x1 + x2) / 2.0;
    let cy = sp * cxp + cp * cyp + (y1 + y2) / 2.0;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
        if len < f32::EPSILON {
            return 0.0;
        }
        let mut a = ((ux * vx + uy * vy) / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            a = -a;
        }
        a
    };
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = ang(1.0, 0.0, ux, uy);
    let mut dtheta = ang(ux, uy, vx, vy);
    if !spec.sweep && dtheta > 0.0 {
        dtheta -= 2.0 * std::f32::consts::PI;
    }
    if spec.sweep && dtheta < 0.0 {
        dtheta += 2.0 * std::f32::consts::PI;
    }
    let segs = ((dtheta.abs() / (std::f32::consts::PI / 2.0)).ceil() as i32).max(1);
    let delta = dtheta / segs as f32;
    let k = (4.0 / 3.0) * (delta / 4.0).tan();
    let pt = |th: f32| {
        (
            cx + rx * th.cos() * cp - ry * th.sin() * sp,
            cy + rx * th.cos() * sp + ry * th.sin() * cp,
        )
    };
    let dpt = |th: f32| {
        (
            -rx * th.sin() * cp - ry * th.cos() * sp,
            -rx * th.sin() * sp + ry * th.cos() * cp,
        )
    };
    for j in 0..segs {
        let (th1, th2) = (theta1 + delta * j as f32, theta1 + delta * (j + 1) as f32);
        let (pa, pb_) = (pt(th1), pt(th2));
        let (da, db) = (dpt(th1), dpt(th2));
        pb.cubic_to(
            pa.0 + k * da.0,
            pa.1 + k * da.1,
            pb_.0 - k * db.0,
            pb_.1 - k * db.1,
            pb_.0,
            pb_.1,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_icons_have_paths() {
        for icon in [
            IconId::Shift,
            IconId::ShiftCaps,
            IconId::Tab,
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
            let p = icon_path(icon).expect("path");
            let b = p.bounds();
            assert!(b.width() > 1.0 && b.height() > 1.0, "{icon:?} bounds {b:?}");
        }
    }

    #[test]
    fn parser_bounds_and_relative() {
        // 相对折线：M6 6 l4 4 l-4 4 → bounds (6,6)-(10,14)
        let mut pb = PathBuilder::new();
        svg_path("M6 6 l4 4 l-4 4 z", &mut pb);
        let p = pb.finish().unwrap();
        let b = p.bounds();
        assert!((b.left() - 6.0).abs() < 0.01 && (b.top() - 6.0).abs() < 0.01);
        assert!((b.right() - 10.0).abs() < 0.01 && (b.bottom() - 14.0).abs() < 0.01);
    }

    #[test]
    fn arc_quarter_and_circle() {
        // 90° 弧：(12,7) →(17,12) 圆心 (12,12) → bounds ≈ (12,7)-(17,12)
        let mut pb = PathBuilder::new();
        svg_path("M12 7 A5 5 0 0 1 17 12", &mut pb);
        let p = pb.finish().unwrap();
        let b = p.bounds();
        assert!(
            (b.left() - 12.0).abs() < 0.1 && (b.top() - 7.0).abs() < 0.1,
            "{b:?}"
        );
        assert!(
            (b.right() - 17.0).abs() < 0.1 && (b.bottom() - 12.0).abs() < 0.1,
            "{b:?}"
        );
        // 语言地球（含 A 弧）：整路径 bounds 落 24×24 内
        let mut pb = PathBuilder::new();
        svg_path(svg_d(EARTH_SVG).unwrap(), &mut pb);
        let b = pb.finish().unwrap().bounds();
        assert!(b.left() >= 1.0 && b.right() <= 23.0, "{b:?}");
    }
}
