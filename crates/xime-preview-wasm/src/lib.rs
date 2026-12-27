//! 预览编排共享宿主（阶段 6.1 方案 B）：配置 → resolve → 场景 → RGBA 位图
//! 与交互状态机。与 GPUI `xime-keyboard-gpui`（build.rs + KeyboardPreview）、
//! CLI `preview render` 同一管线——基座加载、resolve、`build_scene`、共享渲染器
//! 位图、`InteractionMachine`，唯一像素来源仍是 `xime-keyboard-render`。
//!
//! Web（React 壳）是首个消费方：wasm-bindgen 出口 + Canvas 位图；native 编译
//! 供单测与场景哈希黄金（与桌面/CLI 同输入同哈希）。

use std::collections::BTreeMap;

use wasm_bindgen::prelude::*;
use xime_config_core::gesture::KeyBinding;
use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::interaction::{
    BubblePalette, InputEvent, InteractionFrame, InteractionMachine, MachineOptions, PreviewMode,
};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::layout::palette::resolve_palette;
use xime_keyboard_core::{
    CandidateBar, DarkMode, DeviceProfile, KeyboardScene, PreviewBackdrop, PreviewContext,
    ShiftState,
};
use xime_keyboard_render::{render_overlay_nodes, render_scene_with, RenderEnv};
use xime_versions::Catalog;

/// 视图侧参数（与 GPUI `PreviewProps` 视图子集同语义）。
#[derive(Debug, Clone)]
struct View {
    device: DeviceProfile,
    width_dp: f32,
    height_dp: f32,
    scale: f32,
    dark: DarkMode,
    section: String,
    scheme: Option<String>,
    mode: PreviewMode,
    is_ascii: bool,
    shift: ShiftState,
    /// 玻璃态模拟 backdrop（预览设置「玻璃背景」）。
    backdrop: PreviewBackdrop,
    /// 候选栏内容（`None` = 场景默认无候选栏）。
    candidates: Option<Vec<String>>,
    home_section: String,
}

impl Default for View {
    fn default() -> Self {
        Self {
            device: DeviceProfile::PhonePortrait,
            width_dp: 360.,
            height_dp: 640.,
            scale: 2.,
            dark: DarkMode::FollowSystem,
            section: "qwerty".into(),
            scheme: None,
            mode: PreviewMode::Select,
            is_ascii: false,
            shift: ShiftState::Off,
            backdrop: PreviewBackdrop::None,
            candidates: Some(vec![
                "你好".to_string(),
                "曦码".to_string(),
                "输入法".to_string(),
            ]),
            home_section: "qwerty".into(),
        }
    }
}

/// 设备档 → dp 尺寸（与 GPUI `device_dims` 同表）。
fn device_dims(d: DeviceProfile) -> (f32, f32) {
    match d {
        DeviceProfile::PhonePortrait => (360., 640.),
        DeviceProfile::PhoneLandscape => (640., 360.),
        DeviceProfile::Tablet => (800., 1280.),
        DeviceProfile::FloatingWindow => (420., 320.),
    }
}

/// 枚举串解析（serde 小写名 + kebab 变体宽容）。
fn parse_enum<T: for<'de> serde::Deserialize<'de>>(s: &str) -> Option<T> {
    let n: String = s
        .chars()
        .filter(|c| *c != '-' && *c != '_')
        .flat_map(|c| c.to_lowercase())
        .collect();
    for cand in [s.to_string(), n] {
        if let Ok(v) = serde_json::from_str::<T>(&format!("\"{cand}\"")) {
            return Some(v);
        }
    }
    None
}

fn parse_mode(s: &str) -> PreviewMode {
    match s.to_ascii_lowercase().as_str() {
        "static" => PreviewMode::Static,
        "interactive" => PreviewMode::Interactive,
        _ => PreviewMode::Select,
    }
}

/// 预览宿主：一个配置会话（基座/env/字体跨重建复用）。
#[wasm_bindgen]
pub struct Preview {
    custom: String,
    /// `set_config_json` 直入的 Value（免 YAML 往返）。
    custom_value: Option<serde_json::Value>,
    target: Option<String>,
    view: View,
    env: RenderEnv,
    scene: Option<KeyboardScene>,
    bindings: BTreeMap<String, KeyBinding>,
    palette: Option<BubblePalette>,
    machine: Option<InteractionMachine>,
    /// 基础帧缓存（RGBA；配置/视图变化时重建）。
    base: Vec<u8>,
    hash: String,
    key_count: usize,
    base_version: Option<String>,
    error: Option<String>,
}

#[wasm_bindgen]
impl Preview {
    /// 新建：`config` 为 custom YAML 文本，`opts` 为 JSON 视图参数
    /// （`{target?, device?, width_dp?, height_dp?, scale?, dark?, section?,
    /// scheme?, mode?, home_section?, candidates?}`）。
    #[wasm_bindgen(constructor)]
    pub fn new(config: &str, opts: Option<String>) -> Result<Preview, JsValue> {
        console_error_panic_hook::set_once();
        let mut p = Preview {
            custom: config.to_string(),
            custom_value: None,
            target: None,
            view: View::default(),
            env: RenderEnv::default(),
            scene: None,
            bindings: BTreeMap::new(),
            palette: None,
            machine: None,
            base: Vec::new(),
            hash: String::new(),
            key_count: 0,
            base_version: None,
            error: None,
        };
        p.apply_opts(opts.as_deref().unwrap_or("{}"));
        p.rebuild()?;
        Ok(p)
    }

    /// 配置 JSON 直入（React 壳 configJson 唯一状态源，免 to_yaml 往返）。
    #[wasm_bindgen(js_name = setConfigJson)]
    pub fn set_config_json(&mut self, json: &str) -> Result<(), JsValue> {
        let v: serde_json::Value =
            serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.custom_value = Some(v);
        self.custom.clear();
        self.rebuild()?;
        Ok(())
    }

    /// 配置 YAML 文本入。
    #[wasm_bindgen(js_name = setConfig)]
    pub fn set_config(&mut self, yaml: &str) -> Result<(), JsValue> {
        self.custom_value = None;
        self.custom = yaml.to_string();
        self.rebuild()?;
        Ok(())
    }

    /// 视图参数更新（同 constructor opts 形态；机器状态承接）。
    #[wasm_bindgen(js_name = setView)]
    pub fn set_view(&mut self, opts: &str) -> Result<(), JsValue> {
        self.apply_opts(opts);
        self.rebuild()?;
        Ok(())
    }

    /// 目标版本（`null`/`""`/`"latest"` = 跟随最新）。
    #[wasm_bindgen(js_name = setTarget)]
    pub fn set_target(&mut self, target: Option<String>) -> Result<(), JsValue> {
        self.target = target.filter(|t| !t.is_empty() && t != "latest");
        self.rebuild()?;
        Ok(())
    }

    /// 字体载入（`load_font_data`；JS fetch ArrayBuffer 后传入）。
    #[wasm_bindgen(js_name = loadFont)]
    pub fn load_font(&mut self, data: &[u8]) -> Result<(), JsValue> {
        self.env.fonts.load_font_data(data.to_vec());
        // 字体集变化 → 基础帧重渲染（shaping 缓存按 epoch 自动失效）
        self.render_base();
        Ok(())
    }

    /// 基础帧 RGBA（w×h×4；JS 侧 ImageData 直贴）。
    #[wasm_bindgen(js_name = baseRgba)]
    pub fn base_rgba(&self) -> Vec<u8> {
        self.base.clone()
    }

    /// overlay 帧 RGBA（透明底；交互按压/气泡图元合成用）。
    #[wasm_bindgen(js_name = overlayRgba)]
    pub fn overlay_rgba(&mut self) -> Vec<u8> {
        let (Some(scene), Some(m)) = (&self.scene, self.machine.as_ref()) else {
            return Vec::new();
        };
        let frame = m.frame();
        if frame.overlays.is_empty() {
            return Vec::new();
        }
        let img = render_overlay_nodes(scene, &frame.overlays, &mut self.env);
        img.into_raw()
    }

    #[wasm_bindgen(js_name = width)]
    pub fn width(&self) -> u32 {
        (self.view.width_dp * self.view.scale).round() as u32
    }

    #[wasm_bindgen(js_name = height)]
    pub fn height(&self) -> u32 {
        (self.view.height_dp * self.view.scale).round() as u32
    }

    /// 命中区（dp）：`[{key_id, pointer, x, y, w, h}]`——JS 指针 → 键定位。
    #[wasm_bindgen(js_name = hitRegions)]
    pub fn hit_regions(&self) -> String {
        let arr: Vec<_> = self
            .scene
            .as_ref()
            .map(|sc| {
                sc.keys
                    .iter()
                    .map(|k| {
                        serde_json::json!({
                            "key_id": k.key_id,
                            "pointer": k.config_pointer,
                            "x": k.hit_rect.x, "y": k.hit_rect.y,
                            "w": k.hit_rect.w, "h": k.hit_rect.h,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        serde_json::to_string(&arr).unwrap_or_else(|_| "[]".into())
    }

    /// 交互事件（dp 坐标 + ms 时标）→ 帧 JSON（commands 已取出随帧携带）。
    ///
    /// `{"type":"down|move|up|tick","x":dp,"y":dp,"t":ms}`；tick 省略 x/y。
    /// 视图联动（section/shift/ascii 变化）在内部同步并重建（机器状态承接），
    /// 与桌面 `consume_frame` 同语义。
    #[wasm_bindgen(js_name = step)]
    pub fn step(&mut self, ev: &str) -> String {
        let v: serde_json::Value = match serde_json::from_str(ev) {
            Ok(v) => v,
            Err(_) => return r#"{"error":"event json"}"#.into(),
        };
        let kind = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
        let x = v.get("x").and_then(|n| n.as_f64()).unwrap_or(0.) as f32;
        let y = v.get("y").and_then(|n| n.as_f64()).unwrap_or(0.) as f32;
        let t = v.get("t").and_then(|n| n.as_f64()).unwrap_or(0.) as u64;
        let ev = match kind {
            "down" => InputEvent::PointerDown { x, y, time_ms: t },
            "move" => InputEvent::PointerMove { x, y, time_ms: t },
            "up" => InputEvent::PointerUp { x, y, time_ms: t },
            "tick" => InputEvent::Tick { time_ms: t },
            _ => return r#"{"error":"unknown event type"}"#.into(),
        };
        self.step_event(&ev)
    }

    /// 场景 JSON（黄金对比/调试；与 CLI `preview scene` 的 `scene` 分量同源）。
    #[wasm_bindgen(js_name = sceneJson)]
    pub fn scene_json(&self) -> String {
        self.scene
            .as_ref()
            .and_then(|s| serde_json::to_string(s).ok())
            .unwrap_or_default()
    }

    /// 键区裁切框（px JSON `{x,y,w,h}`；无键 = `null`）——舞台「键盘」取景。
    #[wasm_bindgen(js_name = keyboardRect)]
    pub fn keyboard_rect(&self) -> String {
        let rect = self
            .scene
            .as_ref()
            .and_then(|sc| sc.keyboard_crop_rect(self.view.scale));
        match rect {
            Some((x, y, w, h)) => serde_json::json!({ "x": x, "y": y, "w": w, "h": h }).to_string(),
            None => "null".into(),
        }
    }

    /// 输出清空（与桌面 `clear_output` 同语义：output + last_cleared 归零，
    /// 清空后下滑撤回不可用）。
    #[wasm_bindgen(js_name = clearOutput)]
    pub fn clear_output(&mut self) {
        if let Some(m) = self.machine.as_mut() {
            let mut st = m.state().clone();
            if st.output.is_empty() && st.last_cleared.is_empty() {
                return;
            }
            st.output.clear();
            st.last_cleared.clear();
            m.set_state(st);
        }
    }

    /// 状态 JSON：`{hash, key_count, base_version, section, mode, error}`。
    #[wasm_bindgen(js_name = status)]
    pub fn status(&self) -> String {
        serde_json::to_string(&serde_json::json!({
            "hash": self.hash,
            "key_count": self.key_count,
            "base_version": self.base_version,
            "section": self.view.section,
            "is_ascii": self.view.is_ascii,
            "shift": self.view.shift,
            "mode": match self.view.mode {
                PreviewMode::Static => "static",
                PreviewMode::Select => "select",
                PreviewMode::Interactive => "interactive",
            },
            "width": self.width(),
            "height": self.height(),
            "scale": self.view.scale,
            "width_dp": self.view.width_dp,
            "height_dp": self.view.height_dp,
            "candidates": self.view.candidates,
            "error": self.error,
        }))
        .unwrap_or_else(|_| "{}".into())
    }
}

impl Preview {
    /// opts JSON → 视图字段。
    fn apply_opts(&mut self, opts: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(opts) else {
            return;
        };
        let g = |k: &str| v.get(k);
        if let Some(d) = g("device").and_then(|d| d.as_str()) {
            if let Some(dev) = parse_enum::<DeviceProfile>(d) {
                self.view.device = dev;
                let (w, h) = device_dims(dev);
                self.view.width_dp = w;
                self.view.height_dp = h;
            }
        }
        if let Some(w) = g("width_dp").and_then(|n| n.as_f64()) {
            self.view.width_dp = w as f32;
        }
        if let Some(h) = g("height_dp").and_then(|n| n.as_f64()) {
            self.view.height_dp = h as f32;
        }
        if let Some(s) = g("scale").and_then(|n| n.as_f64()).filter(|s| *s > 0.) {
            self.view.scale = s as f32;
        }
        if let Some(d) = g("dark").and_then(|d| d.as_str()) {
            if let Some(dm) = parse_enum::<DarkMode>(d) {
                self.view.dark = dm;
            }
        }
        if let Some(s) = g("section").and_then(|s| s.as_str()) {
            self.view.section = s.to_string();
        }
        if let Some(s) = g("scheme") {
            self.view.scheme = s.as_str().map(str::to_string);
        }
        if let Some(m) = g("mode").and_then(|m| m.as_str()) {
            self.view.mode = parse_mode(m);
        }
        if let Some(h) = g("home_section").and_then(|s| s.as_str()) {
            self.view.home_section = h.to_string();
        }
        if let Some(b) = g("backdrop").and_then(|b| b.as_str()) {
            if let Some(bd) = parse_enum::<PreviewBackdrop>(b) {
                self.view.backdrop = bd;
            }
        }
        // `null` 显式清空（对齐 CLI 无候选栏场景，哈希黄金用）
        if let Some(c) = v.get("candidates") {
            self.view.candidates = c.as_array().map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str())
                    .map(str::to_string)
                    .collect()
            });
        }
        if let Some(t) = g("target") {
            self.target = t
                .as_str()
                .map(str::to_string)
                .filter(|s| !s.is_empty() && s != "latest");
        }
    }

    /// 全量重建：base 加载 → resolve → 场景 → 绑定/调色板 → 机器（承接）→ 基础帧。
    fn rebuild(&mut self) -> Result<(), JsValue> {
        match self.rebuild_inner() {
            Ok(()) => {
                self.error = None;
                Ok(())
            }
            Err(e) => {
                // 错误承接：保留旧场景/位图（与桌面「错误显示在校验面板」同语义）
                self.error = Some(e.clone());
                Err(JsValue::from_str(&e))
            }
        }
    }

    fn rebuild_inner(&mut self) -> Result<(), String> {
        let catalog = Catalog::builtin();
        let loaded = bases::load_base(&catalog, self.target.as_deref(), None)
            .map_err(|e| format!("基座加载：{e}"))?;
        let base_value = loaded.to_value().map_err(|e| format!("基座解析：{e}"))?;
        // custom：JSON 直入优先，否则 YAML 文本
        let custom = match &self.custom_value {
            Some(v) => v.clone(),
            None => {
                if self.custom.trim().is_empty() {
                    serde_json::json!({})
                } else {
                    parser::yaml_to_value(&self.custom)
                        .map_err(|e| format!("custom 解析：{}", e.summary()))?
                }
            }
        };
        let is_tablet = matches!(self.view.device, DeviceProfile::Tablet);
        let cfg = resolved::resolve(
            &base_value,
            &custom,
            &catalog,
            &resolved::ResolveOptions {
                target_version: self.target.clone(),
                is_tablet,
            },
        );
        let candidate_bar = self.view.candidates.as_ref().map(|items| CandidateBar {
            items: items.clone(),
            selected: Some(0),
        });
        let ctx = PreviewContext {
            device: self.view.device,
            width_dp: self.view.width_dp,
            height_dp: self.view.height_dp,
            scale: self.view.scale,
            safe_area: Default::default(),
            dark: self.view.dark,
            is_ascii: self.view.is_ascii,
            shift: self.view.shift,
            section: self.view.section.clone(),
            scheme: self.view.scheme.clone(),
            language: None,
            candidate_bar,
            fonts: Default::default(),
            backdrop: self.view.backdrop,
        };
        let mut scene = build_scene(&cfg, &ctx);
        scene.target_version = self
            .target
            .clone()
            .or_else(|| Some(loaded.snapshot_version.clone()));
        self.hash = scene.content_hash();
        self.key_count = scene.keys.len();
        self.base_version = Some(loaded.snapshot_version.clone());

        // 调色板 + 气泡配色（与桌面 KeyboardPreview 同提取规则）
        let is_dark = match self.view.dark {
            DarkMode::Dark => true,
            DarkMode::Light => false,
            DarkMode::FollowSystem => cfg.style.dark_mode == 1,
        };
        let kp = resolve_palette(&cfg, is_dark, self.view.scheme.as_deref());
        self.env.bubble.bg = kp.bubble_bg;
        self.env.bubble.text = kp.special_text;
        self.env.bubble.selected_bg = 0x33_FF_FF_FF;
        self.env.bubble.selected_text = kp.special_text;
        self.palette = Some(BubblePalette {
            bg: kp.bubble_bg,
            text: kp.special_text,
            selected_text: kp.special_text,
            press_overlay: if kp.is_dark {
                0x33_FF_FF_FF
            } else {
                0x33_00_00_00
            },
        });

        // section 绑定（交互状态机）
        self.bindings = cfg
            .keyboard
            .sections
            .iter()
            .find(|s| s.id == self.view.section)
            .map(|s| s.keys.clone())
            .unwrap_or_default();

        self.scene = Some(scene);
        self.rebuild_machine();
        self.render_base();
        Ok(())
    }

    /// 机器重建（状态承接；与桌面 `rebuild_machine` 同语义）。
    fn rebuild_machine(&mut self) {
        let prev = self.machine.take().map(|m| m.state().clone());
        let Some(scene) = self.scene.clone() else {
            self.machine = None;
            return;
        };
        let opts = MachineOptions {
            mode: self.view.mode,
            home_section: self.view.home_section.clone(),
            width_dp: self.view.width_dp,
            compact: matches!(self.view.device, DeviceProfile::PhoneLandscape),
            palette: self.palette.clone().unwrap_or(BubblePalette {
                bg: 0xFF_8F_73_E2,
                text: 0xFF_FF_FF,
                selected_text: 0xFF_FF_FF,
                press_overlay: 0x33_00_00_00,
            }),
            candidates: self.view.candidates.clone().unwrap_or_default(),
        };
        let mut m = InteractionMachine::new(&scene, self.bindings.clone(), opts);
        if let Some(st) = prev {
            m.set_state(st);
        }
        self.machine = Some(m);
    }

    /// 基础帧渲染缓存刷新。
    fn render_base(&mut self) {
        if let Some(scene) = &self.scene {
            let img = render_scene_with(scene, None, &mut self.env);
            self.base = img.into_raw();
        }
    }

    /// 事件 → 机器 → 帧 JSON；视图联动（section/shift/ascii）内部同步重建。
    fn step_event(&mut self, ev: &InputEvent) -> String {
        let Some(m) = self.machine.as_mut() else {
            return r#"{"error":"no machine"}"#.into();
        };
        // 静态模式：指针仅显示不进机器（与桌面 `pointer_down` 早退同语义；
        // tick 空转无害放行）
        if self.view.mode == PreviewMode::Static && !matches!(ev, InputEvent::Tick { .. }) {
            let frame = m.frame().clone();
            return frame_json(m, &frame);
        }
        let frame = m.handle(ev).clone();
        let out = frame_json(m, &frame);
        // 视图联动：面板/ascii/shift → 场景重建（状态承接）
        let mut dirty = false;
        if let Some(sec) = &frame.section {
            if sec != &self.view.section {
                self.view.section = sec.clone();
                dirty = true;
            }
        }
        if frame.is_ascii != self.view.is_ascii {
            self.view.is_ascii = frame.is_ascii;
            dirty = true;
        }
        if let Some(shift) = frame.shift {
            if shift != self.view.shift {
                self.view.shift = shift;
                dirty = true;
            }
        }
        if dirty {
            self.rebuild_machine();
            self.render_base();
        }
        out
    }
}

/// 帧 JSON：状态机输出（commands 随帧携带后清空，同桌面 `consume_frame`）。
fn frame_json(m: &mut InteractionMachine, frame: &InteractionFrame) -> String {
    let commands = m.take_commands();
    serde_json::to_string(&serde_json::json!({
        "commands": commands,
        "output": frame.output,
        "select_all": frame.select_all,
        "shift": frame.shift,
        "is_ascii": frame.is_ascii,
        "section": frame.section,
        "selected_key": frame.selected_key,
        "pressing": m.pressing(),
        "overlay_nodes": frame.overlays.len(),
    }))
    .unwrap_or_else(|_| "{}".into())
}

/// 版本目录 JSON（`[{version, tag, ...}]`；Web 目标版本选择用，TODO 6.1-4）。
#[wasm_bindgen(js_name = versionsJson)]
pub fn versions_json() -> String {
    let catalog = Catalog::builtin();
    let arr: Vec<serde_json::Value> = catalog
        .versions_sorted()
        .iter()
        .filter_map(|v| serde_json::to_value(v).ok())
        .collect();
    serde_json::to_string(&arr).unwrap_or_else(|_| "[]".into())
}

/// 最新稳定版本号（目标选择器缺省项）。
#[wasm_bindgen(js_name = latestVersion)]
pub fn latest_version() -> Option<String> {
    Catalog::builtin()
        .latest_version()
        .map(|v| v.version.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "metadata:\n  app_name: T\n  app_version: '>=3.5.0'\n";

    fn fresh() -> Preview {
        Preview::new(SAMPLE, None).unwrap()
    }

    #[test]
    fn build_and_hash_stable() {
        let a = fresh();
        let b = fresh();
        assert!(!a.hash.is_empty());
        assert_eq!(a.hash, b.hash, "同输入同哈希（黄金基线）");
        assert!(a.key_count > 20, "键数 {}", a.key_count);
        assert_eq!(a.width(), 720);
        assert_eq!(a.height(), 1280);
        assert!(a.base.len() == (a.width() * a.height() * 4) as usize);
        assert!(a.error.is_none(), "{:?}", a.error);
    }

    #[test]
    fn json_config_equivalent_to_yaml() {
        // configJson 直入 vs YAML 文本：同配置同哈希
        let v = parser::yaml_to_value(SAMPLE).unwrap();
        let mut p = fresh();
        p.set_config_json(&v.to_string()).unwrap();
        assert_eq!(p.hash, fresh().hash);
    }

    #[test]
    fn bitmap_nonblank() {
        let p = fresh();
        // 不透明像素占比 > 5%（键面 + 候选栏）
        let opaque = p.base.chunks(4).filter(|px| px[3] > 0).count();
        let total = (p.base.len() / 4) as f64;
        assert!(opaque as f64 / total > 0.05, "覆盖 {}", opaque);
    }

    #[test]
    fn hit_regions_and_pointer_tap_outputs() {
        let mut p = fresh();
        let regions: Vec<serde_json::Value> = serde_json::from_str(&p.hit_regions()).unwrap();
        assert!(regions.len() >= p.key_count);
        // 点按一个字母键 → CommitText/输出（qwerty 基座 'a' 键）
        let a = regions
            .iter()
            .find(|r| r["key_id"] == "a" || r["key_id"] == "A")
            .expect("a 键");
        let cx = a["x"].as_f64().unwrap() + a["w"].as_f64().unwrap() / 2.;
        let cy = a["y"].as_f64().unwrap() + a["h"].as_f64().unwrap() / 2.;
        let down: String =
            p.step(&serde_json::json!({"type":"down","x":cx,"y":cy,"t":0}).to_string());
        assert!(down.contains("\"pressing\":true"), "{down}");
        let up: String = p.step(&serde_json::json!({"type":"up","x":cx,"y":cy,"t":80}).to_string());
        let upv: serde_json::Value = serde_json::from_str(&up).unwrap();
        // 点按至少产生一个命令（tap 提交/选中）
        assert!(
            upv["commands"]
                .as_array()
                .map(|c| !c.is_empty())
                .unwrap_or(false),
            "tap 应有命令: {up}"
        );
    }

    #[test]
    fn overlay_render_on_press() {
        let mut p = fresh();
        let regions: Vec<serde_json::Value> = serde_json::from_str(&p.hit_regions()).unwrap();
        let r = &regions[0];
        let cx = r["x"].as_f64().unwrap() + 1.;
        let cy = r["y"].as_f64().unwrap() + 1.;
        p.step(&serde_json::json!({"type":"down","x":cx,"y":cy,"t":0}).to_string());
        let ov = p.overlay_rgba();
        if ov.is_empty() {
            // 首键可能无 overlay（视配置）——跳过像素断言
            return;
        }
        assert_eq!(ov.len(), p.base.len());
    }

    #[test]
    fn dark_and_scheme_view_changes() {
        let mut p = fresh(); // 缺省 FollowSystem
        let h_follow = p.hash.clone();
        p.set_view(r#"{"dark":"light"}"#).unwrap();
        let h_light = p.hash.clone();
        assert_ne!(h_light, h_follow, "明暗变化 → 场景变化");
        p.set_view(r#"{"dark":"light"}"#).unwrap();
        assert_eq!(p.hash, h_light, "同值重设 → 同哈希（确定性）");
        p.set_view(r#"{"dark":"dark"}"#).unwrap();
        assert_ne!(p.hash, h_light, "深≠浅");
    }

    #[test]
    fn versions_catalog() {
        let v: Vec<serde_json::Value> = serde_json::from_str(&versions_json()).unwrap();
        assert!(v.len() >= 5, "版本目录 {}", v.len());
        assert!(latest_version().is_some());
    }
}
#[cfg(test)]
mod golden {
    use super::*;

    /// 跨端场景哈希黄金（TODO 6.1-3）：CLI `xcg preview render`（同档 ctx：
    /// 360×640 / scale 3 / 无候选栏 / FollowSystem / qwerty / latest）实测
    /// 同值；Web vitest `previewWasm.test.ts` 断言同常量。改基座/布局规则时
    /// 三端一起回流。
    pub const CLI_PARITY_HASH: &str =
        "05b4cbf6cc84dca86de362cbff87e7ce0a518a7b5f1235d1fed7b2eade2ac7c1";
    pub const CLI_PARITY_CONFIG: &str = "metadata:\n  app_name: T\n  app_version: '>=3.5.0'\n";
    pub const CLI_PARITY_OPTS: &str = r#"{"scale":3,"candidates":null}"#;

    #[test]
    fn scene_hash_matches_cli() {
        let p = Preview::new(CLI_PARITY_CONFIG, Some(CLI_PARITY_OPTS.into())).unwrap();
        assert_eq!(p.hash, CLI_PARITY_HASH);
    }
}

#[cfg(test)]
mod stage_test {
    use super::*;

    const SAMPLE: &str = "metadata:\n  app_name: T\n  app_version: '>=3.5.0'\n";

    fn fresh() -> Preview {
        Preview::new(SAMPLE, None).unwrap()
    }

    fn tap_a(p: &mut Preview) {
        let regions: Vec<serde_json::Value> = serde_json::from_str(&p.hit_regions()).unwrap();
        let a = regions
            .iter()
            .find(|r| r["key_id"] == "a" || r["key_id"] == "A")
            .expect("a 键");
        let cx = a["x"].as_f64().unwrap() + a["w"].as_f64().unwrap() / 2.;
        let cy = a["y"].as_f64().unwrap() + a["h"].as_f64().unwrap() / 2.;
        p.step(&serde_json::json!({"type":"down","x":cx,"y":cy,"t":0}).to_string());
        p.step(&serde_json::json!({"type":"up","x":cx,"y":cy,"t":80}).to_string());
    }

    #[test]
    fn keyboard_rect_within_canvas() {
        let p = fresh();
        let r: serde_json::Value = serde_json::from_str(&p.keyboard_rect()).unwrap();
        let (x, y, w, h) = (
            r["x"].as_u64().unwrap(),
            r["y"].as_u64().unwrap(),
            r["w"].as_u64().unwrap(),
            r["h"].as_u64().unwrap(),
        );
        // 整幅 px 内；纵向严格裁切（键盘不占满屏高）
        assert!(x + w <= p.width() as u64 && y + h <= p.height() as u64);
        assert!(h < p.height() as u64);
    }

    #[test]
    fn clear_output_empties_tap_output() {
        let mut p = Preview::new(SAMPLE, Some(r#"{"mode":"interactive"}"#.into())).unwrap();
        tap_a(&mut p);
        let before = p.machine.as_ref().unwrap().state().output.clone();
        p.clear_output();
        assert!(p.machine.as_ref().unwrap().state().output.is_empty());
        assert!(!before.is_empty(), "点按应有输出: {before:?}");
    }

    #[test]
    fn backdrop_changes_scene() {
        let mut p = fresh();
        let h0 = p.hash.clone();
        p.set_view(r#"{"backdrop":"warm"}"#).unwrap();
        assert_ne!(p.hash, h0, "暖色 backdrop → 场景变化");
        p.set_view(r#"{"backdrop":"none"}"#).unwrap();
        assert_eq!(p.hash, h0);
    }
}
