//! 可复用 GPUI 组件 `KeyboardPreview`（计划 §3.9）。
//!
//! 薄适配层：向上暴露声明式 props/events，向下驱动 `xime-keyboard-core`（布局/
//! 状态机）与 `xime-keyboard-render`（共享光栅器）。零键盘绘制逻辑在本 crate 内
//! 重复实现。
//!
//! ## 形态
//!
//! - GPUI 实体（View），父页面 `Entity<KeyboardPreview>` 直接 `.child()` 嵌入；
//! - props：[`PreviewProps`]（配置 + 视图侧）；events：[`PreviewEvent`]；
//! - 渲染管线：props 变化 → revision 单飞 → 后台线程 resolve/build/render →
//!   `RenderImage` 纹理帧回 UI 显示（stale revision 丢弃）；
//! - `RenderEnv` 跨任务复用（shaping/字形缓存不冷启动）。
//!
//! ## 阶段划分
//!
//! - 4.2a：静态渲染 + fit 显示 + 错误横幅；
//! - 4.2b（本批）：命中图交互（`InteractionMachine` 驱动）、指针捕获层、
//!   长按 Tick 时钟、overlay 独立位图合成（只重绘 overlay 不重栅格化场景）、
//!   输出区（`OutputChanged`）、`key_selected`/`commit_text`/`panel_changed` 事件。

pub mod build;
pub mod preview_img;
pub mod props;

pub use preview_img::PreviewImage;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::channel::oneshot;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::theme::Theme;
use gpui_kit::{
    container_query, div, point, px, rems, AppContext, Context, Div, EventEmitter,
    InteractiveElement, IntoElement, MouseButton, ParentElement, PinchEvent, Pixels, Point, Render,
    RenderImage, Role, ScrollDelta, ScrollEvent, SharedString, StatefulInteractiveElement, Styled,
    Window,
};
use xime_config_core::gesture::KeyBinding;
use xime_keyboard_core::interaction::{
    AnimSpec, BubblePalette, Command, InputEvent, InteractionFrame, InteractionMachine,
    KeyVisualState, MachineOptions, PreviewMode,
};
use xime_keyboard_core::{
    DeviceProfile, Fill, KeyMeta, KeyboardScene, Node, OverlayNode, RoundedRectNode,
};
use xime_keyboard_render::{render_overlay_region, BubbleColors, RenderCache, RenderEnv};

pub use build::BuildOutput;
pub use props::{device_dims, PreviewFit, PreviewProps, PreviewZoom};

/// 组件事件（父页面订阅）。
#[derive(Debug, Clone)]
pub enum PreviewEvent {
    /// 渲染完成（stale revision 不报）。
    Rendered {
        revision: u64,
        hash: String,
        key_count: usize,
        base_version: Option<String>,
    },
    /// 构建失败（保留上次场景）。
    Error { revision: u64, message: String },
    /// 编辑态点选取键（config JSON Pointer 定位检查器/表单）。
    KeySelected {
        key_id: String,
        config_pointer: Option<String>,
    },
    /// 模拟态动作预览（宿主消费输出区/状态/测试）。
    ActionPreviewed { command: Command },
    /// 上屏文本（`commit` 类命令逐条）。
    CommitText { text: String },
    /// 面板切换（机器 SetPanel；宿主同步舞台键盘页）。
    PanelChanged { section: String },
    /// 输出缓冲变化（舞台输出区显示）。
    OutputChanged { output: String },
}

impl EventEmitter<PreviewEvent> for KeyboardPreview {}

/// 键盘预览组件实体。
pub struct KeyboardPreview {
    props: PreviewProps,
    /// 已提交渲染的 revision（0 = 从未渲染）。
    applied_rev: u64,
    /// 最新请求 revision（单飞：旧任务结果丢弃）。
    requested_rev: u64,
    /// 纹理帧（UI 显示；后台 Frame → RenderImage 包装）。
    frame: Option<Arc<RenderImage>>,
    /// 纹理自然尺寸（px；fit 计算用）。
    natural: Option<(u32, u32)>,
    /// 键区裁切框（px；「键盘」取景用）。
    keyboard_rect: Option<(u32, u32, u32, u32)>,
    /// 场景（交互机器命中/语义源）。
    scene: Option<KeyboardScene>,
    /// section 按键绑定（交互机器）。
    bindings: std::collections::BTreeMap<String, KeyBinding>,
    /// 渲染环境（跨任务复用）。
    env: RenderEnv,
    /// 分层渲染缓存（未变层复用）。
    render_cache: RenderCache,
    /// 防抖代际（只让最后一次 set_props 触发渲染）。
    render_gen: u64,
    /// 后台渲染单飞：在飞时新请求合并到 pending（避免并发拿空 RenderEnv）。
    render_in_flight: bool,
    render_pending: bool,
    /// overlay 单飞（与渲染共享 env，串行化）。
    overlay_in_flight: bool,
    overlay_pending: bool,
    /// overlay 动画：(开始时刻, 时长 ms)；按压缩放/气泡淡入消费。
    anim_start: Option<(Instant, u32)>,
    /// 诊断（错误横幅）。
    error: Option<SharedString>,
    /// 状态摘要。
    hash: String,
    key_count: usize,
    // ―― 交互（4.2b）――
    /// 交互状态机（场景就绪即建；Static 模式只挂事件不接指针）。
    machine: Option<InteractionMachine>,
    /// 指针按压中（捕获层显示 + Tick 门控）。
    pressing: bool,
    /// 时间基（机器 time_ms 全程一致）。
    t0: Instant,
    /// Tick 任务停止标志。
    tick_stop: Option<Arc<AtomicBool>>,
    /// 最近交互帧（diff 去重：无变化不请求 overlay 重绘）。
    last_frame: Option<InteractionFrame>,
    /// 最近输出（OutputChanged diff）。
    last_output: String,
    /// 最近选中键（KeySelected diff）。
    last_selected: Option<String>,
    /// overlay 位图（脏区裁剪；透明底，合成在基础帧上）。
    overlay: Option<Arc<RenderImage>>,
    /// overlay 位图在场景中的像素区域 `(x, y, w, h)`。
    overlay_bounds: Option<(u32, u32, u32, u32)>,
    overlay_rev: u64,
    applied_overlay_rev: u64,
    /// 气泡/按压配色（KeyboardPalette 提取；机器选项）。
    palette: BubblePalette,
    /// Active 高亮色（accent）。
    accent: u32,
    /// 视图缩放系数（捏合/⌘ 滚轮；1 = fit 基准）。
    view_zoom: f32,
    /// 视图平移（触控板双指/滚轮；显示 px）。
    view_pan: Point<Pixels>,
    /// 实际基座版本（标题降级提示）。
    base_version: Option<String>,
    /// 图像元素窗口原点（paint 回写；鼠标 → 纹理坐标换算）。
    origin: Arc<Mutex<Option<Point<Pixels>>>>,
}

impl KeyboardPreview {
    pub fn new(props: PreviewProps) -> Self {
        Self {
            props,
            applied_rev: 0,
            requested_rev: 0,
            frame: None,
            natural: None,
            keyboard_rect: None,
            scene: None,
            bindings: Default::default(),
            env: RenderEnv::default(),
            render_cache: RenderCache::default(),
            render_gen: 0,
            render_in_flight: false,
            render_pending: false,
            overlay_in_flight: false,
            overlay_pending: false,
            anim_start: None,
            error: None,
            hash: String::new(),
            key_count: 0,
            machine: None,
            pressing: false,
            t0: Instant::now(),
            tick_stop: None,
            last_frame: None,
            last_output: String::new(),
            last_selected: None,
            overlay: None,
            overlay_bounds: None,
            overlay_rev: 0,
            applied_overlay_rev: 0,
            palette: BubblePalette {
                bg: 0xFF_8F_73_E2,
                text: 0xFF_FF_FF,
                selected_text: 0xFF_FF_FF,
                press_overlay: 0x33_00_00_00,
            },
            accent: 0xFF_8F_73_E2,
            view_zoom: 1.0,
            view_pan: point(px(0.), px(0.)),
            base_version: None,
            origin: Arc::new(Mutex::new(None)),
        }
    }

    /// 更新 props；配置或视图侧任一变化触发重渲染（revision 单飞）。
    pub fn set_props(&mut self, props: PreviewProps, cx: &mut Context<Self>) {
        let config_changed = props.custom != self.props.custom || props.target != self.props.target;
        let view_changed = props.view_changed(&self.props);
        let display_changed = props.fit != self.props.fit || props.zoom != self.props.zoom;
        // 字体/资源变化 → 重建空环境 + 缓存失效（旧库无按路径卸载；层哈希不含字体）
        if props.font_files != self.props.font_files || props.asset_rev != self.props.asset_rev {
            self.env = RenderEnv::default();
            self.render_cache.invalidate();
        }
        self.props = props;
        if config_changed || view_changed {
            // 防抖/帧合并：连续 props 更新只渲染最后一次（16ms 合并窗口）
            self.render_gen += 1;
            let gen = self.render_gen;
            let executor = cx.background_executor().clone();
            let weak = cx.entity().downgrade();
            gpui_kit::App::spawn(cx, async move |cx| {
                executor.timer(Duration::from_millis(16)).await;
                cx.update(|cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| {
                            if t.render_gen == gen {
                                t.request_render(cx);
                            }
                        });
                    }
                });
            })
            .detach();
        } else if display_changed {
            cx.notify(); // 取景/缩放切换：仅显示层
        }
    }

    /// 立即触发一次渲染（独立预览窗口初始加载用；跳过防抖）。
    pub fn render_now(&mut self, cx: &mut Context<Self>) {
        self.request_render(cx);
    }

    /// 渲染缩放便捷入口（窗口 `scale_factor` 接入；不变则 no-op，
    /// 变化走 `set_props` 的 16ms 防抖全分辨率重绘）。
    pub fn set_scale(&mut self, scale: f32, cx: &mut Context<Self>) {
        if (scale - self.props.scale).abs() > 1e-3 && scale > 0. {
            let mut props = self.props.clone();
            props.scale = scale;
            self.set_props(props, cx);
        }
    }

    /// 配置便捷入口（文本 + 目标版本）。
    pub fn set_config(&mut self, custom: String, target: Option<String>, cx: &mut Context<Self>) {
        let mut props = self.props.clone();
        props.custom = custom;
        props.target = target;
        self.set_props(props, cx);
    }

    /// 当前 props（宿主同步用）。
    pub fn props(&self) -> &PreviewProps {
        &self.props
    }

    /// 场景哈希 / 键数（状态栏、测试断言）。
    pub fn status(&self) -> (String, usize) {
        (self.hash.clone(), self.key_count)
    }

    // ―― 交互（4.2b）―――――――――――――――――――――――――

    /// 交互机器重建（场景/绑定/模式/选项最新；旧状态承接）。
    fn rebuild_machine(&mut self) {
        let prev = self.machine.take().map(|m| m.state().clone());
        let Some(scene) = self.scene.clone() else {
            self.machine = None;
            return;
        };
        let opts = MachineOptions {
            mode: self.props.mode,
            home_section: self.props.home_section.clone(),
            width_dp: self.props.width_dp,
            compact: matches!(self.props.device, DeviceProfile::PhoneLandscape),
            palette: self.palette.clone(),
            candidates: self.props.candidates.clone().unwrap_or_default(),
        };
        let mut m = InteractionMachine::new(&scene, self.bindings.clone(), opts);
        if let Some(st) = prev {
            m.set_state(st);
        }
        self.pressing = false;
        self.last_frame = Some(m.frame().clone());
        self.machine = Some(m);
    }

    fn now_ms(&self) -> u64 {
        self.t0.elapsed().as_millis() as u64
    }

    /// 指针按下（宿主坐标换算后进机器；开捕获层 + Tick 任务）。
    fn pointer_down(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        if self.props.mode == PreviewMode::Static {
            return;
        }
        let t = self.now_ms();
        let Some(m) = self.machine.as_mut() else {
            return;
        };
        let frame = m
            .handle(&InputEvent::PointerDown { x, y, time_ms: t })
            .clone();
        self.pressing = true;
        self.start_ticks(cx);
        self.consume_frame(frame, cx);
        cx.notify();
    }

    /// 指针移动（按压中才消费；滑动方向/气泡选中）。
    fn pointer_move(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        if !self.pressing {
            return;
        }
        let Some(m) = self.machine.as_mut() else {
            return;
        };
        let frame = m
            .handle(&InputEvent::PointerMove { x, y, time_ms: 0 })
            .clone();
        self.consume_frame(frame, cx);
    }

    /// 指针抬起（手势判定 → commands；停 Tick + 收捕获层）。
    fn pointer_up(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        if !self.pressing {
            return;
        }
        self.pressing = false;
        if let Some(stop) = self.tick_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        let t = self.now_ms();
        let Some(m) = self.machine.as_mut() else {
            return;
        };
        let frame = m
            .handle(&InputEvent::PointerUp { x, y, time_ms: t })
            .clone();
        self.consume_frame(frame, cx);
        cx.notify();
    }

    /// 长按计时 Tick（16ms 任务；机器无按压时空转直返）。
    fn on_tick(&mut self, time_ms: u64, cx: &mut Context<Self>) {
        let Some(m) = self.machine.as_mut() else {
            return;
        };
        if !m.pressing() {
            return;
        }
        let frame = m.handle(&InputEvent::Tick { time_ms }).clone();
        self.consume_frame(frame, cx);
        // overlay 动画（按压缩放/气泡淡入）：按压期间 16ms 推进
        if let Some((start, dur)) = self.anim_start {
            if start.elapsed().as_millis() < dur as u128 + 16 {
                self.request_overlay(cx);
            }
        }
        cx.notify();
    }

    /// 长按 Tick 任务：按压期间 16ms 推进（最长 5s 自愈；stop 标志停）。
    fn start_ticks(&mut self, cx: &mut Context<Self>) {
        let stop = Arc::new(AtomicBool::new(false));
        self.tick_stop = Some(stop.clone());
        let executor = cx.background_executor().clone();
        let t0 = self.t0;
        let (tx, rx) = std::sync::mpsc::channel::<u64>();
        cx.background_spawn(async move {
            let mut elapsed = 0u64;
            while !stop.load(Ordering::Relaxed) && elapsed <= 5000 {
                executor.timer(Duration::from_millis(16)).await;
                elapsed = t0.elapsed().as_millis() as u64;
                if tx.send(elapsed).is_err() {
                    break;
                }
            }
        })
        .detach();
        // 前台消费：try_recv 轮询（std mpsc 不阻塞执行器）
        let weak = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| loop {
            match rx.try_recv() {
                Ok(t) => {
                    let weak = weak.clone();
                    cx.update(|cx| {
                        if let Some(this) = weak.upgrade() {
                            this.update(cx, |this, cx| this.on_tick(t, cx));
                        }
                    });
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
            cx.background_executor()
                .timer(Duration::from_millis(8))
                .await;
        })
        .detach();
    }

    /// 帧消费：commands → 事件 + 视图联动（section/ascii/shift）；
    /// 视图变 → 场景重建（机器承接）；否则 diff 有变 → overlay 重绘。
    fn consume_frame(&mut self, frame: InteractionFrame, cx: &mut Context<Self>) {
        let cmds = self
            .machine
            .as_mut()
            .map(|m| m.take_commands())
            .unwrap_or_default();
        // 视图联动收集到「新 props」——直接改 self.props 会让 set_props 的
        // view_changed 对比自己永远 false（重建不触发）
        let mut view_props: Option<PreviewProps> = None;
        for cmd in &cmds {
            match cmd {
                Command::SetPanel { section } => {
                    if section != &self.props.section {
                        view_props.get_or_insert_with(|| self.props.clone()).section =
                            section.clone();
                    }
                    cx.emit(PreviewEvent::PanelChanged {
                        section: section.clone(),
                    });
                }
                Command::ToggleAscii => {
                    view_props
                        .get_or_insert_with(|| self.props.clone())
                        .is_ascii = frame.is_ascii;
                }
                Command::ShiftSingle | Command::ShiftCaps => {
                    if let Some(shift) = frame.shift {
                        view_props.get_or_insert_with(|| self.props.clone()).shift = shift;
                    }
                }
                Command::CommitText { text } => {
                    cx.emit(PreviewEvent::CommitText { text: text.clone() });
                }
                _ => {}
            }
            cx.emit(PreviewEvent::ActionPreviewed {
                command: cmd.clone(),
            });
        }
        // 动画起点：AnimSpec 变化（按压 → 气泡切换）时重新记时
        let prev_anim = self.last_frame.as_ref().and_then(|f| f.animation.as_ref());
        if frame.animation.as_ref() != prev_anim {
            self.anim_start = frame
                .animation
                .as_ref()
                .map(|a| (Instant::now(), a.duration_ms));
        }
        // 选中键（diff 去重）：编辑态定位 + 模拟态点按同发
        //（右栏按键检查器两种模式都跟随）
        if self.props.mode != PreviewMode::Static
            && frame.selected_key.is_some()
            && frame.selected_key != self.last_selected
        {
            let pointer = self
                .scene
                .as_ref()
                .and_then(|sc| {
                    sc.keys
                        .iter()
                        .find(|k| Some(&k.key_id) == frame.selected_key.as_ref())
                })
                .and_then(|k| k.config_pointer.clone());
            cx.emit(PreviewEvent::KeySelected {
                key_id: frame.selected_key.clone().unwrap_or_default(),
                config_pointer: pointer,
            });
        }
        self.last_selected = frame.selected_key.clone();
        // 输出区 diff
        if frame.output != self.last_output {
            self.last_output = frame.output.clone();
            cx.emit(PreviewEvent::OutputChanged {
                output: frame.output.clone(),
            });
        }
        if let Some(np) = view_props {
            // 场景重建（面板/ascii/shift 变化；机器状态承接）
            self.set_props(np, cx);
        } else {
            let changed = self
                .last_frame
                .as_ref()
                .map(|f| *f != frame)
                .unwrap_or(true);
            if changed {
                self.request_overlay(cx);
            }
        }
        self.last_frame = Some(frame);
    }

    /// overlay 位图后台重绘（透明底、单飞；空 overlay 且无旧图 → 跳过）。
    fn request_overlay(&mut self, cx: &mut Context<Self>) {
        if self.render_in_flight || self.overlay_in_flight {
            self.overlay_pending = true;
            return;
        }
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let frame = self
            .machine
            .as_ref()
            .map(|m| m.frame().clone())
            .unwrap_or_default();
        let mut nodes = overlay_nodes(&scene.keys, &frame, self.accent);
        // 动画进度（0→1）：按压缩放 + 气泡淡入（共享图元变换）
        if let (Some((start, dur)), Some(anim)) = (self.anim_start, frame.animation.as_ref()) {
            let p = if dur == 0 {
                1.0
            } else {
                (start.elapsed().as_millis() as f32 / dur as f32).clamp(0.0, 1.0)
            };
            nodes = animate_overlay_nodes(nodes, anim, p);
        }
        let has = !nodes.is_empty();
        if !has && self.overlay.is_none() {
            return;
        }
        self.overlay_rev += 1;
        self.overlay_in_flight = true;
        let rev = self.overlay_rev;
        let mut env = std::mem::take(&mut self.env);
        let weak = cx.entity().downgrade();
        let (tx, rx) = oneshot::channel();
        cx.background_spawn(async move {
            let img = if has {
                render_overlay_region(&scene, &nodes, &mut env)
            } else {
                None
            };
            let _ = tx.send((img, env));
        })
        .detach();
        gpui_kit::App::spawn(cx, async move |cx| {
            if let Ok((img, env)) = rx.await {
                cx.update(|cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |this, cx| {
                            this.env = env;
                            this.overlay_in_flight = false;
                            if rev >= this.applied_overlay_rev {
                                this.applied_overlay_rev = rev;
                                match img {
                                    Some((i, (ox, oy))) => {
                                        let (w, h) = i.dimensions();
                                        this.overlay_bounds = Some((ox, oy, w, h));
                                        this.overlay =
                                            Some(Arc::new(RenderImage::new(vec![frame_bgra(i)])));
                                    }
                                    None => {
                                        this.overlay = None;
                                        this.overlay_bounds = None;
                                    }
                                }
                            }
                            this.pump_pending(cx);
                            cx.notify();
                        });
                    }
                });
            }
        })
        .detach();
    }

    /// 清输出缓冲（舞台输出区 ✕；机器 + 事件同步）。
    pub fn clear_output(&mut self, cx: &mut Context<Self>) {
        if let Some(m) = self.machine.as_mut() {
            let mut st = m.state().clone();
            if st.output.is_empty() && st.last_cleared.is_empty() {
                return;
            }
            st.output.clear();
            st.last_cleared.clear();
            m.set_state(st);
        }
        self.last_output = String::new();
        self.last_frame = self.machine.as_ref().map(|m| m.frame().clone());
        cx.emit(PreviewEvent::OutputChanged {
            output: String::new(),
        });
        self.request_overlay(cx);
        cx.notify();
    }

    /// 语义命中区（key_id + config JSON Pointer + 命中矩形 dp）——
    /// 自动化测试/无障碍标号（GPUI driver 点键定位）。
    pub fn hit_regions(&self) -> Vec<(String, Option<String>, xime_keyboard_core::Rect)> {
        self.scene
            .as_ref()
            .map(|sc| {
                sc.keys
                    .iter()
                    .map(|k| (k.key_id.clone(), k.config_pointer.clone(), k.hit_rect))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 当前选中键（编辑态）。
    pub fn selected_key(&self) -> Option<String> {
        self.machine
            .as_ref()
            .and_then(|m| m.state().selected_key.clone())
    }

    /// 重置视图（缩放/平移回 fit 基准）。
    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.view_zoom = 1.0;
        self.view_pan = point(px(0.), px(0.));
        cx.notify();
    }

    /// 触发后台构建（background 线程阻塞执行 resolve + render）。
    fn request_render(&mut self, cx: &mut Context<Self>) {
        if self.render_in_flight || self.overlay_in_flight {
            self.render_pending = true;
            return;
        }
        self.requested_rev += 1;
        self.render_in_flight = true;
        let rev = self.requested_rev;
        let props = self.props.clone();
        let env = std::mem::take(&mut self.env);
        let cache = std::mem::take(&mut self.render_cache);
        let weak = cx.entity().downgrade();
        let (tx, rx) = oneshot::channel();
        // 后台线程：重活（CPU 阻塞）
        cx.background_spawn(async move {
            let out = build::build_render(&props, env, cache);
            let _ = tx.send(out);
        })
        .detach();
        // 前台任务：接结果回实体
        gpui_kit::App::spawn(cx, async move |cx| {
            if let Ok(out) = rx.await {
                cx.update(|cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |this, cx| this.apply(out, rev, cx));
                    }
                });
            }
        })
        .detach();
    }

    /// 后台产物落回 UI（stale revision 丢弃；错误总是显示）。
    fn apply(&mut self, out: BuildOutput, rev: u64, cx: &mut Context<Self>) {
        self.render_in_flight = false;
        if let Some(error) = out.error {
            self.env = out.env;
            self.render_cache = out.cache;
            if rev >= self.applied_rev {
                self.error = Some(error.clone().into());
                cx.emit(PreviewEvent::Error {
                    revision: rev,
                    message: error,
                });
            }
            self.pump_pending(cx);
            cx.notify();
            return;
        }
        if rev < self.applied_rev {
            self.env = out.env;
            self.render_cache = out.cache;
            self.pump_pending(cx);
            return; // stale：已被更新的请求取代
        }
        self.env = out.env;
        self.render_cache = out.cache;
        self.applied_rev = rev;
        self.frame = out.frame.map(|f| Arc::new(RenderImage::new(vec![f])));
        self.natural = Some(out.size);
        self.keyboard_rect = out.keyboard_rect;
        self.scene = out.scene;
        self.bindings = out.bindings;
        self.hash = out.hash;
        self.key_count = out.key_count;
        self.base_version = out.base_version.clone();
        self.error = None;
        // 气泡/高亮配色 → 渲染环境（下次气泡渲染生效）+ 机器选项
        if let Some(p) = &out.palette {
            self.env.bubble = BubbleColors {
                bg: p.bubble_bg,
                text: p.special_text,
                selected_bg: 0x33_FF_FF_FF,
                selected_text: p.special_text,
            };
            self.accent = p.accent;
            self.palette = BubblePalette {
                bg: p.bubble_bg,
                text: p.special_text,
                selected_text: p.special_text,
                press_overlay: if p.is_dark {
                    0x33_FF_FF_FF
                } else {
                    0x33_00_00_00
                },
            };
        }
        // 交互机器重建（承接输出/Shift/ascii/选中；过程态归零）
        self.rebuild_machine();
        // overlay 复位（新场景仍可能有选中高亮 → 重新请求）
        self.overlay = None;
        self.overlay_bounds = None;
        self.request_overlay(cx);
        cx.emit(PreviewEvent::Rendered {
            revision: rev,
            hash: self.hash.clone(),
            key_count: self.key_count,
            base_version: self.base_version.clone(),
        });
        self.pump_pending(cx);
        cx.notify();
    }

    /// 单飞收尾：按优先级补发被合并的渲染/overlay 请求。
    fn pump_pending(&mut self, cx: &mut Context<Self>) {
        if self.render_in_flight || self.overlay_in_flight {
            return;
        }
        if self.render_pending {
            self.render_pending = false;
            self.overlay_pending = false;
            self.request_render(cx);
        } else if self.overlay_pending {
            self.overlay_pending = false;
            self.request_overlay(cx);
        }
    }
}

impl Render for KeyboardPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &Theme::global(cx).colors;
        // 取景：键盘裁切（默认，纹理子矩形）或整设备框
        let (crop, src) = match self.props.fit {
            PreviewFit::Keyboard => (self.keyboard_rect.map(|r| (r.2, r.3)), self.keyboard_rect),
            PreviewFit::Device => (self.natural, None),
        };
        // 交互装配（capture 进 render 闭包）
        let weak = cx.entity().downgrade();
        let interactive = self.props.mode != PreviewMode::Static;
        let pressing = self.pressing;
        let overlay = self.overlay.clone();
        let overlay_bounds = self.overlay_bounds;
        let origin = self.origin.clone();
        let scale = self.props.scale;
        let frame_img = self.frame.clone();
        let src_owned = src;
        let pan = self.view_pan;
        let self_view_zoom = self.view_zoom;
        let key_regions = self.hit_regions();
        // 舞台内容构建（s = 显示缩放；stage 尺寸定居中偏移）。
        // 坐标换算：窗口 pos → 图像原点（paint 回写）→ 纹理 px → dp
        // （pan/zoom 已含在元素实际位置里，origin 每帧回写）。
        let build_weak = weak.clone();
        let artboard_bg = colors.background;
        let build = move |s: f32, _stage_w: f32, _stage_h: f32| -> Div {
            let (nw, nh) = match crop {
                Some((nw, nh)) => (nw as f32, nh as f32),
                None => return div(),
            };
            let Some(frame_arc) = &frame_img else {
                return div();
            };
            let disp_w = nw * s;
            let disp_h = nh * s;
            let cropf = match src_owned {
                Some(r) => (r.0 as f32, r.1 as f32),
                None => (0., 0.),
            };
            type DpFn = Arc<dyn Fn(Point<Pixels>) -> Option<(f32, f32)> + Sync + Send>;
            let to_dp: DpFn = {
                let cell = origin.clone();
                Arc::new(move |pos: Point<Pixels>| -> Option<(f32, f32)> {
                    let o = cell.lock().ok().and_then(|o| *o)?;
                    if s <= 0. {
                        return None;
                    }
                    let lx = f32::from(pos.x - o.x);
                    let ly = f32::from(pos.y - o.y);
                    Some(((cropf.0 + lx / s) / scale, (cropf.1 + ly / s) / scale))
                })
            };
            let mut wrapper = div()
                .relative()
                .w(px(disp_w))
                .h(px(disp_h))
                .ml(pan.x)
                .mt(pan.y)
                .rounded(px(12.))
                .shadow_lg()
                .bg(artboard_bg)
                .child(
                    PreviewImage::new("preview", frame_arc.clone(), px(disp_w), px(disp_h))
                        .maybe_src(src_owned)
                        .rounded(px(12.))
                        .origin_out(origin.clone()),
                );
            // overlay 位图（脏区裁剪；按压/气泡/选中高亮）
            if let (Some(ov), Some((ox, oy, ow, oh))) = (&overlay, overlay_bounds) {
                let left = (ox as f32 - cropf.0) * s;
                let top = (oy as f32 - cropf.1) * s;
                let w = (ow as f32 * s).max(1.);
                let h = (oh as f32 * s).max(1.);
                wrapper = wrapper.child(
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px(top))
                        .w(px(w))
                        .h(px(h))
                        .child(PreviewImage::new("ovl", ov.clone(), px(w), px(h))),
                );
            }
            // 逐键无障碍语义子树：每个键一个 Button 节点（label/description/坐标；
            // 鼠标事件冒泡到 wrapper 由共享状态机统一处理）
            for (key_id, pointer, rect) in &key_regions {
                let kx = ((rect.x * scale) - cropf.0) * s;
                let ky = ((rect.y * scale) - cropf.1) * s;
                let kw = (rect.w * scale * s).max(1.);
                let kh = (rect.h * scale * s).max(1.);
                let mut node = div()
                    .id(gpui_kit::ElementId::from(format!("preview-key-{key_id}")))
                    .role(Role::Button)
                    .accessibility_id(format!("preview-key-{key_id}"))
                    .aria_label(format!("键 {key_id}"))
                    .absolute()
                    .left(px(kx))
                    .top(px(ky))
                    .w(px(kw))
                    .h(px(kh));
                if let Some(p) = pointer {
                    node = node.aria_description(p.clone());
                }
                wrapper = wrapper.child(node);
            }
            // 指针按下（图像层；捕获层在 root 上）
            if interactive {
                let w = build_weak.clone();
                let d = to_dp.clone();
                wrapper = wrapper.on_mouse_down(MouseButton::Left, move |ev, _, cx| {
                    if let Some((x, y)) = d(ev.position) {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| t.pointer_down(x, y, cx));
                        }
                    }
                });
            }
            let mut root = div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .child(wrapper);
            // 捕获层（按压期间覆盖全舞台：滑出图像 move/up 不丢）
            if interactive && pressing {
                let w = build_weak.clone();
                let d = to_dp.clone();
                let w2 = build_weak.clone();
                let d2 = to_dp;
                root = root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .on_mouse_move(move |ev, _, cx| {
                            if let Some((x, y)) = d(ev.position) {
                                if let Some(this) = w.upgrade() {
                                    this.update(cx, |t, cx| t.pointer_move(x, y, cx));
                                }
                            }
                        })
                        .on_mouse_up(MouseButton::Left, move |ev, _, cx| {
                            if let Some((x, y)) = d2(ev.position) {
                                if let Some(this) = w2.upgrade() {
                                    this.update(cx, |t, cx| t.pointer_up(x, y, cx));
                                }
                            }
                        }),
                );
            }
            root
        };
        let body: gpui_kit::AnyElement = match (&self.frame, crop) {
            // 100%：1 纹素 = 1 显示 px，超出滚动
            (Some(_), Some(_)) if self.props.zoom == PreviewZoom::Actual => {
                let inner = build(1., 0., 0.);
                div()
                    .size_full()
                    .flex()
                    .overflow_hidden()
                    .child(
                        // overflow_x_scrollbar 返回 Scrollable<Div> 非 Div——嵌套包
                        div()
                            .size_full()
                            .overflow_x_scrollbar()
                            .child(div().size_full().overflow_y_scrollbar().child(inner)),
                    )
                    .into_any_element()
            }
            // 适应容器：容器查询等比 fit 居中（object_fit 在 RenderImage
            // 路径下不约束布局尺寸）
            (Some(_), Some((nw, nh))) => {
                let (nw, nh) = (nw as f32, nh as f32);
                container_query(move |size, _, _| {
                    let s = (f32::from(size.width) / nw).min(f32::from(size.height) / nh)
                        * self_view_zoom;
                    build(s, f32::from(size.width), f32::from(size.height)).into_any_element()
                })
                .into_any_element()
            }
            (_, None) | (None, _) if self.error.is_some() => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(colors.muted_foreground)
                        .child("预览不可用"),
                )
                .into_any_element(),
            (_, None) | (None, _) => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(colors.muted_foreground)
                        .child("渲染中…"),
                )
                .into_any_element(),
        };
        // 视图手势（仅 Fit：Actual 由滚动容器接管）：⌘ 滚轮/捏合 = 缩放，
        // 普通滚动（触控板双指）= 平移
        let fit_gestures = self.props.zoom == PreviewZoom::Fit && crop.is_some();
        let mut body_div = div().flex_1().flex().overflow_hidden().child(body);
        if fit_gestures {
            let w_gesture = weak.clone();
            let w_scroll = w_gesture.clone();
            body_div = body_div.on_scroll(move |ev: &ScrollEvent, _, cx| {
                let (dx, dy) = match ev.delta {
                    ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y)),
                    ScrollDelta::Lines(p) => (p.x * 16., p.y * 16.),
                };
                let zoomed = ev.modifiers.platform;
                let w = w_scroll.clone();
                if let Some(this) = w.upgrade() {
                    this.update(cx, |t, cx| {
                        if zoomed {
                            t.view_zoom = (t.view_zoom * (1. - dy / 500.)).clamp(0.25, 4.0);
                        } else {
                            let clamp = 2000.;
                            let nx = (f32::from(t.view_pan.x) + dx).clamp(-clamp, clamp);
                            let ny = (f32::from(t.view_pan.y) + dy).clamp(-clamp, clamp);
                            t.view_pan = Point::new(px(nx), px(ny));
                        }
                        cx.notify();
                    });
                }
            });
            let w_pinch = weak.clone();
            body_div = body_div.on_pinch(move |ev: &PinchEvent, _, cx| {
                let w = w_pinch.clone();
                if let Some(this) = w.upgrade() {
                    this.update(cx, |t, cx| {
                        t.view_zoom = (t.view_zoom * (1. + ev.delta)).clamp(0.25, 4.0);
                        cx.notify();
                    });
                }
            });
        }
        let mut root = div()
            .id("preview-root") // role/aria 要 Stateful<Div>（无 id 的 Div 没有）
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(body_div);
        // 无障碍：整体图像角色 + 摘要标签（逐键语义走 hit_regions/4.3 子树）
        root = root.role(Role::Image).aria_label(format!(
            "键盘预览（{} 键 · 面板 {}）",
            self.key_count, self.props.section
        ));
        if let Some(err) = &self.error {
            root = root.child(
                div()
                    .px(rems(0.75))
                    .py(rems(0.375))
                    .border_t_1()
                    .border_color(colors.border)
                    .bg(colors.accent.opacity(0.15))
                    .text_xs()
                    .text_color(colors.foreground)
                    // 错误条恒单行：过长省略（完整信息在校验页签/CLI）
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(err.clone()),
            );
        }
        root
    }
}

/// overlay 动画变换（progress 0→1，ease-out）：
/// - 按压 overlay 围绕键中心按 `AnimSpec.scale` 缩放；
/// - 气泡（含气泡指针）整体淡入（存在 Bubble 时生效），其余图元不变。
fn animate_overlay_nodes(nodes: Vec<Node>, anim: &AnimSpec, progress: f32) -> Vec<Node> {
    let eased = 1.0 - (1.0 - progress.clamp(0.0, 1.0)).powi(2);
    let has_bubble = nodes.iter().any(|n| matches!(n, Node::Bubble(_)));
    let scale = 1.0 - (1.0 - anim.scale.clamp(0.5, 1.0)) * eased;
    nodes
        .into_iter()
        .map(|n| match n {
            Node::Overlay(mut ov) if ov.kind == "press" => {
                for c in ov.content.iter_mut() {
                    if let Node::RoundedRect(rr) = c {
                        let (cx, cy) = (rr.rect.x + rr.rect.w / 2.0, rr.rect.y + rr.rect.h / 2.0);
                        rr.rect.x = cx - rr.rect.w * scale / 2.0;
                        rr.rect.y = cy - rr.rect.h * scale / 2.0;
                        rr.rect.w *= scale;
                        rr.rect.h *= scale;
                    }
                }
                Node::Overlay(ov)
            }
            Node::Overlay(mut ov) if has_bubble && ov.kind == "bubble_pointer" => {
                for c in ov.content.iter_mut() {
                    if let Node::RoundedRect(rr) = c {
                        rr.opacity = (rr.opacity * eased).clamp(0.0, 1.0);
                    }
                }
                Node::Overlay(ov)
            }
            Node::Bubble(mut b) if has_bubble => {
                b.opacity = (b.opacity * eased).clamp(0.0, 1.0);
                Node::Bubble(b)
            }
            other => other,
        })
        .collect()
}

pub fn overlay_nodes(keys: &[KeyMeta], frame: &InteractionFrame, accent: u32) -> Vec<Node> {
    let mut nodes: Vec<Node> = frame.overlays.clone();
    for ks in &frame.key_states {
        if ks.visual != KeyVisualState::Active {
            continue;
        }
        let Some(k) = keys.iter().find(|k| k.key_id == ks.key_id) else {
            continue;
        };
        nodes.push(Node::Overlay(OverlayNode {
            kind: "active_highlight".into(),
            content: vec![Node::RoundedRect(RoundedRectNode {
                rect: k.hit_rect,
                radii: [8.0; 4],
                fill: Fill::Color((accent & 0x00FF_FFFF) | 0x4000_0000),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            })],
        }));
    }
    nodes
}

/// image crate RGBA 字节 → gpui `RenderImage` 纹理约定的 **BGRA** 字节序
/// （gpui `RenderImage` 文档："in BGRA format"；不转则 R/B 通道对调——
/// 蓝色方案渲染成橙）。
pub(crate) fn frame_bgra(img: image::RgbaImage) -> image::Frame {
    let (w, h) = img.dimensions();
    let mut buf = img.into_raw();
    for px in buf.chunks_mut(4) {
        px.swap(0, 2);
    }
    image::Frame::new(image::RgbaImage::from_raw(w, h, buf).expect("dimensions match"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(id: &str) -> KeyMeta {
        KeyMeta {
            key_id: id.into(),
            section: "qwerty".into(),
            hit_rect: xime_keyboard_core::Rect {
                x: 10.,
                y: 20.,
                w: 30.,
                h: 40.,
            },
            gesture_regions: Vec::new(),
            config_pointer: Some(format!("/keyboard/qwerty/keys/{id}")),
        }
    }

    #[test]
    fn overlay_nodes_appends_active_highlight() {
        let keys = vec![key("q"), key("shift")];
        // 空帧无 overlay
        assert!(overlay_nodes(&keys, &InteractionFrame::default(), 0xFF8F73E2).is_empty());
        // Active 键 → 高亮图元（accent alpha 0x40）
        let frame = InteractionFrame {
            key_states: vec![xime_keyboard_core::interaction::KeyState {
                key_id: "q".into(),
                visual: KeyVisualState::Active,
            }],
            overlays: vec![Node::Overlay(OverlayNode {
                kind: "press".into(),
                content: vec![],
            })],
            ..Default::default()
        };
        let nodes = overlay_nodes(&keys, &frame, 0xFF8F73E2);
        assert_eq!(nodes.len(), 2); // press 保留 + 高亮追加
        match &nodes[1] {
            Node::Overlay(o) => {
                assert_eq!(o.kind, "active_highlight");
                match &o.content[0] {
                    Node::RoundedRect(r) => {
                        assert_eq!(r.fill, Fill::Color(0x408F_73E2));
                        assert_eq!((r.rect.x, r.rect.y), (10., 20.));
                    }
                    _ => panic!("RoundedRect 预期"),
                }
            }
            _ => panic!("Overlay 预期"),
        }
        // Pressed 不加高亮（按压已有图元）
        let frame2 = InteractionFrame {
            key_states: vec![xime_keyboard_core::interaction::KeyState {
                key_id: "q".into(),
                visual: KeyVisualState::Pressed,
            }],
            ..Default::default()
        };
        assert!(overlay_nodes(&keys, &frame2, 0xFF8F73E2).is_empty());
    }

    fn bubble_node(opacity: f32) -> Node {
        Node::Bubble(xime_keyboard_core::BubbleNode {
            rect: xime_keyboard_core::Rect {
                x: 10.,
                y: 10.,
                w: 80.,
                h: 40.,
            },
            anchor_key: "q".into(),
            items: Vec::new(),
            selected: None,
            opacity,
        })
    }

    #[test]
    fn animate_overlay_fades_bubble_and_scales_press() {
        let press = Node::Overlay(OverlayNode {
            kind: "press".into(),
            content: vec![Node::RoundedRect(RoundedRectNode {
                rect: xime_keyboard_core::Rect {
                    x: 10.,
                    y: 20.,
                    w: 100.,
                    h: 40.,
                },
                radii: [8.0; 4],
                fill: Fill::Color(0xFF00_0000),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            })],
        });
        let pointer = Node::Overlay(OverlayNode {
            kind: "bubble_pointer".into(),
            content: vec![Node::RoundedRect(RoundedRectNode {
                rect: xime_keyboard_core::Rect {
                    x: 20.,
                    y: 50.,
                    w: 40.,
                    h: 10.,
                },
                radii: [8.0; 4],
                fill: Fill::Color(0xFF00_0000),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            })],
        });
        let anim = AnimSpec {
            duration_ms: 150,
            scale: 0.96,
        };
        // progress 0：气泡与指针透明，按压保持初始尺寸
        let start = animate_overlay_nodes(
            vec![press.clone(), pointer.clone(), bubble_node(1.0)],
            &anim,
            0.0,
        );
        match &start[0] {
            Node::Overlay(o) => match &o.content[0] {
                Node::RoundedRect(r) => assert_eq!((r.rect.x, r.rect.w), (10., 100.)),
                _ => panic!(),
            },
            _ => panic!(),
        }
        match &start[1] {
            Node::Overlay(o) => match &o.content[0] {
                Node::RoundedRect(r) => assert_eq!(r.opacity, 0.0),
                _ => panic!(),
            },
            _ => panic!(),
        }
        match &start[2] {
            Node::Bubble(b) => assert_eq!(b.opacity, 0.0),
            _ => panic!(),
        }
        // progress 1：气泡不透明，按压按 AnimSpec.scale 收缩（仅一次）
        let end = animate_overlay_nodes(vec![press, pointer, bubble_node(1.0)], &anim, 1.0);
        match &end[0] {
            Node::Overlay(o) => match &o.content[0] {
                Node::RoundedRect(r) => {
                    assert!((r.rect.w - 96.0).abs() < 1e-3);
                    assert!((r.rect.x - 12.0).abs() < 1e-3);
                    assert_eq!(r.opacity, 1.0);
                }
                _ => panic!(),
            },
            _ => panic!(),
        }
        match &end[1] {
            Node::Overlay(o) => match &o.content[0] {
                Node::RoundedRect(r) => assert_eq!(r.opacity, 1.0),
                _ => panic!(),
            },
            _ => panic!(),
        }
        match &end[2] {
            Node::Bubble(b) => assert_eq!(b.opacity, 1.0),
            _ => panic!(),
        }
    }
}
