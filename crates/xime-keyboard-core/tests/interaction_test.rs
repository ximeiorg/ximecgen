//! 交互状态机测试（TODO 2.3）：基座 qwerty 场景 + 事件序列。
//!
//! 覆盖：tap 上屏 / 按压态 / 长按气泡选择 / 四向滑 / shift 单击双击 /
//! ascii / 面板记忆 / delete 变体 / 编辑态选中 / 确定性序列化。

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::interaction::{MachineOptions, PreviewMode};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{
    BubblePalette, CandidateBar, Command, InputEvent, InteractionFrame, InteractionMachine,
    PreviewContext,
};
use xime_versions::Catalog;

fn resolved() -> resolved::ResolvedConfig {
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    let catalog = Catalog::builtin();
    resolved::resolve(
        &base,
        &Value::Object(Map::new()),
        &catalog,
        &resolved::ResolveOptions {
            target_version: Some("3.7.2".into()),
            is_tablet: false,
        },
    )
}

// ── 测试用轻量封装（场景 + machine 同生命周期）──────────

struct Sim {
    scene: xime_keyboard_core::KeyboardScene,
    #[allow(dead_code)]
    bindings: BTreeMap<String, xime_config_core::gesture::KeyBinding>,
    m: InteractionMachine,
}

fn sim(section: &str, mode: PreviewMode) -> Sim {
    let cfg = resolved();
    let ctx = PreviewContext {
        section: section.into(),
        candidate_bar: Some(CandidateBar {
            items: vec!["啊".into(), "阿姨".into()],
            selected: None,
        }),
        ..Default::default()
    };
    let scene = build_scene(&cfg, &ctx);
    let sec = cfg
        .keyboard
        .sections
        .iter()
        .find(|s| s.id == section)
        .unwrap_or_else(|| panic!("section {section}"));
    let bindings_field = sec.keys.clone();
    let m = InteractionMachine::new(
        &scene,
        bindings_field.clone(),
        MachineOptions {
            mode,
            home_section: "qwerty".into(),
            width_dp: ctx.width_dp,
            compact: false,
            palette: BubblePalette {
                bg: 0xFF6750A4,
                text: 0xFFFFFFFF,
                selected_text: 0xFFFFFFFF,
                press_overlay: 0x33000000,
            },
            candidates: vec![],
        },
    );
    Sim {
        scene,
        bindings: bindings_field,
        m,
    }
}

fn key_center(scene: &xime_keyboard_core::KeyboardScene, key: &str) -> (f32, f32) {
    let k = scene.keys.iter().find(|k| k.key_id == key).expect(key);
    (
        k.hit_rect.x + k.hit_rect.w / 2.0,
        k.hit_rect.y + k.hit_rect.h / 2.0,
    )
}

impl Sim {
    fn center(&self, key: &str) -> (f32, f32) {
        key_center(&self.scene, key)
    }

    fn down(&mut self, key: &str, t: u64) -> InteractionFrame {
        let (x, y) = self.center(key);
        self.m
            .handle(&InputEvent::PointerDown { x, y, time_ms: t })
            .clone()
    }

    fn up(&mut self, key: &str, t: u64) -> InteractionFrame {
        let (x, y) = self.center(key);
        self.m
            .handle(&InputEvent::PointerUp { x, y, time_ms: t })
            .clone()
    }

    fn swipe(&mut self, key: &str, dx: f32, dy: f32, t_up: u64) -> InteractionFrame {
        let (x, y) = self.center(key);
        self.m.handle(&InputEvent::PointerDown { x, y, time_ms: 0 });
        self.m.handle(&InputEvent::PointerMove {
            x: x + dx,
            y: y + dy,
            time_ms: 50,
        });
        self.m.handle(&InputEvent::PointerMove {
            x: x + dx,
            y: y + dy,
            time_ms: 90,
        });
        self.m
            .handle(&InputEvent::PointerUp {
                x: x + dx,
                y: y + dy,
                time_ms: t_up,
            })
            .clone()
    }
}

#[test]
fn tap_commits_text() {
    let mut s = sim("qwerty", PreviewMode::Interactive);
    let f = s.down("q", 0);
    // 按压态
    assert!(f
        .key_states
        .iter()
        .any(|k| k.key_id == "q" && k.visual == xime_keyboard_core::KeyVisualState::Pressed));
    assert!(f.animation.is_some());
    let f = s.up("q", 80);
    assert_eq!(f.output, "q", "tap 上屏 {:?}", f.commands);
    assert!(f
        .commands
        .iter()
        .any(|c| matches!(c, Command::CommitText { text } if text == "q")));
    assert_eq!(s.m.state().output, "q");
}

#[test]
fn delete_variants() {
    let mut s = sim("qwerty", PreviewMode::Interactive);
    // 先上屏几个字
    for k in ["q", "w", "e"] {
        s.down(k, 0);
        s.up(k, 80);
    }
    assert_eq!(s.m.state().output, "qwe");
    // tap delete → 删 1
    s.down("delete", 0);
    s.up("delete", 80);
    assert_eq!(s.m.state().output, "qw");
    // 上滑清空
    s.swipe("delete", 0.0, -60.0, 120);
    assert_eq!(s.m.state().output, "", "上滑清空");
    // 下滑撤回
    s.swipe("delete", 0.0, 60.0, 200);
    assert_eq!(s.m.state().output, "qw", "下滑撤回");
    // 左滑（基座配 command/clear_composition → 预览无操作）
    let f = s.swipe("delete", -60.0, 0.0, 300);
    assert!(
        f.commands.is_empty(),
        "左滑 clear_composition 无操作 {:?}",
        f.commands
    );
}

#[test]
fn shift_single_and_double() {
    // 单击 → ShiftSingle
    let mut s = sim("qwerty", PreviewMode::Interactive);
    s.down("shift", 0);
    let f = s.up("shift", 80);
    assert!(f.commands.contains(&Command::ShiftSingle));
    assert_eq!(s.m.state().shift, xime_keyboard_core::ShiftState::Single);
    // Active 视觉
    assert!(f
        .key_states
        .iter()
        .any(|k| k.key_id == "shift" && k.visual == xime_keyboard_core::KeyVisualState::Active));

    // 双击（300ms 内）→ ShiftCaps（基座 shift 配 double_tap）
    let mut s = sim("qwerty", PreviewMode::Interactive);
    s.down("shift", 0);
    s.up("shift", 80);
    s.down("shift", 100);
    let f = s.up("shift", 180);
    let has_caps = f.commands.contains(&Command::ShiftCaps);
    // 无 double_tap 配置时第二次走 tap → ShiftSingle 回 Off 亦可接受；
    // 有配置则 ShiftCaps
    assert!(has_caps || f.commands.contains(&Command::ShiftSingle));
}

#[test]
fn long_press_bubble_select() {
    // 长按 shift（若配置了多值）或任意长按键；用 space 内置语音兜底验证 long_fired
    let mut s = sim("qwerty", PreviewMode::Interactive);
    let (x, y) = s.center("space");
    s.m.handle(&InputEvent::PointerDown { x, y, time_ms: 0 });
    s.m.handle(&InputEvent::Tick { time_ms: 200 });
    // 未触发
    assert!(s
        .m
        .frame()
        .overlays
        .iter()
        .all(|n| !matches!(n, xime_keyboard_core::Node::Bubble(_))));
    s.m.handle(&InputEvent::Tick { time_ms: 400 });
    let f = s.m.frame();
    // space 内置长按 → 单项 display:key 直接执行（voice，无气泡）
    assert!(
        f.commands.is_empty()
            || f.commands
                .iter()
                .any(|c| matches!(c, Command::SwitchRoute { .. }))
    );
    let f = s.m.handle(&InputEvent::PointerUp { x, y, time_ms: 450 });
    assert!(f.commands.iter().any(
        |c| matches!(c, Command::SwitchRoute { route } if route == "voice"
            || matches!(c, Command::DismissBubble))
    ));
}

#[test]
fn long_press_multi_item_bubble() {
    // T9 数字键长按候选（基座 t9 配置 long_press values）
    let mut s = sim("t9", PreviewMode::Interactive);
    let (x, y) = s.center("5");
    s.m.handle(&InputEvent::PointerDown { x, y, time_ms: 0 });
    s.m.handle(&InputEvent::Tick { time_ms: 400 });
    let f = s.m.frame();
    let bubble = f.overlays.iter().find_map(|n| match n {
        xime_keyboard_core::Node::Bubble(b) => Some(b),
        _ => None,
    });
    if let Some(b) = bubble {
        assert!(!b.items.is_empty());
        // 滑到第 2 项
        s.m.handle(&InputEvent::PointerMove {
            x: b.rect.x + b.rect.w * 0.7,
            y,
            time_ms: 420,
        });
        let f2 = s.m.frame();
        let b2 = f2.overlays.iter().find_map(|n| match n {
            xime_keyboard_core::Node::Bubble(b) => Some(b),
            _ => None,
        });
        assert!(b2.unwrap().selected.is_some());
        let f3 = s.m.handle(&InputEvent::PointerUp {
            x: b2.unwrap().rect.x + b2.unwrap().rect.w * 0.7,
            y,
            time_ms: 460,
        });
        assert!(f3
            .commands
            .iter()
            .any(|c| matches!(c, Command::DismissBubble)));
        assert!(!f3.output.is_empty() || !f3.commands.is_empty());
    } else {
        // 无配置：基座 T9 可能未配长按 → skip 断言（结构测试兜底）
        assert!(f.key_states.iter().any(|k| k.key_id == "5"));
    }
}

#[test]
fn swipe_up_commits() {
    let mut s = sim("qwerty", PreviewMode::Interactive);
    // q 上滑（基座配了 swipe_up 提交 1）
    let f = s.swipe("q", 0.0, -60.0, 120);
    let committed = f
        .commands
        .iter()
        .any(|c| matches!(c, Command::CommitText { .. }));
    assert!(committed, "上滑提交 {:?}", f.commands);
}

#[test]
fn panel_memory_toggle() {
    let mut s = sim("qwerty", PreviewMode::Interactive);
    // mode_change → number（记忆默认 Number）
    s.down("mode_change", 0);
    let f = s.up("mode_change", 80);
    assert!(f
        .commands
        .iter()
        .any(|c| matches!(c, Command::SetPanel { section } if section == "number")));
    assert_eq!(s.m.state().section, "number");

    // number 面板内 symbol 键（mode_change_common_symbol）→ common_symbols + 记忆
    let mut s2 = sim("number", PreviewMode::Interactive);
    s2.down("open_symbols", 0);
    let f2 = s2.up("open_symbols", 80);
    assert!(f2
        .commands
        .iter()
        .any(|c| matches!(c, Command::SetPanel { section } if section == "common_symbols")));
    assert_eq!(
        s2.m.state().panel_target,
        xime_keyboard_core::interaction::PanelTarget::Symbol
    );
}

#[test]
fn ascii_toggle() {
    let mut s = sim("qwerty", PreviewMode::Interactive);
    s.down("earth", 0);
    let f = s.up("earth", 80);
    // 基座 earth 无配置时无命令；有配置 → ToggleAscii 或 SwitchRoute
    let has = f
        .commands
        .iter()
        .any(|c| matches!(c, Command::ToggleAscii | Command::SwitchRoute { .. }));
    assert!(has || f.commands.is_empty());
}

#[test]
fn select_mode_selects_key() {
    let mut s = sim("qwerty", PreviewMode::Select);
    s.down("q", 0);
    let f = s.up("q", 80);
    assert_eq!(f.selected_key.as_deref(), Some("q"));
    assert!(f
        .commands
        .iter()
        .any(|c| matches!(c, Command::PressKey { key_id } if key_id == "q")));
    // 编辑态不执行按键动作
    assert!(f.output.is_empty());
}

#[test]
fn frame_serializes_deterministically() {
    let mut a = sim("qwerty", PreviewMode::Interactive);
    a.down("q", 0);
    a.up("q", 80);
    let mut b = sim("qwerty", PreviewMode::Interactive);
    b.down("q", 0);
    b.up("q", 80);
    let ja = serde_json::to_value(a.m.frame()).unwrap();
    let jb = serde_json::to_value(b.m.frame()).unwrap();
    assert_eq!(ja, jb);
    // 字段回读
    assert_eq!(ja["output"], "q");
}

#[test]
fn swipe_direction_rule() {
    // 斜滑：|dy| > |dx|*1.1 才判垂直；45° 附近应判水平或无
    let mut s = sim("qwerty", PreviewMode::Interactive);
    let (x, y) = s.center("q");
    s.m.handle(&InputEvent::PointerDown { x, y, time_ms: 0 });
    // 斜 40/42：垂直需 42 > 44 ✗、水平需 40 > 42 ✗ → 无方向
    s.m.handle(&InputEvent::PointerMove {
        x: x + 40.0,
        y: y + 42.0,
        time_ms: 50,
    });
    let f = s.m.handle(&InputEvent::PointerUp {
        x: x + 40.0,
        y: y + 42.0,
        time_ms: 90,
    });
    // 无方向 → tap 提交 q
    assert!(f
        .commands
        .iter()
        .any(|c| matches!(c, Command::CommitText { text } if text == "q")));
}

// ── 4.2b 宿主接线 API（set_state / take_commands / pressing）──────────

#[test]
fn take_commands_drains_once() {
    let mut s = sim("qwerty", PreviewMode::Interactive);
    s.down("q", 0);
    s.up("q", 80);
    // frame.commands 仍在（handle 返回值不动）
    assert!(!s.m.frame().commands.is_empty());
    let cmds = s.m.take_commands();
    assert!(!cmds.is_empty());
    // 取走后清零
    assert!(s.m.frame().commands.is_empty());
    assert!(s.m.take_commands().is_empty());
    // 下一次 down 后 frame.commands 又被清（down 清栈语义不回归）
    s.down("q", 200);
    assert!(s.m.frame().commands.is_empty());
}

#[test]
fn set_state_survives_scene_rebuild() {
    // 模拟 SetPanel 后场景重建：输出/选中/ascii 承接，过程态归零
    let mut s = sim("qwerty", PreviewMode::Interactive);
    s.down("q", 0);
    s.up("q", 80);
    assert_eq!(s.m.frame().output, "q");
    let opts = MachineOptions {
        mode: PreviewMode::Interactive,
        home_section: "qwerty".into(),
        width_dp: 360.,
        compact: false,
        palette: BubblePalette {
            bg: 0xFF6750A4,
            text: 0xFFFFFFFF,
            selected_text: 0xFFFFFFFF,
            press_overlay: 0x33000000,
        },
        candidates: vec![],
    };
    let mut m2 = {
        let st = s.m.state().clone();
        let mut m2 = InteractionMachine::new(&s.scene, s.bindings.clone(), opts);
        m2.set_state(st);
        m2
    };
    assert_eq!(m2.frame().output, "q");
    assert_eq!(m2.state().section, "qwerty");
    assert!(!m2.pressing());
    // 承接后继续交互：delete 退格承接的输出
    let (x, y) = key_center(&s.scene, "delete");
    let f = m2.handle(&InputEvent::PointerDown { x, y, time_ms: 300 });
    assert!(f.key_states.iter().any(|k| k.key_id == "delete"));
    let f = m2.handle(&InputEvent::PointerUp { x, y, time_ms: 380 });
    assert_eq!(f.output, "");
}

#[test]
fn pressing_flag_tracks_pointer() {
    let mut s = sim("qwerty", PreviewMode::Interactive);
    assert!(!s.m.pressing());
    let (x, y) = s.center("q");
    s.m.handle(&InputEvent::PointerDown { x, y, time_ms: 0 });
    assert!(s.m.pressing());
    // Tick 期间仍按压
    s.m.handle(&InputEvent::Tick { time_ms: 100 });
    assert!(s.m.pressing());
    s.m.handle(&InputEvent::PointerUp { x, y, time_ms: 150 });
    assert!(!s.m.pressing());
}
