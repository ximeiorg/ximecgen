//! 配置 → resolve → 场景 → RGBA 位图（后台线程执行；与 CLI `preview render`
//! 同一管线，唯一像素来源仍是共享渲染器）。

use std::collections::BTreeMap;

use image::Frame;
use xime_config_core::gesture::KeyBinding;
use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::layout::palette::resolve_palette;
use xime_keyboard_core::{CandidateBar, DarkMode, KeyboardPalette, PreviewContext};
use xime_keyboard_render::{RenderCache, RenderEnv};
use xime_versions::Catalog;

use crate::props::PreviewProps;

/// 后台构建产物（`RenderEnv` 原样带回，跨任务复用 shaping/字形缓存）。
pub struct BuildOutput {
    /// GPUI 纹理帧（`image::Frame`）+ 尺寸。
    pub frame: Option<Frame>,
    pub size: (u32, u32),
    pub scene: Option<xime_keyboard_core::KeyboardScene>,
    /// 当前 section 的按键绑定（交互状态机用）。
    pub bindings: BTreeMap<String, KeyBinding>,
    /// 键区裁切框（px；hit_rect 联合 + 边距）——舞台「键盘」取景用。
    pub keyboard_rect: Option<(u32, u32, u32, u32)>,
    /// 场景内容哈希（黄金对比/失效缓存）。
    pub hash: String,
    /// 键数（状态栏/测试）。
    pub key_count: usize,
    /// 实际使用的基座版本。
    pub base_version: Option<String>,
    /// 最终调色板（气泡配色/按压高亮提取；错误路径为 None 承接旧值）。
    pub palette: Option<KeyboardPalette>,
    pub env: RenderEnv,
    /// 分层渲染缓存（跨帧复用未变层）。
    pub cache: RenderCache,
    /// 错误（保留上次场景，诊断显示）。
    pub error: Option<String>,
}

/// 阻塞构建：resolve + build_scene + render_scene_with（后台线程调用）。
pub fn build_render(
    props: &PreviewProps,
    mut env: RenderEnv,
    mut cache: RenderCache,
) -> BuildOutput {
    let out = |frame,
               scene,
               bindings,
               keyboard_rect,
               hash,
               key_count,
               base_version,
               palette,
               env,
               cache,
               error| {
        BuildOutput {
            frame,
            size: (
                (props.width_dp * props.scale).round() as u32,
                (props.height_dp * props.scale).round() as u32,
            ),
            scene,
            bindings,
            keyboard_rect,
            hash,
            key_count,
            base_version,
            palette,
            env,
            cache,
            error,
        }
    };
    let fail = |env: RenderEnv, cache: RenderCache, error: String| {
        out(
            None,
            None,
            BTreeMap::new(),
            None,
            String::new(),
            0,
            None,
            None,
            env,
            cache,
            Some(error),
        )
    };

    // 基座加载
    let catalog = Catalog::builtin();
    let target_version = props
        .target
        .as_deref()
        .filter(|t| !t.is_empty() && *t != "latest")
        .map(str::to_string);
    let loaded = match bases::load_base(&catalog, target_version.as_deref(), None) {
        Ok(l) => l,
        Err(e) => return fail(env, cache, format!("基座加载：{e}")),
    };
    let base_value = match loaded.to_value() {
        Ok(v) => v,
        Err(e) => return fail(env, cache, format!("基座解析：{}", e.summary())),
    };

    // custom 解析
    let custom = match parser::yaml_to_value(&props.custom) {
        Ok(v) => v,
        // summary()：saphyr 错误带多行代码框，错误条只显首行
        Err(e) => return fail(env, cache, format!("custom 解析：{}", e.summary())),
    };

    // resolve
    let is_tablet = matches!(props.device, xime_keyboard_core::DeviceProfile::Tablet);
    let cfg = resolved::resolve(
        &base_value,
        &custom,
        &catalog,
        &resolved::ResolveOptions {
            target_version: target_version.clone(),
            is_tablet,
        },
    );

    // 字体：空库起步（渲染确定性），宿主显式提供字体文件；集合变化由组件
    // 重置环境处理（此处仅在环境为空时加载）
    if let Some(root) = &props.asset_root {
        env.images.set_root(root);
    }
    if env.fonts.is_empty() {
        for p in &props.font_files {
            let _ = env.fonts.load_font_file(p);
        }
    }

    // 渲染上下文（与 CLI preview render 同语义）
    let candidate_bar = props.candidates.as_ref().map(|items| CandidateBar {
        items: items.clone(),
        selected: Some(0),
    });
    let ctx = PreviewContext {
        device: props.device,
        width_dp: props.width_dp,
        height_dp: props.height_dp,
        scale: props.scale,
        safe_area: Default::default(),
        dark: props.dark,
        is_ascii: props.is_ascii,
        shift: props.shift,
        section: props.section.clone(),
        scheme: props.scheme.clone(),
        language: None,
        candidate_bar,
        fonts: Default::default(),
        backdrop: props.backdrop,
    };
    let mut scene = build_scene(&cfg, &ctx);
    scene.target_version = target_version
        .clone()
        .or_else(|| Some(loaded.snapshot_version.clone()));

    let hash = scene.content_hash();
    let key_count = scene.keys.len();
    let base_version = Some(loaded.snapshot_version.clone());

    // 最终调色板（气泡/按压高亮提取；与 build_scene 同 is_dark 规则）
    let is_dark = match props.dark {
        DarkMode::Dark => true,
        DarkMode::Light => false,
        DarkMode::FollowSystem => cfg.style.dark_mode == 1,
    };
    let palette = resolve_palette(&cfg, is_dark, props.scheme.as_deref());

    // section 绑定（交互状态机；无 section 时为空）
    let bindings = cfg
        .keyboard
        .sections
        .iter()
        .find(|s| s.id == props.section)
        .map(|s| s.keys.clone())
        .unwrap_or_default();

    // 键区裁切框：hit_rect 联合 + 8dp 边距（px；舞台「键盘」取景用）
    let keyboard_rect = keyboard_crop_rect(&scene, props.scale);

    // 渲染（唯一像素来源）
    let img = cache.render(&scene, None, &mut env);
    let frame = crate::frame_bgra(img);

    out(
        Some(frame),
        Some(scene),
        bindings,
        keyboard_rect,
        hash,
        key_count,
        base_version,
        Some(palette),
        env,
        cache,
        None,
    )
}

/// 键区裁切框（px）：全部 hit_rect 的联合 + 边距，夹进画布。
fn keyboard_crop_rect(
    scene: &xime_keyboard_core::KeyboardScene,
    scale: f32,
) -> Option<(u32, u32, u32, u32)> {
    const PAD_DP: f32 = 8.;
    let mut x0 = f32::MAX;
    let mut y0 = f32::MAX;
    let mut x1 = f32::MIN;
    let mut y1 = f32::MIN;
    for k in &scene.keys {
        x0 = x0.min(k.hit_rect.x);
        y0 = y0.min(k.hit_rect.y);
        x1 = x1.max(k.hit_rect.x + k.hit_rect.w);
        y1 = y1.max(k.hit_rect.y + k.hit_rect.h);
    }
    // 候选栏并入取景（独立层非键——否则 Keyboard fit 会把候选栏裁掉）
    fn union_nodes(nodes: &[xime_keyboard_core::ir::Node], acc: &mut (f32, f32, f32, f32)) {
        for n in nodes {
            match n {
                xime_keyboard_core::ir::Node::RoundedRect(r) => {
                    acc.0 = acc.0.min(r.rect.x);
                    acc.1 = acc.1.min(r.rect.y);
                    acc.2 = acc.2.max(r.rect.x + r.rect.w);
                    acc.3 = acc.3.max(r.rect.y + r.rect.h);
                }
                xime_keyboard_core::ir::Node::Text(t) => {
                    acc.0 = acc.0.min(t.rect.x);
                    acc.1 = acc.1.min(t.rect.y);
                    acc.2 = acc.2.max(t.rect.x + t.rect.w);
                    acc.3 = acc.3.max(t.rect.y + t.rect.h);
                }
                other => union_nodes(other.children(), acc),
            }
        }
    }
    if !scene.layers.candidate_bar.is_empty() {
        let mut acc = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        union_nodes(&scene.layers.candidate_bar, &mut acc);
        if acc.2 > acc.0 && acc.3 > acc.1 {
            x0 = x0.min(acc.0);
            y0 = y0.min(acc.1);
            x1 = x1.max(acc.2);
            y1 = y1.max(acc.3);
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let cw = scene.context.width_dp;
    let ch = scene.context.height_dp;
    let x = (x0 - PAD_DP).max(0.);
    let y = (y0 - PAD_DP).max(0.);
    let w = ((x1 + PAD_DP) - x).min(cw - x);
    let h = ((y1 + PAD_DP) - y).min(ch - y);
    Some((
        (x * scale).round() as u32,
        (y * scale).round() as u32,
        (w * scale).round() as u32,
        (h * scale).round() as u32,
    ))
}
