//! 配置路径 → 失效范围映射（`docs/preview-pipeline.md` §3，TODO 2.5）。
//!
//! 编辑事件携带 JSON Pointer 路径列表 → 映射为渲染/重算范围：
//! - [`InvalidScope::Key`]：单键文案/手势/按键级外观——该键节点 + overlay（不重排）；
//! - [`InvalidScope::Palette`]：主题颜色/配色方案/按键底色——配色层 + 受影响键；
//! - [`InvalidScope::Layout`]：行布局/间距/圆角/设备/字体——几何重排 + 全键重绘；
//! - [`InvalidScope::Background`]：背景/安全区/底板配置——仅背景层；
//! - [`InvalidScope::Interaction`]：动作预设/交互配置——仅 overlay 层；
//! - [`InvalidScope::Full`]：无法归类的路径——全量。

use std::collections::BTreeSet;

/// 失效范围（可多范围并集；渲染器按层/节点粒度消费）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InvalidScope {
    /// 仅 overlay 层（交互配置/动作预设）。
    Interaction,
    /// 仅背景层。
    Background,
    /// 配色层 + 受影响键（不重算几何）。
    Palette,
    /// 单键节点 + overlay（不重排）。
    Key,
    /// 几何重排 + 全键重绘。
    Layout,
    /// 全量（未知路径兜底）。
    Full,
}

/// 范围集合（有序去重；`Full` 吸收其它）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScopeSet {
    scopes: BTreeSet<InvalidScope>,
}

impl ScopeSet {
    pub fn insert(&mut self, s: InvalidScope) {
        if s == InvalidScope::Full {
            self.scopes.clear();
            self.scopes.insert(InvalidScope::Full);
            return;
        }
        self.scopes.remove(&InvalidScope::Full);
        self.scopes.insert(s);
    }
    pub fn contains(&self, s: InvalidScope) -> bool {
        self.scopes.contains(&s) || self.scopes.contains(&InvalidScope::Full)
    }
    pub fn iter(&self) -> impl Iterator<Item = InvalidScope> + '_ {
        self.scopes.iter().copied()
    }
    pub fn is_empty(&self) -> bool {
        self.scopes.is_empty()
    }
    pub fn len(&self) -> usize {
        self.scopes.len()
    }
}

/// 单个 JSON Pointer → 范围集合。
///
/// 路径形态（合并层怪癖归一后）：
/// - `/keyboard/<section>/keys/<id>[/**]`
/// - `/keyboard/<section>/layout|width|button_layout|row_align|type/**`
/// - `/keyboard/colors/**`、`/color_schemes/**`、`/style/**`
/// - `/keyboard.background/**`、`/keyboard/background/**`
/// - `/keyboard/key/**`（spacing/corner_radius/alpha 合并配置）
/// - `/keyboard/fonts/**`、`/keyboard/actions/**`
pub fn scopes_for_pointer(pointer: &str) -> ScopeSet {
    let mut out = ScopeSet::default();
    let p = pointer.trim_start_matches('/');
    let segs: Vec<&str> = p.split('/').collect();
    match segs.as_slice() {
        // keyboard 根下第一级
        ["keyboard"] => out.insert(InvalidScope::Full),
        ["keyboard", "colors", ..] | ["color_schemes", ..] | ["style", ..] => {
            out.insert(InvalidScope::Palette)
        }
        ["keyboard", "background", ..] | ["keyboard.background", ..] => {
            out.insert(InvalidScope::Background)
        }
        ["keyboard", "fonts", ..] | ["keyboard", "font", ..] => out.insert(InvalidScope::Layout),
        ["keyboard", "actions", ..] | ["actions", ..] => out.insert(InvalidScope::Interaction),
        // keyboard/key/<名>（spacing_x/y、corner_radius、alpha……合并配置）
        ["keyboard", "key", ..] => {
            out.insert(InvalidScope::Layout);
            out.insert(InvalidScope::Palette);
        }
        // keyboard/<section>/...
        ["keyboard", section, rest @ ..] => section_scopes(section, rest, &mut out),
        // preview 上下文（设备/明暗/section 切换）
        ["preview", ..] | ["device", ..] | ["dark", ..] | ["context", ..] => {
            out.insert(InvalidScope::Layout)
        }
        // metadata / 未知
        ["metadata", ..] => {}
        _ => out.insert(InvalidScope::Full),
    }
    out
}

/// `/keyboard/<section>/...` 细分。
fn section_scopes(section: &str, rest: &[&str], out: &mut ScopeSet) {
    // 平板段（*_tablet）与其它 section 同规则（整段替换 → 至少 Layout）
    match rest {
        // keys/<id>[...]
        ["keys", _id, ..] => out.insert(InvalidScope::Key),
        // 段级几何/外观
        ["layout" | "width" | "button_layout" | "row_align" | "type" | "spacing_x" | "spacing_y", ..] => {
            out.insert(InvalidScope::Layout)
        }
        // 段级背景（section 内 keyboard_background 覆盖）
        ["background" | "keyboard_background", ..] => out.insert(InvalidScope::Background),
        // 段内配色覆盖
        ["colors" | "color_schemes" | "style", ..] => out.insert(InvalidScope::Palette),
        // 段整体替换（用户写同名段/删除段）
        [] => out.insert(InvalidScope::Layout),
        _ => {
            // 未知段内路径：能定位段就先按 Layout 保守处理
            let _ = section;
            out.insert(InvalidScope::Layout);
        }
    }
}

/// 多路径合并（编辑事件的路径列表 → 并集范围）。
pub fn scopes_for_pointers(pointers: &[impl AsRef<str>]) -> ScopeSet {
    let mut out = ScopeSet::default();
    for p in pointers {
        for s in scopes_for_pointer(p.as_ref()).iter() {
            out.insert(s);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_path() {
        let s = scopes_for_pointer("/keyboard/qwerty/keys/q/tap/label");
        assert!(s.contains(InvalidScope::Key));
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn gesture_path() {
        let s = scopes_for_pointer("/keyboard/qwerty/keys/delete/swipe_up");
        assert!(s.contains(InvalidScope::Key));
    }

    #[test]
    fn palette_paths() {
        for p in [
            "/keyboard/colors/key_bg_color_dark",
            "/color_schemes/lavender_purple/primary_color",
            "/style/color_scheme",
        ] {
            assert!(scopes_for_pointer(p).contains(InvalidScope::Palette), "{p}");
        }
    }

    #[test]
    fn background_paths() {
        for p in [
            "/keyboard.background/blur_radius",
            "/keyboard/background/alpha_dark",
        ] {
            assert!(
                scopes_for_pointer(p).contains(InvalidScope::Background),
                "{p}"
            );
        }
    }

    #[test]
    fn layout_paths() {
        for p in [
            "/keyboard/qwerty/layout/rows",
            "/keyboard/qwerty/button_layout",
            "/keyboard/key/qwerty/spacing_x",
            "/keyboard/fonts/key",
        ] {
            let s = scopes_for_pointer(p);
            assert!(s.contains(InvalidScope::Layout), "{p}");
        }
        // keyboard/key 同时 Palette（alpha/底色语义）
        let s = scopes_for_pointer("/keyboard/key/qwerty/spacing_x");
        assert!(s.contains(InvalidScope::Palette));
    }

    #[test]
    fn interaction_paths() {
        let s = scopes_for_pointer("/keyboard/actions/preset_1");
        assert!(s.contains(InvalidScope::Interaction));
    }

    #[test]
    fn key_appearance_is_key_scope() {
        // 按键级外观（圆角/底色/文字色）：单键范围（渲染器只重绘该键）
        let s = scopes_for_pointer("/keyboard/qwerty/keys/mode_change/background_dark");
        assert!(s.contains(InvalidScope::Key));
    }

    #[test]
    fn section_replace() {
        let s = scopes_for_pointer("/keyboard/qwerty");
        assert!(s.contains(InvalidScope::Layout));
    }

    #[test]
    fn merge_and_full_absorbs() {
        let mut s = scopes_for_pointers(&[
            "/keyboard/qwerty/keys/q/tap/label",
            "/color_schemes/x/primary_color",
        ]);
        assert!(s.contains(InvalidScope::Key));
        assert!(s.contains(InvalidScope::Palette));
        s.insert(InvalidScope::Full);
        assert_eq!(s.len(), 1);
        assert!(s.contains(InvalidScope::Key)); // Full 吸收一切
    }

    #[test]
    fn metadata_noop_unknown_full() {
        assert!(scopes_for_pointer("/metadata/app_name").is_empty());
        assert!(scopes_for_pointer("/weird/thing").contains(InvalidScope::Full));
        assert!(scopes_for_pointer("/keyboard").contains(InvalidScope::Full));
    }
}
