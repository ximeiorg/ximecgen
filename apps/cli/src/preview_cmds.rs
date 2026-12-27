//! `preview` 子命令（TODO 2.4）：配置 → `KeyboardScene` → 场景 JSON / PNG / 命中图；
//! `interact` 事件脚本回放（计划 §4.4/§5 M3）：逐事件驱动 `InteractionMachine`，
//! 逐步状态摘要 + 可选每步 PNG/hitmap/scene。
//!
//! 面向 AI/自动化：不依赖 GPUI，纯共享渲染器输出；`--meta` 输出元数据
//! （场景哈希、层哈希、尺寸、键数），PNG 走 `-o` 或 stdout 二进制。

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Subcommand;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use xime_config_core::gesture::KeyBinding;
use xime_config_core::resolved::ResolvedConfig;
use xime_config_core::{bases, resolved};
use xime_keyboard_core::interaction::{
    BubblePalette, Command, InputEvent, InteractionFrame, InteractionMachine, MachineOptions,
    PreviewMode,
};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::layout::geometry::{
    LONG_PRESS_MS, SWIPE_THRESHOLD_COMPACT_DP, SWIPE_THRESHOLD_COMPACT_HORIZONTAL_DP,
    SWIPE_THRESHOLD_DP, VERTICAL_DOMINANCE,
};
use xime_keyboard_core::{
    ir::Node, CandidateBar, DarkMode, DeviceProfile, KeyboardScene, PreviewBackdrop,
    PreviewContext, SafeArea, ShiftState,
};
use xime_keyboard_render::{png_bytes, render_hitmap, render_scene_with, RenderEnv, RgbaImage};
use xime_versions::Catalog;

use crate::project_cmds::{resolve_target, Target};
use crate::{read_source, CliError, Output};

/// 场景/渲染/命中图/交互回放四子命令。
#[derive(Subcommand)]
pub enum PreviewCommand {
    /// 场景 JSON（SceneIR + 语义键表）
    Scene(Shared),
    /// 渲染 PNG（共享渲染器）
    Render(Shared),
    /// 命中图 PNG（键 hit_rect 编码，调试/自动化）
    Hitmap(Shared),
    /// 交互回放（事件脚本驱动状态机，逐步状态摘要/可选每步产物）
    Interact(InteractArgs),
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

/// 已解析配置（目标 + resolved + 基座信息；preview 族共用）。
struct Loaded {
    tgt: Target,
    cfg: ResolvedConfig,
    target_version: Option<String>,
    base_version: Option<String>,
}

/// 目标 → resolved 配置（基座加载 + 合并；scene/render/hitmap/interact 共用）。
fn load_config(target: &str, base: Option<&str>, is_tablet: bool) -> Result<Loaded, CliError> {
    let tgt = resolve_target(target, None)?;
    let custom = tgt.custom_value()?;
    let catalog = Catalog::builtin();
    let target_version = tgt.target_version(None);
    let base_ref = base.or(target_version.as_deref());
    let loaded = bases::load_base(&catalog, base_ref, None)?;
    let base_value = loaded
        .to_value()
        .map_err(|e| CliError::new("parse", format!("基座解析: {e}")))?;
    let cfg = resolved::resolve(
        &base_value,
        &custom,
        &catalog,
        &resolved::ResolveOptions {
            target_version: target_version.clone(),
            is_tablet,
        },
    )
    .with_base_info(
        Some(loaded.snapshot_version.clone()),
        Some(loaded.sha256.clone()),
    );
    Ok(Loaded {
        tgt,
        cfg,
        target_version,
        base_version: Some(loaded.snapshot_version.clone()),
    })
}

/// 渲染环境（资源根 + 字体加载；显式 --font ?: 工程根/文件同级/cwd 的 fonts + assets/fonts）。
fn build_render_env(tgt: &Target, fonts: &[PathBuf]) -> RenderEnv {
    let mut env = RenderEnv::default();
    // 资源根：工程目录 ?: yaml 同级目录（File 目标同样解析 themes/ 图片）
    match tgt {
        Target::Project(p) => env.images.set_root(&p.dir),
        Target::File { path, .. } => {
            if let Some(parent) = path.parent() {
                env.images.set_root(parent);
            }
        }
        Target::Stdin { .. } => {}
    }
    let mut roots = fonts.to_vec();
    if roots.is_empty() {
        match tgt {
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
        // `--font` 显式传**文件**（可重复）；自动扫描根为目录
        if root.is_file() {
            let ext = root.extension().and_then(|e| e.to_str()).unwrap_or("");
            if matches!(ext, "ttf" | "otf" | "ttc") {
                let _ = env.fonts.load_font_file(root);
            }
            continue;
        }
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
    env
}

/// section 绑定表（交互状态机；无 section 时为空）。
fn section_bindings(cfg: &ResolvedConfig, section: &str) -> BTreeMap<String, KeyBinding> {
    cfg.keyboard
        .sections
        .iter()
        .find(|s| s.id == section)
        .map(|s| s.keys.clone())
        .unwrap_or_default()
}

/// 交互机器缺省配色（气泡/按压高亮；与单步 --interaction 同值）。
fn interact_palette() -> BubblePalette {
    BubblePalette {
        bg: 0xFF_8F_73_E2,
        text: 0xFF_FF_FF_FF,
        selected_text: 0xFF_FF_FF_FF,
        press_overlay: 0x33_00_00_00,
    }
}

/// 配置 → 场景 → 位图。
fn build_and_render(kind: &str, shared: &Shared) -> Result<Built, CliError> {
    let (ctx, tablet) = shared.context();
    let loaded = load_config(&shared.target, shared.base.as_deref(), tablet)?;
    let mut scene = build_scene(&loaded.cfg, &ctx);
    // 统一规则（与桌面/WASM 同）：显式版本 ?: 快照版本——`latest` 是请求
    // 记号非版本号，进场景会让同配置跨端哈希不一致
    scene.target_version = loaded
        .target_version
        .clone()
        .filter(|t| t != "latest")
        .or_else(|| loaded.base_version.clone());

    let mut env = build_render_env(&loaded.tgt, &shared.fonts);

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
        let bindings = section_bindings(&loaded.cfg, &ctx.section);
        let mut m = InteractionMachine::new(
            &scene,
            bindings,
            MachineOptions {
                mode: PreviewMode::Interactive,
                home_section: ctx.section.clone(),
                width_dp: ctx.width_dp,
                compact: matches!(ctx.device, DeviceProfile::PhoneLandscape),
                palette: interact_palette(),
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
    if let PreviewCommand::Interact(args) = &command {
        return run_interact(args, json);
    }
    let (kind, shared) = match &command {
        PreviewCommand::Scene(s) => ("scene", s),
        PreviewCommand::Render(s) => ("render", s),
        PreviewCommand::Hitmap(s) => ("hitmap", s),
        PreviewCommand::Interact(_) => unreachable!("interact 已在上方分流"),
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

// ── preview interact（事件脚本回放，计划 §4.4/§5 M3）──

/// 事件脚本 schema 版本（`ximecgen.preview/1`）。
const INTERACT_SCRIPT_SCHEMA: &str = "ximecgen.preview/1";

/// interact 参数（事件脚本 + 覆盖项；缺省设备/明暗读 settings）。
#[derive(clap::Args)]
pub struct InteractArgs {
    /// 工程目录 / yaml 文件 / `-`
    target: String,
    /// 事件脚本 JSON（文件路径或 `-` stdin；schema `ximecgen.preview/1`）
    #[arg(long)]
    events: String,
    /// 每步产物目录（覆盖脚本 output.dir；step-NN.png 等）
    #[arg(long)]
    out_dir: Option<PathBuf>,
    /// 基座版本（缺省工程目标版本 → 内嵌兜底）
    #[arg(long)]
    base: Option<String>,
    /// 设备档（覆盖脚本与 settings.default_device）
    #[arg(long)]
    device: Option<String>,
    /// section（覆盖脚本）
    #[arg(long)]
    section: Option<String>,
    /// 明暗 light/dark/follow-system（覆盖脚本与 settings.appearance）
    #[arg(long)]
    dark: Option<String>,
    /// 舞台宽 dp（覆盖脚本）
    #[arg(long)]
    width: Option<f32>,
    /// 舞台高 dp（覆盖脚本）
    #[arg(long)]
    height: Option<f32>,
    /// 设备缩放（覆盖脚本）
    #[arg(long)]
    scale: Option<f32>,
    /// 字体文件（可重复；缺省扫工程根与 cwd 的 `assets/fonts`）
    #[arg(long = "font")]
    fonts: Vec<PathBuf>,
}

/// 脚本上下文（全部可选；缺省依次取 settings → 内置默认）。
#[derive(Debug, Default, Deserialize)]
struct ScriptContext {
    #[serde(default)]
    device: Option<String>,
    #[serde(default)]
    section: Option<String>,
    #[serde(default)]
    dark: Option<ScriptDark>,
    #[serde(default)]
    scheme: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    width_dp: Option<f32>,
    #[serde(default)]
    height_dp: Option<f32>,
    #[serde(default)]
    scale: Option<f32>,
    #[serde(default)]
    ascii: Option<bool>,
    #[serde(default)]
    shift: Option<String>,
    #[serde(default)]
    candidates: Option<Vec<String>>,
    #[serde(default)]
    safe_area: Option<[f32; 4]>,
    #[serde(default)]
    backdrop: Option<String>,
}

/// `dark`：bool（false=light）或字符串（light/dark/follow-system）。
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ScriptDark {
    Bool(bool),
    Str(String),
}

/// 脚本 `output` 块（逐步产物选项；camelCase 与计划 §7.3 一致）。
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScriptOutput {
    /// 逐步产物开关。
    #[serde(default)]
    per_step: bool,
    /// 每步渲染 PNG → `step-NN.png`。
    #[serde(default)]
    png: bool,
    /// 每步命中图 → `step-NN-hitmap.png`。
    #[serde(default)]
    hitmap: bool,
    /// 每步场景 JSON → `step-NN-scene.json`。
    #[serde(default)]
    scene: bool,
    /// 产物目录（CLI `--out-dir` 覆盖）。
    #[serde(default)]
    dir: Option<PathBuf>,
}

/// 事件脚本（`ximecgen.preview/1`；裸事件数组 = 仅 events）。
#[derive(Debug, Deserialize)]
struct Script {
    #[serde(default = "default_script_schema", rename = "schemaVersion")]
    schema_version: String,
    #[serde(default)]
    context: ScriptContext,
    /// 逐个解析（错误 path 定位到事件下标）。
    #[serde(default)]
    events: Vec<Value>,
    #[serde(default)]
    output: ScriptOutput,
}

fn default_script_schema() -> String {
    INTERACT_SCRIPT_SCHEMA.into()
}

/// 脚本事件：指针级（down/move/up/cancel/tick + 手势合成）与命令级
/// （镜像 `Command` 闭集；`preview interact` 直接注入，不经指针）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ScriptEvent {
    /// 点按（down+up；300ms 窗口内同键二次 tap 走 double_tap 绑定）。
    Tap {
        key: String,
    },
    /// 双击。
    DoubleTap {
        key: String,
    },
    /// 长按（缺省 420ms 触发；`item` 抬考前滑选气泡项）。
    LongPress {
        key: String,
        #[serde(default)]
        ms: Option<u64>,
        #[serde(default)]
        item: Option<usize>,
    },
    /// 方向滑动（`to` 键中心差或显式 direction；位移 ≥2×阈值保证 committed）。
    Swipe {
        #[serde(default, alias = "key")]
        from: Option<String>,
        #[serde(default)]
        to: Option<String>,
        #[serde(default)]
        direction: Option<String>,
    },
    /// 拖曳至 `to` 键中心（气泡选中语义）。
    Slide {
        from: String,
        to: String,
    },
    /// 仅按压（观察按压态/动画）。
    Down {
        key: String,
    },
    /// 按压中移动（`to` 键中心或显式 x/y）。
    Move {
        #[serde(default)]
        to: Option<String>,
        #[serde(default)]
        x: Option<f32>,
        #[serde(default)]
        y: Option<f32>,
    },
    /// 抬考前次位置（手势提交）。
    Up,
    /// 取消按压。
    Cancel,
    /// 推进长按计时。
    Tick {
        ms: u64,
    },
    /// 清空输出（撤回缓冲）。
    ClearAll,
    /// 撤回清空。
    UndoClear,
    /// 删除输出尾部字符（缺省 1）。
    Delete {
        #[serde(default)]
        count: Option<u32>,
    },
    /// 上屏文本。
    Commit {
        text: String,
    },
    /// 候选选择（0 起；越界退化空格）。
    SelectCandidate {
        index: usize,
    },
    /// 重复空格（缺省 5）。
    RepeatSpace {
        #[serde(default)]
        times: Option<u32>,
    },
    /// 光标移动。
    MoveCursor {
        delta: i32,
    },
    /// 循环方案。
    CycleSchema,
    /// Shift 单击切换。
    ShiftToggle,
    /// Shift 锁定大写。
    ShiftCaps,
    /// ascii 切换。
    AsciiToggle,
    /// 切面板（场景重建）。
    Panel {
        section: String,
    },
    /// UI 路由（emoji/symbol/voice/ime_picker）。
    Route {
        route: String,
    },
    /// 仅发 PressKey 命令（编辑态选中）。
    PressKey {
        key: String,
    },
    /// 编辑器菜单动作（输出区/预览剪贴板；select_all/copy/cut/paste/undo/redo/repeat）。
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Repeat,
}

/// 已知事件类型（错误提示用；与 [`ScriptEvent`] 变体一致）。
const EVENT_TYPES: &[&str] = &[
    "tap",
    "double_tap",
    "long_press",
    "swipe",
    "slide",
    "down",
    "move",
    "up",
    "cancel",
    "tick",
    "clear_all",
    "undo_clear",
    "delete",
    "commit",
    "select_candidate",
    "repeat_space",
    "move_cursor",
    "cycle_schema",
    "shift_toggle",
    "shift_caps",
    "ascii_toggle",
    "panel",
    "route",
    "press_key",
    "select_all",
    "copy",
    "cut",
    "paste",
    "undo",
    "redo",
    "repeat",
];

/// 事件逐个解析：type 白名单 + 结构校验，错误 path 指到事件下标。
fn parse_script_event(index: usize, value: &Value) -> Result<ScriptEvent, CliError> {
    let path = format!("events[{index}]");
    let Some(kind) = value.get("type").and_then(|t| t.as_str()) else {
        return Err(CliError::new("bad-event", format!("{path}: 缺少 type"))
            .with_path(format!("{path}.type")));
    };
    if !EVENT_TYPES.contains(&kind) {
        return Err(
            CliError::new("unknown-event", format!("{path}: 未知事件类型「{kind}」"))
                .with_path(format!("{path}.type"))
                .with_hint(format!("已知类型：{}", EVENT_TYPES.join(" / "))),
        );
    }
    serde_json::from_value(value.clone())
        .map_err(|e| CliError::new("bad-event", format!("{path}（{kind}）: {e}")).with_path(&path))
}

/// 预览相关设置（`$XIMECGEN_HOME/settings.json`；桌面 `AppSettings` 同键名）。
#[derive(Debug, Deserialize)]
struct PreviewSettings {
    #[serde(default = "default_setting_device")]
    default_device: String,
    #[serde(default = "default_setting_appearance")]
    appearance: String,
}

fn default_setting_device() -> String {
    "phone-portrait".into()
}
fn default_setting_appearance() -> String {
    "light".into()
}

/// 读设置（缺失/损坏 → 默认；`XIMECGEN_HOME` 隔离可测）。
fn load_preview_settings() -> PreviewSettings {
    xime_workspace::paths::XimeHome::detect()
        .and_then(|home| std::fs::read_to_string(home.settings()).ok())
        .and_then(|text| serde_json::from_str::<PreviewSettings>(&text).ok())
        .unwrap_or(PreviewSettings {
            default_device: default_setting_device(),
            appearance: default_setting_appearance(),
        })
}

/// Shift 状态名。
fn shift_name(s: ShiftState) -> &'static str {
    match s {
        ShiftState::Off => "off",
        ShiftState::Single => "single",
        ShiftState::Caps => "caps",
    }
}

/// 合并上下文：CLI 显式参数 > 脚本 context > settings > 内置默认。
/// 返回（PreviewContext, 回显 JSON）。
fn merge_context(
    script: &ScriptContext,
    cli: &InteractArgs,
    settings: &PreviewSettings,
) -> Result<(PreviewContext, Value), CliError> {
    // 设备档
    let device_name = cli
        .device
        .clone()
        .or_else(|| script.device.clone())
        .unwrap_or_else(|| settings.default_device.clone());
    let device = match device_name.as_str() {
        "phone-portrait" => DeviceProfile::PhonePortrait,
        "phone-landscape" => DeviceProfile::PhoneLandscape,
        "tablet" => DeviceProfile::Tablet,
        "floating" => DeviceProfile::FloatingWindow,
        _ => {
            return Err(
                CliError::new("bad-context", format!("未知设备档「{device_name}」"))
                    .with_path("context.device")
                    .with_hint("phone-portrait / phone-landscape / tablet / floating"),
            )
        }
    };
    // 明暗：CLI > 脚本（bool 或字符串）> settings.appearance（system → follow-system）
    let dark_name = match cli.dark.clone().or_else(|| {
        script.dark.as_ref().map(|d| match d {
            ScriptDark::Bool(b) => if *b { "dark" } else { "light" }.to_string(),
            ScriptDark::Str(s) => s.clone(),
        })
    }) {
        Some(d) => d,
        None => match settings.appearance.as_str() {
            "dark" => "dark".to_string(),
            "light" => "light".to_string(),
            _ => "follow-system".to_string(),
        },
    };
    let dark = match dark_name.as_str() {
        "light" => DarkMode::Light,
        "dark" => DarkMode::Dark,
        "follow-system" => DarkMode::FollowSystem,
        _ => {
            return Err(
                CliError::new("bad-context", format!("未知明暗「{dark_name}」"))
                    .with_path("context.dark")
                    .with_hint("light / dark / follow-system"),
            )
        }
    };
    let section = cli
        .section
        .clone()
        .or_else(|| script.section.clone())
        .unwrap_or_else(|| "qwerty".into());
    let width = cli.width.or(script.width_dp).unwrap_or(360.0);
    let height = cli.height.or(script.height_dp).unwrap_or(640.0);
    let scale = cli.scale.or(script.scale).unwrap_or(3.0);
    let shift = match script.shift.as_deref() {
        None => ShiftState::Off,
        Some("off") => ShiftState::Off,
        Some("single") => ShiftState::Single,
        Some("caps") => ShiftState::Caps,
        Some(s) => {
            return Err(CliError::new("bad-context", format!("未知 shift「{s}」"))
                .with_path("context.shift")
                .with_hint("off / single / caps"))
        }
    };
    let backdrop_name = script.backdrop.as_deref().unwrap_or("none");
    let backdrop = match backdrop_name {
        "none" => PreviewBackdrop::None,
        "warm" => PreviewBackdrop::Warm,
        "cool" => PreviewBackdrop::Cool,
        "night" => PreviewBackdrop::Night,
        _ => {
            return Err(
                CliError::new("bad-context", format!("未知 backdrop「{backdrop_name}」"))
                    .with_path("context.backdrop")
                    .with_hint("none / warm / cool / night"),
            )
        }
    };
    let safe_area = script
        .safe_area
        .map(|v| SafeArea {
            top: v[0],
            right: v[1],
            bottom: v[2],
            left: v[3],
        })
        .unwrap_or_default();
    let ascii = script.ascii.unwrap_or(false);
    let ctx = PreviewContext {
        device,
        width_dp: width,
        height_dp: height,
        scale,
        safe_area,
        dark,
        is_ascii: ascii,
        shift,
        section: section.clone(),
        scheme: script.scheme.clone(),
        language: script.language.clone(),
        candidate_bar: script.candidates.as_ref().map(|items| CandidateBar {
            items: items.clone(),
            selected: Some(0),
        }),
        fonts: Default::default(),
        backdrop,
    };
    let echo = json!({
        "device": device_name,
        "section": section,
        "dark": dark_name,
        "widthDp": width,
        "heightDp": height,
        "scale": scale,
        "scheme": script.scheme,
        "language": script.language,
        "ascii": ascii,
        "shift": shift_name(shift),
        "candidates": script.candidates,
        "safeArea": [safe_area.top, safe_area.right, safe_area.bottom, safe_area.left],
        "backdrop": backdrop_name,
    });
    Ok((ctx, echo))
}

/// 气泡项中心（tick 后帧 overlay 中的 BubbleNode；`long_press.item` 滑选用）。
fn bubble_item_center(frame: &InteractionFrame, idx: usize) -> Option<(f32, f32)> {
    frame.overlays.iter().find_map(|n| match n {
        Node::Bubble(b) => b
            .items
            .get(idx)
            .map(|i| (i.rect.x + i.rect.w / 2.0, i.rect.y + i.rect.h / 2.0)),
        _ => None,
    })
}

/// swipe 目标点：from 中心沿主方向（`to` 键中心差或显式 direction）位移；
/// 距离至少 2×阈值（保证 committed），`to` 更远取更远距离。
fn swipe_point(
    from: (f32, f32),
    to: Option<(f32, f32)>,
    direction: Option<&str>,
    compact: bool,
    path: &str,
) -> Result<(f32, f32), CliError> {
    let tv = if compact {
        SWIPE_THRESHOLD_COMPACT_DP
    } else {
        SWIPE_THRESHOLD_DP
    };
    let th = if compact {
        SWIPE_THRESHOLD_COMPACT_HORIZONTAL_DP
    } else {
        SWIPE_THRESHOLD_DP
    };
    // 方向：to 键中心差（机器规则：|dy| > |dx|×1.1 为纵向）或显式 direction
    let dir: String = match direction {
        Some(d) => d.to_string(),
        None => {
            let (tx, ty) = to.ok_or_else(|| {
                CliError::new("bad-event", "swipe 需要 to 或 direction").with_path(path)
            })?;
            let dx = tx - from.0;
            let dy = ty - from.1;
            if dy.abs() > dx.abs() * VERTICAL_DOMINANCE {
                if dy < 0.0 {
                    "up"
                } else {
                    "down"
                }
            } else if dx < 0.0 {
                "left"
            } else {
                "right"
            }
            .to_string()
        }
    };
    let (ux, uy, thresh) = match dir.as_str() {
        "up" => (0.0, -1.0, tv),
        "down" => (0.0, 1.0, tv),
        "left" => (-1.0, 0.0, th),
        "right" => (1.0, 0.0, th),
        _ => {
            return Err(CliError::new("bad-event", format!("未知滑动方向「{dir}」"))
                .with_path(format!("{path}.direction"))
                .with_hint("up / down / left / right"))
        }
    };
    let dist = match to {
        Some((tx, ty)) => (tx - from.0).hypot(ty - from.1).max(2.0 * thresh),
        None => 2.0 * thresh,
    };
    Ok((from.0 + ux * dist, from.1 + uy * dist))
}

/// 事件脚本回放运行器（scene/machine/clock/产物环境；视图变化重建承接状态）。
struct InteractRunner {
    cfg: ResolvedConfig,
    target_version: Option<String>,
    /// back 键返回的宿主 section（初始 section）。
    home_section: String,
    ctx: PreviewContext,
    scene: KeyboardScene,
    bindings: BTreeMap<String, KeyBinding>,
    machine: InteractionMachine,
    candidates: Vec<String>,
    /// 最近 SwitchRoute 路由（状态机不记忆，宿主跟踪）。
    route: Option<String>,
    /// 合成时钟（ms）。
    clock: u64,
    /// 上次指针位置（raw up 用）。
    last_pos: (f32, f32),
    env: RenderEnv,
}

impl InteractRunner {
    fn new(loaded: Loaded, ctx: PreviewContext, candidates: Vec<String>, env: RenderEnv) -> Self {
        let scene = Self::build_scene(&loaded.cfg, &ctx, &loaded.target_version);
        let bindings = section_bindings(&loaded.cfg, &ctx.section);
        let machine = InteractionMachine::new(
            &scene,
            bindings.clone(),
            MachineOptions {
                mode: PreviewMode::Interactive,
                home_section: ctx.section.clone(),
                width_dp: ctx.width_dp,
                compact: matches!(ctx.device, DeviceProfile::PhoneLandscape),
                palette: interact_palette(),
                candidates: candidates.clone(),
            },
        );
        Self {
            home_section: ctx.section.clone(),
            cfg: loaded.cfg,
            target_version: loaded.target_version,
            ctx,
            scene,
            bindings,
            machine,
            candidates,
            route: None,
            clock: 0,
            last_pos: (0.0, 0.0),
            env,
        }
    }

    fn build_scene(
        cfg: &ResolvedConfig,
        ctx: &PreviewContext,
        target_version: &Option<String>,
    ) -> KeyboardScene {
        let mut scene = build_scene(cfg, ctx);
        scene.target_version = target_version.clone();
        scene
    }

    /// 视图变化（面板/ascii/shift）后重建：新场景 + 新绑定，机器状态承接。
    fn rebuild(&mut self) {
        self.scene = Self::build_scene(&self.cfg, &self.ctx, &self.target_version);
        self.bindings = section_bindings(&self.cfg, &self.ctx.section);
        let state = self.machine.state().clone();
        let mut m = InteractionMachine::new(
            &self.scene,
            self.bindings.clone(),
            MachineOptions {
                mode: PreviewMode::Interactive,
                home_section: self.home_section.clone(),
                width_dp: self.ctx.width_dp,
                compact: matches!(self.ctx.device, DeviceProfile::PhoneLandscape),
                palette: interact_palette(),
                candidates: self.candidates.clone(),
            },
        );
        m.set_state(state);
        self.machine = m;
    }

    fn handle(&mut self, ev: &InputEvent) {
        let _ = self.machine.handle(ev);
    }

    fn down(&mut self, x: f32, y: f32, t: u64) {
        self.handle(&InputEvent::PointerDown { x, y, time_ms: t });
    }

    fn up(&mut self, x: f32, y: f32, t: u64) {
        self.handle(&InputEvent::PointerUp { x, y, time_ms: t });
    }

    /// 键中心（未知键 → 结构化错误，path 指到事件字段）。
    fn center(&self, key: &str, path: &str) -> Result<(f32, f32), CliError> {
        self.scene
            .keys
            .iter()
            .find(|k| k.key_id == key)
            .map(|k| {
                (
                    k.hit_rect.x + k.hit_rect.w / 2.0,
                    k.hit_rect.y + k.hit_rect.h / 2.0,
                )
            })
            .ok_or_else(|| {
                CliError::new(
                    "unknown-key",
                    format!(
                        "键「{key}」不在 section「{}」（{} 键）",
                        self.scene.context.section,
                        self.scene.keys.len()
                    ),
                )
                .with_path(format!("{path}.key"))
                .with_hint("可用键 id 见 `xcg preview scene <target>` 的 keys[].key_id")
            })
    }

    /// 单事件驱动：指针级喂 InputEvent；命令级 apply_command。
    #[allow(dead_code)]
    fn _unused_marker() {}
    fn apply_event(&mut self, ev: &ScriptEvent, path: &str) -> Result<(), CliError> {
        let t = self.clock;
        match ev {
            ScriptEvent::Tap { key } => {
                let (x, y) = self.center(key, path)?;
                self.down(x, y, t);
                self.up(x, y, t + 70);
                self.last_pos = (x, y);
                self.clock = t + 120;
            }
            ScriptEvent::DoubleTap { key } => {
                let (x, y) = self.center(key, path)?;
                self.down(x, y, t);
                self.up(x, y, t + 60);
                self.down(x, y, t + 150);
                self.up(x, y, t + 220);
                self.last_pos = (x, y);
                self.clock = t + 320;
            }
            ScriptEvent::LongPress { key, ms, item } => {
                let (x, y) = self.center(key, path)?;
                let hold = ms.unwrap_or(LONG_PRESS_MS + 20);
                self.down(x, y, t);
                self.handle(&InputEvent::Tick { time_ms: t + hold });
                let mut pos = (x, y);
                if let Some(idx) = item {
                    if let Some(pt) = bubble_item_center(self.machine.frame(), *idx) {
                        self.handle(&InputEvent::PointerMove {
                            x: pt.0,
                            y: pt.1,
                            time_ms: t + hold + 10,
                        });
                        pos = pt;
                    }
                }
                self.up(pos.0, pos.1, t + hold + 40);
                self.last_pos = pos;
                self.clock = t + hold + 100;
            }
            ScriptEvent::Swipe {
                from,
                to,
                direction,
            } => {
                let key = from.as_deref().ok_or_else(|| {
                    CliError::new("bad-event", "swipe 缺少 from（或 key）").with_path(path)
                })?;
                let (fx, fy) = self.center(key, &format!("{path}.from"))?;
                let to_pt = match to.as_deref() {
                    Some(k) => Some(self.center(k, &format!("{path}.to"))?),
                    None => None,
                };
                let compact = matches!(self.ctx.device, DeviceProfile::PhoneLandscape);
                let (mx, my) = swipe_point((fx, fy), to_pt, direction.as_deref(), compact, path)?;
                self.down(fx, fy, t);
                self.handle(&InputEvent::PointerMove {
                    x: mx,
                    y: my,
                    time_ms: t + 50,
                });
                self.up(mx, my, t + 90);
                self.last_pos = (mx, my);
                self.clock = t + 140;
            }
            ScriptEvent::Slide { from, to } => {
                let (fx, fy) = self.center(from, &format!("{path}.from"))?;
                let (tx, ty) = self.center(to, &format!("{path}.to"))?;
                self.down(fx, fy, t);
                self.handle(&InputEvent::PointerMove {
                    x: tx,
                    y: ty,
                    time_ms: t + 50,
                });
                self.up(tx, ty, t + 90);
                self.last_pos = (tx, ty);
                self.clock = t + 140;
            }
            ScriptEvent::Down { key } => {
                let (x, y) = self.center(key, path)?;
                self.down(x, y, t);
                self.last_pos = (x, y);
                self.clock = t + 1;
            }
            ScriptEvent::Move { to, x, y } => {
                let (mx, my) = match (x, y) {
                    (Some(x), Some(y)) => (*x, *y),
                    _ => {
                        let k = to.as_deref().ok_or_else(|| {
                            CliError::new("bad-event", "move 需要 to 或 x/y").with_path(path)
                        })?;
                        self.center(k, path)?
                    }
                };
                self.handle(&InputEvent::PointerMove {
                    x: mx,
                    y: my,
                    time_ms: t,
                });
                self.last_pos = (mx, my);
                self.clock = t + 1;
            }
            ScriptEvent::Up => {
                let (x, y) = self.last_pos;
                self.up(x, y, t);
                self.clock = t + 100;
            }
            ScriptEvent::Cancel => {
                self.handle(&InputEvent::PointerCancel);
                self.clock = t + 1;
            }
            ScriptEvent::Tick { ms } => {
                self.clock = t + ms;
                self.handle(&InputEvent::Tick {
                    time_ms: self.clock,
                });
            }
            ScriptEvent::ClearAll => self.machine.apply_command(&Command::ClearAll),
            ScriptEvent::UndoClear => self.machine.apply_command(&Command::UndoClear),
            ScriptEvent::Delete { count } => self.machine.apply_command(&Command::Delete {
                count: count.unwrap_or(1),
            }),
            ScriptEvent::Commit { text } => self
                .machine
                .apply_command(&Command::CommitText { text: text.clone() }),
            ScriptEvent::SelectCandidate { index } => self
                .machine
                .apply_command(&Command::SelectCandidate { index: *index }),
            ScriptEvent::RepeatSpace { times } => {
                self.machine.apply_command(&Command::RepeatSpace {
                    times: times.unwrap_or(5),
                })
            }
            ScriptEvent::MoveCursor { delta } => self
                .machine
                .apply_command(&Command::MoveCursor { delta: *delta }),
            ScriptEvent::CycleSchema => self.machine.apply_command(&Command::CycleSchema),
            ScriptEvent::ShiftToggle => self.machine.apply_command(&Command::ShiftSingle),
            ScriptEvent::ShiftCaps => self.machine.apply_command(&Command::ShiftCaps),
            ScriptEvent::AsciiToggle => self.machine.apply_command(&Command::ToggleAscii),
            ScriptEvent::Panel { section } => self.machine.apply_command(&Command::SetPanel {
                section: section.clone(),
            }),
            ScriptEvent::Route { route } => self.machine.apply_command(&Command::SwitchRoute {
                route: route.clone(),
            }),
            ScriptEvent::PressKey { key } => self.machine.apply_command(&Command::PressKey {
                key_id: key.clone(),
            }),
            ScriptEvent::SelectAll => self.machine.apply_command(&Command::SelectAll),
            ScriptEvent::Copy => self.machine.apply_command(&Command::Copy),
            ScriptEvent::Cut => self.machine.apply_command(&Command::Cut),
            ScriptEvent::Paste => self.machine.apply_command(&Command::Paste),
            ScriptEvent::Undo => self.machine.apply_command(&Command::Undo),
            ScriptEvent::Redo => self.machine.apply_command(&Command::Redo),
            ScriptEvent::Repeat => self.machine.apply_command(&Command::Repeat),
        }
        Ok(())
    }

    /// 步骤摘要（面板/Shift/ascii/路由/输出/选中键/按压态/气泡/候选/键视觉态/场景哈希）。
    fn summarize(&self, index: usize, ev: &ScriptEvent, cmds: &[Command]) -> Value {
        let frame = self.machine.frame();
        let state = self.machine.state();
        let bubble = frame.overlays.iter().find_map(|n| match n {
            Node::Bubble(b) => Some(b),
            _ => None,
        });
        json!({
            "index": index,
            "event": ev,
            "commands": cmds,
            // §7.3 状态摘要字段：section/track/shift/candidates/output/bubble/selectedKey
            "section": state.section,
            "track": self.route,
            "shift": shift_name(state.shift),
            "ascii": state.is_ascii,
            "candidates": self.candidates,
            "output": state.output,
            "selectAll": state.select_all,
            "selectedKey": state.selected_key,
            "pressing": self.machine.pressing(),
            "pressedKey": frame.key_states.iter()
                .find(|k| k.visual == xime_keyboard_core::KeyVisualState::Pressed)
                .map(|k| k.key_id.clone()),
            "bubble": bubble.map(|b| json!({
                "anchor": b.anchor_key,
                "items": b.items.iter().map(|i| &i.label).collect::<Vec<_>>(),
                "selected": b.selected,
            })),
            "keyStates": frame.key_states,
            "animation": frame.animation,
            "sceneHash": self.scene.content_hash(),
        })
    }

    /// 每步产物（perStep + dir）：png/hitmap/scene + meta 摘要。
    fn write_step(
        &mut self,
        index: usize,
        summary: &Value,
        out: &ScriptOutput,
        dir: &Path,
    ) -> Result<Vec<String>, CliError> {
        std::fs::create_dir_all(dir)
            .map_err(|e| CliError::new("io", format!("{}: {e}", dir.display())))?;
        let nn = format!("{index:02}");
        let mut written = Vec::new();
        if out.png {
            let frame = self.machine.frame().clone();
            let img = render_scene_with(&self.scene, Some(&frame), &mut self.env);
            let path = dir.join(format!("step-{nn}.png"));
            std::fs::write(&path, png_bytes(&img))
                .map_err(|e| CliError::new("io", format!("{}: {e}", path.display())))?;
            written.push(path.display().to_string());
        }
        if out.hitmap {
            let img = render_hitmap(&self.scene);
            let path = dir.join(format!("step-{nn}-hitmap.png"));
            std::fs::write(&path, png_bytes(&img))
                .map_err(|e| CliError::new("io", format!("{}: {e}", path.display())))?;
            written.push(path.display().to_string());
        }
        if out.scene {
            let value = serde_json::to_value(&self.scene)
                .map_err(|e| CliError::new("scene", format!("场景序列化: {e}")))?;
            let path = dir.join(format!("step-{nn}-scene.json"));
            let text = serde_json::to_string_pretty(&value)
                .map_err(|e| CliError::new("io", format!("{e}")))?;
            std::fs::write(&path, text)
                .map_err(|e| CliError::new("io", format!("{}: {e}", path.display())))?;
            written.push(path.display().to_string());
        }
        // 步骤摘要恒写（meta.stepNN.json，计划 §7.3 命名）
        let path = dir.join(format!("meta.step{nn}.json"));
        let text = serde_json::to_string_pretty(summary)
            .map_err(|e| CliError::new("io", format!("{e}")))?;
        std::fs::write(&path, text)
            .map_err(|e| CliError::new("io", format!("{}: {e}", path.display())))?;
        written.push(path.display().to_string());
        Ok(written)
    }
}

/// 事件短标签（文本模式行首）。
fn event_label(ev: &ScriptEvent) -> String {
    match ev {
        ScriptEvent::Tap { key } => format!("tap({key})"),
        ScriptEvent::DoubleTap { key } => format!("double_tap({key})"),
        ScriptEvent::LongPress { key, ms, item } => match (ms, item) {
            (Some(ms), Some(item)) => format!("long_press({key},{ms}ms,item{item})"),
            (Some(ms), None) => format!("long_press({key},{ms}ms)"),
            (None, Some(item)) => format!("long_press({key},item{item})"),
            (None, None) => format!("long_press({key})"),
        },
        ScriptEvent::Swipe {
            from,
            to,
            direction,
        } => {
            let key = from.as_deref().unwrap_or("?");
            match (to, direction) {
                (Some(to), _) => format!("swipe({key}→{to})"),
                (None, Some(d)) => format!("swipe({key},{d})"),
                (None, None) => format!("swipe({key})"),
            }
        }
        ScriptEvent::Slide { from, to } => format!("slide({from}→{to})"),
        ScriptEvent::Down { key } => format!("down({key})"),
        ScriptEvent::Move { .. } => "move".into(),
        ScriptEvent::Up => "up".into(),
        ScriptEvent::Cancel => "cancel".into(),
        ScriptEvent::Tick { ms } => format!("tick({ms}ms)"),
        ScriptEvent::ClearAll => "clear_all".into(),
        ScriptEvent::UndoClear => "undo_clear".into(),
        ScriptEvent::Delete { count } => format!("delete({})", count.unwrap_or(1)),
        ScriptEvent::Commit { text } => format!("commit({text})"),
        ScriptEvent::SelectCandidate { index } => format!("select_candidate({index})"),
        ScriptEvent::RepeatSpace { times } => format!("repeat_space({})", times.unwrap_or(5)),
        ScriptEvent::MoveCursor { delta } => format!("move_cursor({delta})"),
        ScriptEvent::CycleSchema => "cycle_schema".into(),
        ScriptEvent::ShiftToggle => "shift_toggle".into(),
        ScriptEvent::ShiftCaps => "shift_caps".into(),
        ScriptEvent::AsciiToggle => "ascii_toggle".into(),
        ScriptEvent::Panel { section } => format!("panel({section})"),
        ScriptEvent::Route { route } => format!("route({route})"),
        ScriptEvent::PressKey { key } => format!("press_key({key})"),
        ScriptEvent::SelectAll => "select_all".into(),
        ScriptEvent::Copy => "copy".into(),
        ScriptEvent::Cut => "cut".into(),
        ScriptEvent::Paste => "paste".into(),
        ScriptEvent::Undo => "undo".into(),
        ScriptEvent::Redo => "redo".into(),
        ScriptEvent::Repeat => "repeat".into(),
    }
}

/// 脚本 schema 描述（写进 `--json` 的 `data.schema`）。
fn interact_schema() -> Value {
    json!({
        "schemaVersion": INTERACT_SCRIPT_SCHEMA,
        "script": {
            "schemaVersion": "ximecgen.preview/1（缺省；亦接受裸事件数组 = 仅 events）",
            "context": {
                "device": "phone-portrait | phone-landscape | tablet | floating；缺省 settings.default_device → phone-portrait；CLI --device 覆盖",
                "section": "起始 section；缺省 qwerty；CLI --section 覆盖",
                "dark": "bool（false=light）或 light | dark | follow-system；缺省 settings.appearance（light/dark/system→follow-system）；CLI --dark 覆盖",
                "scheme": "配色方案名（可 null）",
                "language": "语言/方案名",
                "width_dp": "舞台宽 dp，缺省 360；CLI --width 覆盖",
                "height_dp": "舞台高 dp，缺省 640；CLI --height 覆盖",
                "scale": "设备缩放，缺省 3；CLI --scale 覆盖",
                "ascii": "ascii 起始态（缺省 false）",
                "shift": "off | single | caps（缺省 off）",
                "candidates": "候选栏字符串数组（select_candidate 联动输出）",
                "safe_area": "[top,right,bottom,left] dp",
                "backdrop": "none | warm | cool | night"
            },
            "events": {
                "tap": "{ key } 点按（down+up；300ms 窗口内同键二次 tap 走 double_tap 绑定）",
                "double_tap": "{ key } 双击",
                "long_press": "{ key, ms?（缺省 420）, item?（抬考前滑选气泡项下标） }",
                "swipe": "{ from|key, to?, direction? } 方向滑动（to 键中心差或显式方向；位移 ≥2×阈值）",
                "slide": "{ from, to } 拖曳至 to 键中心（气泡选中语义）",
                "down": "{ key } 仅按压（观察按压态/动画）",
                "move": "{ to? | x?, y? } 按压中移动",
                "up": "{} 抬考前次位置（手势提交）",
                "cancel": "{} 取消按压",
                "tick": "{ ms } 推进长按计时",
                "clear_all": "清空输出（撤回缓冲）",
                "undo_clear": "撤回清空",
                "delete": "{ count? } 删除输出尾部字符（缺省 1）",
                "commit": "{ text } 上屏文本",
                "select_candidate": "{ index } 候选选择（0 起；越界退化空格）",
                "repeat_space": "{ times? } 重复空格（缺省 5）",
                "move_cursor": "{ delta } 光标移动",
                "cycle_schema": "循环方案",
                "shift_toggle": "Shift 单击切换",
                "shift_caps": "Shift 锁定大写",
                "ascii_toggle": "ascii 切换",
                "panel": "{ section } 切面板（场景重建）",
                "route": "{ route } UI 路由（emoji/symbol/voice/ime_picker）",
                "press_key": "{ key } 仅发 PressKey 命令（编辑态选中）"
            },
            "output": {
                "perStep": "逐步产物开关（缺省 false）",
                "png": "每步渲染 PNG → <dir>/step-NN.png",
                "hitmap": "每步命中图 → <dir>/step-NN-hitmap.png",
                "scene": "每步场景 JSON → <dir>/step-NN-scene.json",
                "dir": "产物目录（CLI --out-dir 覆盖）；步骤摘要恒写 <dir>/step-NN-meta.json"
            }
        },
        "stepSummary": {
            "index": "1 起事件序号",
            "event": "事件回显",
            "commands": "本步命令（CommitText/SetPanel/…）",
            "section": "当前面板",
            "shift": "off | single | caps",
            "ascii": "ascii 态",
            "route": "最近 SwitchRoute 路由（可 null）",
            "output": "上屏文本",
            "selectedKey": "选中键",
            "pressing": "按压进行中",
            "pressedKey": "按压键",
            "bubble": "{ anchor, items, selected }（无气泡 null）",
            "candidates": "候选列表",
            "keyStates": "键视觉态",
            "animation": "按压缩放/气泡淡入参数（无动画 null）",
            "sceneHash": "场景内容哈希"
        }
    })
}

/// `preview interact`：事件脚本回放。
fn run_interact(args: &InteractArgs, json: bool) -> Result<Output, CliError> {
    // 脚本读取（文件 / `-` stdin；裸数组 = 仅 events）
    let raw = read_source(&args.events)?;
    let root: Value = serde_json::from_str(&raw)
        .map_err(|e| CliError::new("parse", format!("事件脚本不是合法 JSON: {e}")))?;
    let root = if root.is_array() {
        json!({ "events": root })
    } else {
        root
    };
    let script: Script = serde_json::from_value(root)
        .map_err(|e| CliError::new("parse", format!("事件脚本解析: {e}")))?;
    if script.schema_version != INTERACT_SCRIPT_SCHEMA {
        return Err(CliError::new(
            "bad-schema",
            format!("schemaVersion「{}」", script.schema_version),
        )
        .with_path("schemaVersion")
        .with_hint(format!("支持 {INTERACT_SCRIPT_SCHEMA}")));
    }

    // 上下文合并 + 配置/环境
    let settings = load_preview_settings();
    let (ctx, context_echo) = merge_context(&script.context, args, &settings)?;
    let is_tablet = matches!(ctx.device, DeviceProfile::Tablet);
    let loaded = load_config(&args.target, args.base.as_deref(), is_tablet)?;
    let candidates = ctx
        .candidate_bar
        .as_ref()
        .map(|c| c.items.clone())
        .unwrap_or_default();
    let env = build_render_env(&loaded.tgt, &args.fonts);
    let mut runner = InteractRunner::new(loaded, ctx, candidates, env);

    // 逐事件回放
    let out_dir: Option<&Path> = args.out_dir.as_deref().or(script.output.dir.as_deref());
    let mut steps: Vec<Value> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    let mut artifacts: Vec<String> = Vec::new();
    for (i, raw_ev) in script.events.iter().enumerate() {
        let path = format!("events[{i}]");
        let ev = parse_script_event(i, raw_ev)?;
        runner.apply_event(&ev, &path)?;
        let cmds = runner.machine.take_commands();
        // 视图联动（与桌面 consume_frame 同语义）：面板/ascii/shift → 场景重建
        let frame = runner.machine.frame().clone();
        let mut view_changed = false;
        for c in &cmds {
            match c {
                Command::SetPanel { section } => {
                    if section != &runner.ctx.section {
                        runner.ctx.section = section.clone();
                        view_changed = true;
                    }
                }
                Command::ToggleAscii => {
                    runner.ctx.is_ascii = frame.is_ascii;
                    view_changed = true;
                }
                Command::ShiftSingle | Command::ShiftCaps => {
                    if let Some(shift) = frame.shift {
                        runner.ctx.shift = shift;
                        view_changed = true;
                    }
                }
                Command::SwitchRoute { route } => runner.route = Some(route.clone()),
                _ => {}
            }
        }
        if view_changed {
            runner.rebuild();
        }
        let summary = runner.summarize(i + 1, &ev, &cmds);
        if script.output.per_step {
            if let Some(dir) = out_dir {
                artifacts.extend(runner.write_step(i + 1, &summary, &script.output, dir)?);
            }
        }
        labels.push(event_label(&ev));
        steps.push(summary);
    }

    let final_output = steps
        .last()
        .and_then(|s| s.get("output").and_then(Value::as_str))
        .unwrap_or("")
        .to_string();
    let data = json!({
        "schemaVersion": INTERACT_SCRIPT_SCHEMA,
        "schema": interact_schema(),
        "context": context_echo,
        "eventCount": script.events.len(),
        "steps": steps,
        "final": steps.last().cloned().unwrap_or(Value::Null),
        "artifacts": artifacts,
        "outDir": out_dir.map(|d| d.display().to_string()),
    });
    if json {
        return Ok(Output::json(data));
    }

    // 文本模式：逐步一行 + 末行摘要
    let mut lines: Vec<String> = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        let route = s
            .get("route")
            .and_then(Value::as_str)
            .map(|r| format!(" route={r}"))
            .unwrap_or_default();
        lines.push(format!(
            "#{:>2} {} → output=\"{}\" section={} shift={}{}",
            s["index"], labels[i], s["output"], s["section"], s["shift"], route
        ));
    }
    lines.push(format!(
        "→ output=\"{final_output}\"（{} 事件，产物 {}）",
        script.events.len(),
        artifacts.len()
    ));
    Ok(Output {
        data,
        text: lines.join("\n"),
    })
}
