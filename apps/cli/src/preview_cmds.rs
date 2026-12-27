//! `preview` 子命令（TODO 2.4）：配置 → `KeyboardScene` → 场景 JSON / PNG / 命中图。
//!
//! 面向 AI/自动化：不依赖 GPUI，纯共享渲染器输出；`--meta` 输出元数据
//! （场景哈希、层哈希、尺寸、键数），PNG 走 `-o` 或 stdout 二进制。

use std::io::Write;
use std::path::PathBuf;

use clap::Subcommand;
use serde_json::{json, Value};
use xime_config_core::{bases, resolved};
use xime_keyboard_core::interaction::{
    BubblePalette, InputEvent, InteractionMachine, MachineOptions, PreviewMode,
};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{
    CandidateBar, DarkMode, DeviceProfile, PreviewBackdrop, PreviewContext, SafeArea, ShiftState,
};
use xime_keyboard_render::{png_bytes, render_hitmap, render_scene_with, RenderEnv, RgbaImage};
use xime_versions::Catalog;

use crate::project_cmds::{resolve_target, Target};
use crate::{CliError, Output};

/// 场景/渲染/命中图三子命令。
#[derive(Subcommand)]
pub enum PreviewCommand {
    /// 场景 JSON（SceneIR + 语义键表）
    Scene(Shared),
    /// 渲染 PNG（共享渲染器）
    Render(Shared),
    /// 命中图 PNG（键 hit_rect 编码，调试/自动化）
    Hitmap(Shared),
}

/// 模拟 backdrop 参数（与 PreviewBackdrop 对应）。
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum BackdropArg {
    None,
    Warm,
    Cool,
    Night,
}

/// 共享参数集。
#[derive(clap::Args)]
pub struct Shared {
    /// 工程目录 / yaml 文件 / `-`
    target: String,
    /// 输出文件（缺省 stdout；PNG 为二进制）
    #[arg(short, long)]
    output: Option<String>,
    /// 基座版本（缺省工程目标版本 → 内嵌兜底）
    #[arg(long)]
    base: Option<String>,
    /// 舞台宽（dp）
    #[arg(long, default_value = "360")]
    width: f32,
    /// 舞台高（dp）
    #[arg(long, default_value = "640")]
    height: f32,
    /// 设备缩放（dp → px）
    #[arg(long, default_value = "3")]
    scale: f32,
    /// 明暗（light/dark/follow-system）
    #[arg(long, default_value = "follow-system")]
    dark: String,
    /// 设备档（phone-portrait/phone-landscape/tablet/floating）
    #[arg(long, default_value = "phone-portrait")]
    device: String,
    /// section（qwerty/number/common_symbols/t9/stroke/handwriting/…）
    #[arg(long, default_value = "qwerty")]
    section: String,
    /// 候选栏内容（逗号分隔；选中第一项）
    #[arg(long)]
    candidates: Option<String>,
    /// 配色方案名（color_schemes 键）
    #[arg(long)]
    scheme: Option<String>,
    /// 语言/方案名（空格键文案等）
    #[arg(long)]
    language: Option<String>,
    /// ascii 模式（qwerty → qwerty_en）
    #[arg(long)]
    ascii: bool,
    /// shift 状态（off/single/caps）
    #[arg(long, default_value = "off")]
    shift: String,
    /// 安全区（"top,right,bottom,left" dp）
    #[arg(long)]
    safe_area: Option<String>,
    /// 字体文件（可重复；缺省扫工程根与 cwd 的 `assets/fonts`）
    #[arg(long = "font")]
    fonts: Vec<PathBuf>,
    /// 玻璃态模拟 backdrop（none/warm/cool/night）
    #[arg(long, value_enum, default_value = "none")]
    backdrop: BackdropArg,
    /// 交互状态预演（`<key>:<tap|double_tap|long_press|swipe_up|swipe_down|swipe_left|swipe_right>`）
    #[arg(long)]
    interaction: Option<String>,
    /// 输出 `--meta` JSON（尺寸/哈希/键数）
    #[arg(long)]
    meta: bool,
}

impl Shared {
    fn context(&self) -> (PreviewContext, bool) {
        let dark = match self.dark.as_str() {
            "light" => DarkMode::Light,
            "dark" => DarkMode::Dark,
            _ => DarkMode::FollowSystem,
        };
        let device = match self.device.as_str() {
            "phone-landscape" => DeviceProfile::PhoneLandscape,
            "tablet" => DeviceProfile::Tablet,
            "floating" => DeviceProfile::FloatingWindow,
            _ => DeviceProfile::PhonePortrait,
        };
        let shift = match self.shift.as_str() {
            "single" => ShiftState::Single,
            "caps" => ShiftState::Caps,
            _ => ShiftState::Off,
        };
        let safe_area = self.safe_area.as_ref().map(|s| {
            let v: Vec<f32> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            SafeArea {
                top: v.first().copied().unwrap_or(0.0),
                right: v.get(1).copied().unwrap_or(0.0),
                bottom: v.get(2).copied().unwrap_or(0.0),
                left: v.get(3).copied().unwrap_or(0.0),
            }
        });
        let ctx = PreviewContext {
            device,
            width_dp: self.width,
            height_dp: self.height,
            scale: self.scale,
            safe_area: safe_area.unwrap_or_default(),
            dark,
            is_ascii: self.ascii,
            shift,
            section: self.section.clone(),
            scheme: self.scheme.clone(),
            language: self.language.clone(),
            candidate_bar: self.candidates.as_ref().map(|c| CandidateBar {
                items: c.split(',').map(|s| s.trim().to_string()).collect(),
                selected: Some(0),
            }),
            fonts: Default::default(),
            backdrop: match self.backdrop {
                BackdropArg::Warm => PreviewBackdrop::Warm,
                BackdropArg::Cool => PreviewBackdrop::Cool,
                BackdropArg::Night => PreviewBackdrop::Night,
                BackdropArg::None => PreviewBackdrop::None,
            },
        };
        let tablet = matches!(device, DeviceProfile::Tablet);
        (ctx, tablet)
    }
}

/// 中间产物（scene 模式不渲染位图）。
struct Built {
    scene_json: Value,
    meta: Value,
    img: Option<RgbaImage>,
}

/// 配置 → 场景 → 位图。
fn build_and_render(kind: &str, shared: &Shared) -> Result<Built, CliError> {
    let tgt = resolve_target(&shared.target, None)?;
    let custom = tgt.custom_value()?;
    let catalog = Catalog::builtin();
    let target_version = tgt.target_version(None);
    let base_ref = shared.base.as_deref().or(target_version.as_deref());
    let loaded = bases::load_base(&catalog, base_ref, None)?;
    let base_value = loaded
        .to_value()
        .map_err(|e| CliError::new("parse", format!("基座解析: {e}")))?;
    let (ctx, tablet) = shared.context();
    let cfg = resolved::resolve(
        &base_value,
        &custom,
        &catalog,
        &resolved::ResolveOptions {
            target_version: target_version.clone(),
            is_tablet: tablet,
        },
    )
    .with_base_info(
        Some(loaded.snapshot_version.clone()),
        Some(loaded.sha256.clone()),
    );

    let mut scene = build_scene(&cfg, &ctx);
    scene.target_version = target_version.or_else(|| Some(loaded.snapshot_version.clone()));

    // 资源根（工程图片 themes/ 解析）+ 字体：显式 --font ?: 工程根/文件同级/cwd 的 fonts + assets/fonts
    let mut env = RenderEnv::default();
    // 资源根：工程目录 ?: yaml 同级目录（File 目标同样解析 themes/ 图片）
    match &tgt {
        Target::Project(p) => env.images.set_root(&p.dir),
        Target::File { path, .. } => {
            if let Some(parent) = path.parent() {
                env.images.set_root(parent);
            }
        }
        Target::Stdin { .. } => {}
    }
    let mut roots = shared.fonts.clone();
    if roots.is_empty() {
        match &tgt {
            Target::Project(p) => {
                roots.push(p.dir.join("fonts"));
                roots.push(p.dir.join("assets/fonts"));
            }
            Target::File { path, .. } => {
                let parent = path.parent().unwrap_or(std::path::Path::new("."));
                roots.push(parent.join("fonts"));
                roots.push(parent.join("assets/fonts"));
            }
            Target::Stdin { .. } => {
                roots.push(PathBuf::from("fonts"));
                roots.push(PathBuf::from("assets/fonts"));
            }
        }
        roots.push(PathBuf::from("assets/fonts"));
    }
    for root in &roots {
        if let Ok(entries) = std::fs::read_dir(root) {
            for e in entries.flatten() {
                let p = e.path();
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
                if matches!(ext, "ttf" | "otf" | "ttc") {
                    let _ = env.fonts.load_font_file(&p);
                }
            }
        }
    }

    let scene_json = serde_json::to_value(&scene)
        .map_err(|e| CliError::new("scene", format!("场景序列化: {e}")))?;
    let meta = json!({
        "hash": scene.content_hash(),
        "schemaVersion": scene.schema_version,
        "targetVersion": scene.target_version,
        "sizePx": [
            (scene.context.width_dp * scene.context.scale).round() as u32,
            (scene.context.height_dp * scene.context.scale).round() as u32,
        ],
        "context": {
            "widthDp": ctx.width_dp,
            "heightDp": ctx.height_dp,
            "scale": ctx.scale,
            "dark": match ctx.dark {
                DarkMode::Light => "light",
                DarkMode::Dark => "dark",
                DarkMode::FollowSystem => "follow-system",
            },
            "section": ctx.section,
            "device": shared.device,
            "ascii": ctx.is_ascii,
            "shift": match ctx.shift {
                ShiftState::Off => "off",
                ShiftState::Single => "single",
                ShiftState::Caps => "caps",
            },
        },
        "layerHashes": scene.layer_hashes(),
        "keyCount": scene.keys.len(),
    });

    // 交互状态预演（可选：按压/长按气泡/滑动提示 overlay）
    let interaction_frame = shared.interaction.as_deref().and_then(|spec| {
        let (key, gesture) = spec.rsplit_once(':')?;
        let rect = scene
            .keys
            .iter()
            .find(|k| k.key_id == key)
            .map(|k| k.hit_rect)?;
        let bindings = cfg
            .keyboard
            .sections
            .iter()
            .find(|s| s.id == ctx.section)
            .map(|s| s.keys.clone())
            .unwrap_or_default();
        let mut m = InteractionMachine::new(
            &scene,
            bindings,
            MachineOptions {
                mode: PreviewMode::Interactive,
                home_section: ctx.section.clone(),
                width_dp: ctx.width_dp,
                compact: matches!(ctx.device, DeviceProfile::PhoneLandscape),
                palette: BubblePalette {
                    bg: 0xFF_8F_73_E2,
                    text: 0xFF_FF_FF_FF,
                    selected_text: 0xFF_FF_FF_FF,
                    press_overlay: 0x33_00_00_00,
                },
                candidates: ctx
                    .candidate_bar
                    .as_ref()
                    .map(|c| c.items.clone())
                    .unwrap_or_default(),
            },
        );
        let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        let _ = m.handle(&InputEvent::PointerDown {
            x: cx,
            y: cy,
            time_ms: 0,
        });
        match gesture {
            "long_press" => {
                let _ = m.handle(&InputEvent::Tick { time_ms: 500 });
            }
            "swipe_up" => {
                let _ = m.handle(&InputEvent::PointerMove {
                    x: cx,
                    y: cy - 120.0,
                    time_ms: 0,
                });
            }
            "swipe_down" => {
                let _ = m.handle(&InputEvent::PointerMove {
                    x: cx,
                    y: cy + 120.0,
                    time_ms: 0,
                });
            }
            "swipe_left" => {
                let _ = m.handle(&InputEvent::PointerMove {
                    x: cx - 120.0,
                    y: cy,
                    time_ms: 0,
                });
            }
            "swipe_right" => {
                let _ = m.handle(&InputEvent::PointerMove {
                    x: cx + 120.0,
                    y: cy,
                    time_ms: 0,
                });
            }
            "double_tap" => {
                let _ = m.handle(&InputEvent::PointerUp {
                    x: cx,
                    y: cy,
                    time_ms: 50,
                });
                let _ = m.handle(&InputEvent::PointerDown {
                    x: cx,
                    y: cy,
                    time_ms: 100,
                });
            }
            _ => {}
        }
        Some(m.frame().clone())
    });

    let img = match kind {
        "scene" => None,
        "hitmap" => Some(render_hitmap(&scene)),
        _ => Some(render_scene_with(
            &scene,
            interaction_frame.as_ref(),
            &mut env,
        )),
    };
    Ok(Built {
        scene_json,
        meta,
        img,
    })
}

/// 入口。
pub fn run(command: PreviewCommand, json: bool) -> Result<Output, CliError> {
    let (kind, shared) = match &command {
        PreviewCommand::Scene(s) => ("scene", s),
        PreviewCommand::Render(s) => ("render", s),
        PreviewCommand::Hitmap(s) => ("hitmap", s),
    };
    let built = build_and_render(kind, shared)?;
    let png = kind != "scene";

    // PNG 写出：`-o` 恒写文件；stdout 仅非 JSON 模式写二进制（JSON 走信封）
    if let (true, Some(img)) = (png, built.img.as_ref()) {
        let bytes = png_bytes(img);
        match shared.output.as_deref() {
            None | Some("-") if !json => {
                std::io::stdout()
                    .lock()
                    .write_all(&bytes)
                    .map_err(|e| CliError::new("io", format!("stdout: {e}")))?;
            }
            Some(path) => {
                std::fs::write(path, &bytes)
                    .map_err(|e| CliError::new("io", format!("{path}: {e}")))?;
            }
            _ => {}
        }
    }

    let mut data = built.meta.clone();
    if shared.meta {
        data["meta"] = built.meta.clone();
    }
    if json {
        if png {
            if let Some(img) = built.img.as_ref() {
                data["pngBytes"] = json!(png_bytes(img).len());
            }
        }
        data["scene"] = built.scene_json.clone();
        return Ok(Output::json(data));
    }

    match kind {
        "scene" => {
            let text = serde_json::to_string_pretty(&built.scene_json)
                .map_err(|e| CliError::new("io", format!("{e}")))?;
            match shared.output.as_deref() {
                None | Some("-") => Ok(Output { data, text }),
                Some(path) => {
                    std::fs::write(path, &text)
                        .map_err(|e| CliError::new("io", format!("{path}: {e}")))?;
                    Ok(Output {
                        data,
                        text: format!("场景 → {path}"),
                    })
                }
            }
        }
        _ => {
            let path = shared.output.as_deref().unwrap_or("<stdout>");
            let img = built.img.as_ref().expect("rendered");
            let stdout = shared.output.as_deref().is_none_or(|o| o == "-");
            let dest = if stdout { "<stdout>" } else { path };
            Ok(Output {
                data,
                text: format!(
                    "{kind} → {dest}（{}×{}px，键 {}）",
                    img.width(),
                    img.height(),
                    built.meta["keyCount"]
                ),
            })
        }
    }
}
