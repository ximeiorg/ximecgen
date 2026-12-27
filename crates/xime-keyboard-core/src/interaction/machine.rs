//! 交互状态机本体（`docs/scene-ir.md` §6、`docs/gesture-model.md`、
//! `docs/layout-geometry.md` §8 手势阈值/计时/气泡几何、`docs/action-registry.md`）。
//!
//! 纯预览反馈（不接真实 IME）：命中测试 → 手势判定（tap/double/long/四向滑）→
//! 动作解析（27 动作 + 9 命令闭集）→ `Command` 输出 + 输出区/Shift/面板/ascii 状态联动。
//! 宿主消费命令重建 `PreviewContext`（set_panel / toggle_ascii / shift）再出新场景。

use std::collections::BTreeMap;

use xime_config_core::gesture::{DisplayMode, KeyAction, KeyBinding};

use super::{AnimSpec, Command, Direction, InputEvent, InteractionFrame, KeyState, KeyVisualState};
use crate::ir::{
    BubbleItem, BubbleNode, Fill, KeyboardScene, Node, OverlayNode, Rect, RoundedRectNode,
};
use crate::layout::geometry::{
    bubble_scale, content_scale, BUBBLE_CORNER_RADIUS, BUBBLE_HEIGHT, BUBBLE_MIN_WIDTH_FACTOR,
    BUBBLE_SHOW_FACTOR, BUBBLE_TEXT_PADDING, LONG_PRESS_MOVE_TOLERANCE_DP, LONG_PRESS_MS,
    SWIPE_THRESHOLD_COMPACT_DP, SWIPE_THRESHOLD_COMPACT_HORIZONTAL_DP, SWIPE_THRESHOLD_DP,
};

/// 预览组件三模式（`docs/scene-ir.md` §6.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewMode {
    /// 模板卡片/缩略图：无交互。
    Static,
    /// 编辑态：点按选中键（高亮 + 定位配置）。
    Select,
    /// 模拟态：完整按键交互。
    #[default]
    Interactive,
}

/// `mode_change` 记忆目标（`SettingsPreferences.getModeChangeTargetIsNumber`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelTarget {
    #[default]
    Number,
    Symbol,
}

/// 气泡/按压配色（宿主从 `KeyboardPalette` 提取）。
#[derive(Debug, Clone, PartialEq)]
pub struct BubblePalette {
    /// 气泡底色（specialKeyLight/Dark）。
    pub bg: u32,
    /// 气泡文字色。
    pub text: u32,
    /// 选中项强调色（specialKeyTextColor）。
    pub selected_text: u32,
    /// 按压高亮覆盖色（darken 20% 近似）。
    pub press_overlay: u32,
}

/// 状态机选项。
#[derive(Debug, Clone)]
pub struct MachineOptions {
    pub mode: PreviewMode,
    /// 面板 back 键返回的宿主 section（缺省 qwerty）。
    pub home_section: String,
    /// 屏幕/画布宽（气泡夹取用）。
    pub width_dp: f32,
    /// 横屏紧凑键（阈值 15/30dp）。
    pub compact: bool,
    pub palette: BubblePalette,
    /// 候选列表（select_candidate 联动输出；缺省取场景候选栏）。
    pub candidates: Vec<String>,
}

/// 状态机持久状态（宿主可读回做场景重建）。
#[derive(Debug, Clone, PartialEq)]
pub struct InteractionState {
    pub section: String,
    pub shift: crate::ShiftState,
    pub is_ascii: bool,
    pub output: String,
    pub selected_key: Option<String>,
    /// mode_change 记忆目标。
    pub panel_target: PanelTarget,
    /// 上次清空前内容（下滑撤回）。
    pub last_cleared: String,
    /// 预览剪贴板（copy/cut/paste）。
    pub clipboard: String,
    /// 输出撤销栈（文本变更前快照，上限 50）。
    pub undo_stack: Vec<String>,
    /// 输出重做栈（新编辑清空）。
    pub redo_stack: Vec<String>,
    /// 上次上屏文本（repeat 目标）。
    pub last_input: String,
    /// 输出区全选高亮（select_all；下次编辑清除）。
    pub select_all: bool,
}

impl InteractionState {
    fn new(section: &str) -> Self {
        Self {
            section: section.to_string(),
            shift: crate::ShiftState::default(),
            is_ascii: false,
            output: String::new(),
            selected_key: None,
            panel_target: PanelTarget::Number,
            last_cleared: String::new(),
            clipboard: String::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_input: String::new(),
            select_all: false,
        }
    }
}

/// 一次按压的过程态。
struct Press {
    key: String,
    start: (f32, f32),
    start_time: u64,
    #[allow(dead_code)]
    rect: Rect,
    /// 长按是否已触发。
    long_fired: bool,
    /// 移动超过容差：取消长按。
    long_cancelled: bool,
    /// 下一次连发时间（长按 repeat）。
    repeat_next: Option<u64>,
    /// 直接执行型长按（单项且无气泡）：抬手时提交。
    long_direct: Option<KeyAction>,
    direction: Option<Direction>,
    /// 气泡（长按列表或滑动提示）。
    bubble: Option<BubbleLive>,
}

struct BubbleLive {
    items: Vec<BubbleItemData>,
    body: Rect,
    selected: Option<usize>,
}

struct BubbleItemData {
    label: String,
    action: KeyAction,
}

/// 双击窗口（shift 锁定）。
const DOUBLE_TAP_MS: u64 = 300;
/// 按压缩放动画参数。
const PRESS_ANIM_MS: u32 = 100;
const PRESS_ANIM_SCALE: f32 = 0.96;
/// 气泡淡入。
const BUBBLE_ANIM_MS: u32 = 150;

pub struct InteractionMachine {
    hits: Vec<(String, Rect)>,
    bindings: BTreeMap<String, KeyBinding>,
    opts: MachineOptions,
    state: InteractionState,
    press: Option<Press>,
    /// 上次 tap（键 + 时间），双击检测。
    last_tap: Option<(String, u64)>,
    frame: InteractionFrame,
}

impl InteractionMachine {
    pub fn new(
        scene: &KeyboardScene,
        bindings: BTreeMap<String, KeyBinding>,
        mut opts: MachineOptions,
    ) -> Self {
        let section = scene.context.section.clone();
        if opts.candidates.is_empty() {
            if let Some(bar) = &scene.context.candidate_bar {
                opts.candidates = bar.items.clone();
            }
        }
        let hits = scene
            .keys
            .iter()
            .map(|k| (k.key_id.clone(), k.hit_rect))
            .collect();
        let mut m = Self {
            hits,
            bindings,
            opts,
            state: InteractionState::new(&section),
            press: None,
            last_tap: None,
            frame: InteractionFrame::default(),
        };
        m.rebuild_frame();
        m
    }

    pub fn state(&self) -> &InteractionState {
        &self.state
    }

    pub fn frame(&self) -> &InteractionFrame {
        &self.frame
    }

    /// 是否有按压缩放进行中（宿主 Tick 门控 / 指针态查询）。
    pub fn pressing(&self) -> bool {
        self.press.is_some()
    }

    /// 替换持久状态（场景重建后承接输出/Shift/ascii/选中等；过程态归零）。
    pub fn set_state(&mut self, state: InteractionState) {
        self.state = state;
        self.press = None;
        self.last_tap = None;
        self.rebuild_frame();
    }

    /// 取走 commands（宿主消费副作用后清零；`handle` 返回值不动）。
    pub fn take_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.frame.commands)
    }

    /// 脚本回放直接注入命令（不经指针手势：`preview interact` 的
    /// clear_all/undo_clear/候选选择/循环方案/面板/路由等命令级事件）。
    /// 命令入帧并应用状态副作用（输出/Shift/ascii/面板 section），随后重建帧。
    pub fn apply_command(&mut self, cmd: &Command) {
        self.frame.commands.push(cmd.clone());
        self.apply_side_effects(std::slice::from_ref(cmd));
        self.rebuild_frame();
    }

    /// 喂事件，返回最新帧。
    pub fn handle(&mut self, ev: &InputEvent) -> &InteractionFrame {
        match ev {
            InputEvent::PointerDown { x, y, time_ms } => self.on_down(*x, *y, *time_ms),
            InputEvent::PointerMove { x, y, .. } => self.on_move(*x, *y),
            InputEvent::PointerUp { x, y, time_ms } => self.on_up(*x, *y, *time_ms),
            InputEvent::PointerCancel => {
                self.press = None;
                self.frame.commands.clear();
                self.rebuild_frame();
            }
            InputEvent::Tick { time_ms } => {
                let ready = self
                    .press
                    .as_ref()
                    .is_some_and(|p| !p.long_fired && !p.long_cancelled && p.direction.is_none());
                if ready && *time_ms - self.press.as_ref().unwrap().start_time >= LONG_PRESS_MS {
                    self.fire_long_press();
                }
                // 长按连发（repeat: true；内置 delete 长按重复删除）
                let mut cmds = Vec::new();
                if let Some(p) = self.press.as_mut() {
                    if p.long_fired {
                        let repeat_action = if let Some(a) = &p.long_direct {
                            a.repeat.then(|| (p.key.clone(), a.clone()))
                        } else {
                            p.bubble.as_ref().and_then(|b| {
                                let idx = b.selected.unwrap_or(0);
                                b.items.get(idx).and_then(|it| {
                                    it.action.repeat.then(|| (p.key.clone(), it.action.clone()))
                                })
                            })
                        };
                        if let Some((key, action)) = repeat_action {
                            let due = p.repeat_next.unwrap_or_else(|| *time_ms + 350);
                            if *time_ms >= due {
                                p.repeat_next = Some(*time_ms + 80);
                                self.run_action(&key, &action, &mut cmds);
                            } else if p.repeat_next.is_none() {
                                p.repeat_next = Some(due);
                            }
                        }
                    }
                }
                if !cmds.is_empty() {
                    self.frame.commands.extend(cmds);
                }
                self.rebuild_frame();
            }
        }
        &self.frame
    }

    // ── 命中/工具 ─────────────────────────────────────────

    fn hit_test(&self, x: f32, y: f32) -> Option<(String, Rect)> {
        self.hits.iter().find_map(|(id, r)| {
            (x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h).then(|| (id.clone(), *r))
        })
    }

    fn key_rect(&self, key: &str) -> Option<Rect> {
        self.hits.iter().find(|(id, _)| id == key).map(|(_, r)| *r)
    }

    fn binding(&self, key: &str) -> Option<&KeyBinding> {
        self.bindings.get(key)
    }

    fn threshold_v(&self) -> f32 {
        if self.opts.compact {
            SWIPE_THRESHOLD_COMPACT_DP
        } else {
            SWIPE_THRESHOLD_DP
        }
    }

    fn threshold_h(&self) -> f32 {
        if self.opts.compact {
            SWIPE_THRESHOLD_COMPACT_HORIZONTAL_DP
        } else {
            SWIPE_THRESHOLD_DP
        }
    }

    // ── 事件处理 ──────────────────────────────────────────

    fn on_down(&mut self, x: f32, y: f32, t: u64) {
        let hit = self.hit_test(x, y);
        self.state.selected_key = None;
        self.frame.commands.clear();
        self.press = hit.map(|(key, rect)| Press {
            key,
            start: (x, y),
            start_time: t,
            rect,
            long_fired: false,
            long_cancelled: false,
            repeat_next: None,
            long_direct: None,
            direction: None,
            bubble: None,
        });
        self.rebuild_frame();
    }

    fn on_move(&mut self, x: f32, y: f32) {
        if self.press.is_none() {
            return;
        }
        // 长按气泡已弹：按 x 更新选中项
        if self.press.as_ref().is_some_and(|p| p.long_fired) {
            if let Some(b) = self.press.as_mut().and_then(|p| p.bubble.as_mut()) {
                let n = b.items.len().max(1);
                let w = b.body.w / n as f32;
                let idx = ((x - b.body.x) / w).floor();
                b.selected = Some(idx.clamp(0.0, n as f32 - 1.0) as usize);
            }
            self.rebuild_frame();
            return;
        }

        let (key, start, long_fired) = {
            let p = self.press.as_ref().unwrap();
            (p.key.clone(), p.start, p.long_fired)
        };
        let dx = x - start.0;
        let dy = y - start.1;
        // 长按容差：未触发长按前移动超过 5dp 取消长按
        if !long_fired && dx.hypot(dy) > LONG_PRESS_MOVE_TOLERANCE_DP {
            if let Some(p) = self.press.as_mut() {
                p.long_cancelled = true;
            }
        }
        let tv = self.threshold_v();
        let th = self.threshold_h();

        // 方向判定：上下主导 |dy| > |dx|*1.1；左右主导 |dx| > |dy|
        let vertical = dy.abs() > dx.abs() * 1.1;
        let horizontal = dx.abs() > dy.abs();
        if vertical || horizontal {
            let dir = if vertical {
                if dy < 0.0 {
                    Direction::Up
                } else {
                    Direction::Down
                }
            } else if dx < 0.0 {
                Direction::Left
            } else {
                Direction::Right
            };
            let mag = if vertical { dy.abs() } else { dx.abs() };
            let thresh = if vertical { tv } else { th };
            let crossed = mag >= BUBBLE_SHOW_FACTOR * thresh;
            let committed = mag >= thresh;
            if let Some(action) = self.swipe_binding(&key, dir) {
                if committed {
                    if let Some(p) = self.press.as_mut() {
                        p.direction = Some(dir);
                    }
                }
                // 滑动气泡（bubble: true 且非纯 key 显示）
                if crossed && action.bubble && action.display != DisplayMode::Key {
                    self.open_swipe_bubble(&key, &action);
                }
            } else if key == "delete" && matches!(dir, Direction::Up | Direction::Down) && committed
            {
                // 内置 delete 变体：上滑清空 / 下滑撤回（无绑定配置）
                if let Some(p) = self.press.as_mut() {
                    p.direction = Some(dir);
                }
            }
        }
        self.rebuild_frame();
    }

    fn on_up(&mut self, x: f32, y: f32, t: u64) {
        let Some(p) = self.press.take() else {
            return;
        };
        let mut cmds = Vec::new();

        if p.long_fired {
            // 长按列表：松开提交选中项
            if let Some(b) = &p.bubble {
                let idx = b.selected.unwrap_or(0);
                if let Some(item) = b.items.get(idx) {
                    self.run_action(&p.key, &item.action, &mut cmds);
                }
            } else if let Some(a) = p.long_direct {
                self.run_action(&p.key, &a, &mut cmds);
            }
            cmds.push(Command::DismissBubble);
        } else if let Some(dir) = p.direction {
            self.run_swipe(&p.key, dir, &mut cmds);
        } else {
            // tap
            // 点按即选中键（模拟态也选中——右栏按键检查器跟随；
            // Select 态额外只发 PressKey 不跑动作）
            self.state.selected_key = Some(p.key.clone());
            if self.opts.mode == PreviewMode::Select {
                cmds.push(Command::PressKey {
                    key_id: p.key.clone(),
                });
            } else {
                let double_a = self
                    .binding(&p.key)
                    .and_then(|b| b.double_tap.as_ref())
                    .cloned();
                let tap_a = self.binding(&p.key).and_then(|b| b.tap.as_ref()).cloned();
                let is_double = double_a.is_some()
                    && self.last_tap.as_ref().is_some_and(|(k, ts)| {
                        *k == p.key && t.saturating_sub(*ts) <= DOUBLE_TAP_MS
                    });
                self.last_tap = Some((p.key.clone(), t));
                if is_double {
                    if let Some(a) = double_a {
                        self.run_action(&p.key, &a, &mut cmds);
                    }
                } else if let Some(a) = tap_a {
                    self.run_action(&p.key, &a, &mut cmds);
                } else {
                    self.builtin_tap(&p.key, &mut cmds);
                }
            }
        }

        let _ = (x, y); // 斜滑取消等细化留给 2.4+
        let _ = LONG_PRESS_MOVE_TOLERANCE_DP;
        self.press = None;
        self.frame.commands = cmds;
        self.rebuild_frame();
    }

    // ── 长按 ─────────────────────────────────────────────

    fn fire_long_press(&mut self) {
        let Some(p) = self.press.as_ref() else {
            return;
        };
        if p.long_fired || p.direction.is_some() {
            return;
        }
        let key = p.key.clone();
        let Some(rect) = self.key_rect(&key) else {
            return;
        };

        // 绑定长按值（无配置 → 内置：delete 重复 / space 语音）
        let configured: Vec<KeyAction> = self
            .binding(&key)
            .and_then(|b| b.long_press.as_ref())
            .map(|lp| lp.values.clone())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| builtin_long_press(&key));
        if configured.is_empty() {
            return;
        }

        if let Some(p) = self.press.as_mut() {
            p.long_fired = true;
        }

        // 单项且无气泡 → 直接执行（bubble: false / display: key）
        if configured.len() == 1
            && (configured[0].display == DisplayMode::Key || !configured[0].bubble)
        {
            if let Some(p) = self.press.as_mut() {
                p.long_direct = Some(configured.into_iter().next().unwrap());
            }
            return;
        }

        // 弹气泡列表
        let scale = bubble_scale(content_scale(rect.h));
        let items: Vec<BubbleItemData> = configured
            .iter()
            .map(|a| BubbleItemData {
                label: a.display_text().to_string(),
                action: a.clone(),
            })
            .collect();
        let body = bubble_body(self.opts.width_dp, &rect, &items, scale);
        if let Some(p) = self.press.as_mut() {
            p.bubble = Some(BubbleLive {
                items,
                body,
                selected: None,
            });
        }
    }

    fn open_swipe_bubble(&mut self, key: &str, action: &KeyAction) {
        let already = self.press.as_ref().is_some_and(|p| p.bubble.is_some());
        if already {
            return;
        }
        let Some(rect) = self.key_rect(key) else {
            return;
        };
        let scale = bubble_scale(content_scale(rect.h));
        let items = vec![BubbleItemData {
            label: action.display_text().to_string(),
            action: action.clone(),
        }];
        let body = bubble_body(self.opts.width_dp, &rect, &items, scale);
        if let Some(p) = self.press.as_mut() {
            p.bubble = Some(BubbleLive {
                items,
                body,
                selected: Some(0),
            });
        }
    }

    // ── 手势槽位/动作 ─────────────────────────────────────

    fn swipe_binding(&self, key: &str, dir: Direction) -> Option<KeyAction> {
        let b = self.binding(key)?;
        let a = match dir {
            Direction::Up => b.swipe_up.as_ref(),
            Direction::Down => b.swipe_down.as_ref(),
            Direction::Left => b.swipe_left.as_ref(),
            Direction::Right => b.swipe_right.as_ref(),
        };
        a.cloned().or_else(|| {
            // 左右未配置：内置光标移动
            match dir {
                Direction::Left => Some(cursor_action(-1)),
                Direction::Right => Some(cursor_action(1)),
                _ => None,
            }
        })
    }

    fn run_swipe(&mut self, key: &str, dir: Direction, cmds: &mut Vec<Command>) {
        // 内置 delete 变体（无绑定配置）：上滑清空 / 下滑撤回 / 左右光标
        let slot_bound = self.binding(key).is_some_and(|b| match dir {
            Direction::Up => b.swipe_up.is_some(),
            Direction::Down => b.swipe_down.is_some(),
            Direction::Left => b.swipe_left.is_some(),
            Direction::Right => b.swipe_right.is_some(),
        });
        if key == "delete" && !slot_bound {
            match dir {
                Direction::Up => cmds.push(Command::ClearAll),
                Direction::Down => cmds.push(Command::UndoClear),
                Direction::Left => cmds.push(Command::MoveCursor { delta: -1 }),
                Direction::Right => cmds.push(Command::MoveCursor { delta: 1 }),
            }
            return;
        }
        if let Some(a) = self.swipe_binding(key, dir) {
            self.run_action(key, &a, cmds);
        }
    }

    fn builtin_tap(&mut self, key: &str, cmds: &mut Vec<Command>) {
        match key {
            "delete" => cmds.push(Command::Delete { count: 1 }),
            "enter" | "newline" => cmds.push(Command::CommitText { text: "\n".into() }),
            "space" | "space_bar" | "space_key" => {
                cmds.push(Command::CommitText { text: " ".into() })
            }
            "tab" => cmds.push(Command::CommitText { text: "\t".into() }),
            "shift" | "shift_left" | "shift_right" => cmds.push(Command::ShiftSingle),
            // 内置功能键（无绑定，基座行为）
            "open_symbols" => {
                self.state.panel_target = PanelTarget::Symbol;
                self.set_panel("common_symbols", cmds);
            }
            "back" | "back_right" => {
                let home = self.opts.home_section.clone();
                self.set_panel(&home, cmds);
            }
            _ => {}
        }
    }

    /// 动作执行 → Command + 状态联动（预览近似）。
    fn run_action(&mut self, key: &str, a: &KeyAction, cmds: &mut Vec<Command>) {
        let act = a.action.as_deref().unwrap_or("");
        match act {
            "commit" | "send_rime" | "commit_literal_digit" => {
                let text = if a.explicit_action && !a.value.is_empty() {
                    a.value.clone()
                } else {
                    let t = a.display_text();
                    if t.is_empty() {
                        a.label.clone()
                    } else {
                        t.to_string()
                    }
                };
                if !text.is_empty() {
                    cmds.push(Command::CommitText { text });
                }
            }
            "command" => match a.value.as_str() {
                "mode_change" => {
                    let target = match self.state.panel_target {
                        PanelTarget::Number => "number",
                        PanelTarget::Symbol => "common_symbols",
                    };
                    self.set_panel(target, cmds);
                }
                "mode_change_number" => {
                    self.state.panel_target = PanelTarget::Number;
                    self.set_panel("number", cmds);
                }
                "mode_change_common_symbol" => {
                    self.state.panel_target = PanelTarget::Symbol;
                    self.set_panel("common_symbols", cmds);
                }
                "shift_single" => cmds.push(Command::ShiftSingle),
                "shift_caps" => cmds.push(Command::ShiftCaps),
                "emoji" => cmds.push(Command::SwitchRoute {
                    route: "emoji".into(),
                }),
                "symbol" => cmds.push(Command::SwitchRoute {
                    route: "symbol".into(),
                }),
                "clear_composition" => {}
                "show_ime_picker" => cmds.push(Command::SwitchRoute {
                    route: "ime_picker".into(),
                }),
                _ => {}
            },
            "toggle_shift" => cmds.push(Command::ShiftSingle),
            "toggle_ascii" => cmds.push(Command::ToggleAscii),
            "toggle_symbols" => self.set_panel("common_symbols", cmds),
            "switch_route" => {
                let route = if a.value.is_empty() {
                    "emoji"
                } else {
                    &a.value
                };
                cmds.push(Command::SwitchRoute {
                    route: route.to_string(),
                });
            }
            "delete" => cmds.push(Command::Delete { count: 1 }),
            "enter" | "newline" => cmds.push(Command::CommitText { text: "\n".into() }),
            "space" => cmds.push(Command::CommitText { text: " ".into() }),
            "tab" => cmds.push(Command::CommitText { text: "\t".into() }),
            "clear_all" => cmds.push(Command::ClearAll),
            "undo_clear" => cmds.push(Command::UndoClear),
            "repeat_space" => {
                let times = a.value.parse().unwrap_or(5);
                cmds.push(Command::RepeatSpace { times });
            }
            "select_candidate" => {
                let idx = a.value.parse::<usize>().unwrap_or(1).saturating_sub(1);
                cmds.push(Command::SelectCandidate { index: idx });
            }
            "cycle_schema" => cmds.push(Command::CycleSchema),
            "cursor_left" => cmds.push(Command::MoveCursor { delta: -1 }),
            "cursor_right" => cmds.push(Command::MoveCursor { delta: 1 }),
            "line_start" => cmds.push(Command::MoveCursor { delta: i32::MIN }),
            "line_end" => cmds.push(Command::MoveCursor { delta: i32::MAX }),
            "voice" => cmds.push(Command::SwitchRoute {
                route: "voice".into(),
            }),
            // 编辑器菜单动作（GESTURE_ACTIONS 闭集内；输出区/预览剪贴板语义）
            "select_all" => cmds.push(Command::SelectAll),
            "copy" => cmds.push(Command::Copy),
            "cut" => cmds.push(Command::Cut),
            "paste" => cmds.push(Command::Paste),
            "undo" => cmds.push(Command::Undo),
            // redo 不在 Xime 闭集（注册表无此项），预览补全 undo 对偶
            "redo" => cmds.push(Command::Redo),
            "repeat" => cmds.push(Command::Repeat),
            _ => {
                let _ = key; // none/未知 → 预览无操作
            }
        }
        self.apply_side_effects(cmds);
    }

    fn set_panel(&mut self, section: &str, cmds: &mut Vec<Command>) {
        cmds.push(Command::SetPanel {
            section: section.to_string(),
        });
        self.state.section = section.to_string();
    }

    /// 编辑快照（输出文本变更前调用）：压 undo 栈（上限 50）+ 清 redo 栈。
    fn push_undo(&mut self) {
        self.state.undo_stack.push(self.state.output.clone());
        if self.state.undo_stack.len() > 50 {
            self.state.undo_stack.remove(0);
        }
        self.state.redo_stack.clear();
    }

    /// 命令 → 状态机内部状态（输出区/shift/ascii）。
    fn apply_side_effects(&mut self, cmds: &[Command]) {
        for c in cmds {
            match c {
                Command::CommitText { text } => {
                    self.push_undo();
                    self.state.output.push_str(text);
                    self.state.last_input = text.clone();
                    self.state.select_all = false;
                }
                Command::Delete { count } => {
                    let n = self
                        .state
                        .output
                        .chars()
                        .count()
                        .saturating_sub(*count as usize);
                    self.push_undo();
                    self.state.output = self.state.output.chars().take(n).collect();
                    self.state.select_all = false;
                }
                Command::ClearAll => {
                    self.state.last_cleared = self.state.output.clone();
                    self.push_undo();
                    self.state.output.clear();
                    self.state.select_all = false;
                }
                Command::UndoClear => {
                    self.push_undo();
                    self.state.output = self.state.last_cleared.clone();
                    self.state.select_all = false;
                }
                Command::RepeatSpace { times } => {
                    let text = " ".repeat(*times as usize);
                    self.push_undo();
                    self.state.output.push_str(&text);
                    self.state.last_input = text;
                    self.state.select_all = false;
                }
                Command::SelectCandidate { index } => {
                    let text = self
                        .opts
                        .candidates
                        .get(*index)
                        .cloned()
                        .unwrap_or_else(|| " ".to_string());
                    self.push_undo();
                    self.state.output.push_str(&text);
                    self.state.last_input = text;
                    self.state.select_all = false;
                }
                // 编辑器菜单动作（输出区/预览剪贴板；手势与脚本注入同路）
                Command::SelectAll => {
                    self.state.select_all = !self.state.output.is_empty();
                }
                Command::Copy => self.state.clipboard = self.state.output.clone(),
                Command::Cut => {
                    self.state.clipboard = self.state.output.clone();
                    self.push_undo();
                    self.state.output.clear();
                    self.state.select_all = false;
                }
                Command::Paste => {
                    if !self.state.clipboard.is_empty() {
                        self.push_undo();
                        self.state.output.push_str(&self.state.clipboard);
                        self.state.last_input = self.state.clipboard.clone();
                        self.state.select_all = false;
                    }
                }
                Command::Undo => {
                    if let Some(prev) = self.state.undo_stack.pop() {
                        self.state.redo_stack.push(self.state.output.clone());
                        self.state.output = prev;
                        self.state.select_all = false;
                    }
                }
                Command::Redo => {
                    if let Some(next) = self.state.redo_stack.pop() {
                        self.state.undo_stack.push(self.state.output.clone());
                        self.state.output = next;
                        self.state.select_all = false;
                    }
                }
                Command::Repeat => {
                    if !self.state.last_input.is_empty() {
                        self.push_undo();
                        self.state.output.push_str(&self.state.last_input);
                        self.state.select_all = false;
                    }
                }
                Command::ShiftSingle => {
                    self.state.shift = if self.state.shift == crate::ShiftState::Off {
                        crate::ShiftState::Single
                    } else {
                        crate::ShiftState::Off
                    };
                }
                Command::ShiftCaps => self.state.shift = crate::ShiftState::Caps,
                Command::ToggleAscii => self.state.is_ascii = !self.state.is_ascii,
                // 脚本注入路径（apply_command）不经 set_panel：section 联动在此补齐
                //（set_panel 调用方已先行赋值，幂等）
                Command::SetPanel { section } => self.state.section = section.clone(),
                _ => {}
            }
        }
    }

    // ── 帧组装 ────────────────────────────────────────────

    fn rebuild_frame(&mut self) {
        let mut key_states = Vec::new();
        let mut overlays: Vec<Node> = Vec::new();
        let mut animation = None;

        // Shift/选中键 Active 视觉
        if self.state.shift != crate::ShiftState::Off && self.key_rect("shift").is_some() {
            key_states.push(KeyState {
                key_id: "shift".into(),
                visual: KeyVisualState::Active,
            });
        }
        if let Some(sel) = &self.state.selected_key {
            if !key_states.iter().any(|k| &k.key_id == sel) {
                key_states.push(KeyState {
                    key_id: sel.clone(),
                    visual: KeyVisualState::Active,
                });
            }
        }

        // 按压态 + 高亮 + 气泡
        if let Some(p) = &self.press {
            if let Some(rect) = self.key_rect(&p.key) {
                key_states.push(KeyState {
                    key_id: p.key.clone(),
                    visual: KeyVisualState::Pressed,
                });
                overlays.push(Node::Overlay(OverlayNode {
                    kind: "press".into(),
                    content: vec![Node::RoundedRect(RoundedRectNode {
                        rect,
                        radii: [8.0; 4],
                        fill: Fill::Color(self.opts.palette.press_overlay),
                        opacity: 1.0,
                        shadow: None,
                        rim: None,
                        blur_radius: None,
                    })],
                }));
            }
            animation = Some(AnimSpec {
                duration_ms: PRESS_ANIM_MS,
                scale: PRESS_ANIM_SCALE,
            });

            if let Some(b) = &p.bubble {
                let kr = self.key_rect(&p.key).unwrap_or(b.body);
                // pointer：主体底部延伸至键上半部
                let pointer = Rect {
                    x: kr.x,
                    y: b.body.y + b.body.h,
                    w: kr.w,
                    h: (kr.y + kr.h * 0.5) - (b.body.y + b.body.h),
                };
                if pointer.h > 0.0 {
                    overlays.push(Node::Overlay(OverlayNode {
                        kind: "bubble_pointer".into(),
                        content: vec![Node::RoundedRect(RoundedRectNode {
                            rect: pointer,
                            radii: [BUBBLE_CORNER_RADIUS; 4],
                            fill: Fill::Color(self.opts.palette.bg),
                            opacity: 1.0,
                            shadow: None,
                            rim: None,
                            blur_radius: None,
                        })],
                    }));
                }
                // 气泡主体（items 等分主体宽）
                let n = b.items.len().max(1);
                let iw = b.body.w / n as f32;
                let items_ir: Vec<BubbleItem> = b
                    .items
                    .iter()
                    .enumerate()
                    .map(|(i, it)| BubbleItem {
                        rect: Rect {
                            x: b.body.x + i as f32 * iw,
                            y: b.body.y,
                            w: iw,
                            h: b.body.h,
                        },
                        label: it.label.clone(),
                        icon: None,
                    })
                    .collect();
                overlays.push(Node::Bubble(BubbleNode {
                    rect: b.body,
                    anchor_key: p.key.clone(),
                    items: items_ir,
                    selected: b.selected,
                    opacity: 1.0,
                }));
                animation = Some(AnimSpec {
                    duration_ms: BUBBLE_ANIM_MS,
                    scale: 1.0,
                });
            }
        }

        // commands 保留（on_up 写入后重建不清）
        let keep_cmds = std::mem::take(&mut self.frame.commands);
        self.frame = InteractionFrame {
            key_states,
            commands: keep_cmds,
            overlays,
            animation,
            output: self.state.output.clone(),
            select_all: self.state.select_all,
            shift: Some(self.state.shift),
            is_ascii: self.state.is_ascii,
            section: Some(self.state.section.clone()),
            selected_key: self.state.selected_key.clone(),
        };
    }
}

/// 内置长按默认（无配置）。
fn builtin_long_press(key: &str) -> Vec<KeyAction> {
    match key {
        "delete" => vec![KeyAction {
            action: Some("delete".into()),
            value: String::new(),
            label: "删除".into(),
            display: DisplayMode::Key,
            repeat: true,
            ..Default::default()
        }],
        "space" => vec![KeyAction {
            action: Some("voice".into()),
            value: String::new(),
            label: "语音".into(),
            display: DisplayMode::Key,
            ..Default::default()
        }],
        _ => Vec::new(),
    }
}

/// 气泡主体几何：键上方 40dp×scale、最小宽 = 键宽×1.8、水平夹屏幕 4dp；
/// 上方放不下翻键下方。
fn bubble_body(width_dp: f32, key_rect: &Rect, items: &[BubbleItemData], scale: f32) -> Rect {
    let pad = BUBBLE_TEXT_PADDING * scale;
    let text_size = 16.0 * scale;
    let content_w: f32 = items
        .iter()
        .map(|i| crate::layout::estimate_text_width(&i.label, text_size) + 2.0 * pad)
        .sum::<f32>()
        + 2.0 * pad;
    let w = (content_w.max(key_rect.w * BUBBLE_MIN_WIDTH_FACTOR)).min((width_dp - 8.0).max(0.0));
    let x = (key_rect.x + key_rect.w / 2.0 - w / 2.0).clamp(4.0, (width_dp - w - 4.0).max(4.0));
    let h = BUBBLE_HEIGHT * scale;
    // 键上方优先；顶部放不下翻下方
    let above = key_rect.y - h - 4.0;
    let y = if above >= 0.0 {
        above
    } else {
        key_rect.y + key_rect.h + 4.0
    };
    Rect { x, y, w, h }
}

/// 内置光标动作。
fn cursor_action(delta: i32) -> KeyAction {
    KeyAction {
        action: Some(
            if delta < 0 {
                "cursor_left"
            } else {
                "cursor_right"
            }
            .into(),
        ),
        value: String::new(),
        label: String::new(),
        ..Default::default()
    }
}
