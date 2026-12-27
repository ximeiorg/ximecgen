//! `InteractionMachine::apply_command` 脚本注入测试（`preview interact` 命令级事件）：
//! 命令入帧 + 状态副作用（输出/删除/清空撤回/候选/Shift/ascii/面板 section/重复空格）。

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::interaction::{InteractionMachine, MachineOptions, PreviewMode};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{
    BubblePalette, CandidateBar, Command, InteractionFrame, PreviewContext, ShiftState,
};
use xime_versions::Catalog;

fn sim() -> InteractionMachine {
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    let catalog = Catalog::builtin();
    let cfg = resolved::resolve(
        &base,
        &Value::Object(Map::new()),
        &catalog,
        &resolved::ResolveOptions {
            target_version: Some("3.7.2".into()),
            is_tablet: false,
        },
    );
    let ctx = PreviewContext {
        section: "qwerty".into(),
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
        .find(|s| s.id == "qwerty")
        .unwrap_or_else(|| panic!("section qwerty"));
    let bindings: BTreeMap<String, xime_config_core::gesture::KeyBinding> = sec.keys.clone();
    InteractionMachine::new(
        &scene,
        bindings,
        MachineOptions {
            mode: PreviewMode::Interactive,
            home_section: "qwerty".into(),
            width_dp: ctx.width_dp,
            compact: false,
            palette: BubblePalette {
                bg: 0xFF6750A4,
                text: 0xFFFFFFFF,
                selected_text: 0xFFFFFFFF,
                press_overlay: 0x33000000,
            },
            candidates: vec!["啊".into(), "阿姨".into()],
        },
    )
}

fn apply(m: &mut InteractionMachine, cmd: Command) -> InteractionFrame {
    m.apply_command(&cmd);
    m.frame().clone()
}

#[test]
fn apply_command_commit_and_delete() {
    let mut m = sim();
    let f = apply(
        &mut m,
        Command::CommitText {
            text: "你好".into(),
        },
    );
    assert_eq!(m.state().output, "你好");
    assert!(f
        .commands
        .iter()
        .any(|c| matches!(c, Command::CommitText { text } if text == "你好")));
    // 取走一次即清空
    assert_eq!(m.take_commands().len(), 1);
    assert!(m.frame().commands.is_empty());

    let f = apply(&mut m, Command::Delete { count: 1 });
    assert_eq!(m.state().output, "你");
    assert!(f
        .commands
        .iter()
        .any(|c| matches!(c, Command::Delete { count: 1 })));
}

#[test]
fn apply_command_clear_and_undo() {
    let mut m = sim();
    apply(&mut m, Command::CommitText { text: "ab".into() });
    apply(&mut m, Command::ClearAll);
    assert_eq!(m.state().output, "");
    assert_eq!(m.state().last_cleared, "ab");
    apply(&mut m, Command::UndoClear);
    assert_eq!(m.state().output, "ab");
}

#[test]
fn apply_command_select_candidate() {
    let mut m = sim();
    // 0 起下标；越界退化空格
    apply(&mut m, Command::SelectCandidate { index: 1 });
    assert_eq!(m.state().output, "阿姨");
    apply(&mut m, Command::SelectCandidate { index: 9 });
    assert_eq!(m.state().output, "阿姨 ");
}

#[test]
fn apply_command_shift_and_ascii() {
    let mut m = sim();
    let f = apply(&mut m, Command::ShiftSingle);
    assert_eq!(m.state().shift, ShiftState::Single);
    assert_eq!(f.shift, Some(ShiftState::Single));
    apply(&mut m, Command::ShiftSingle);
    assert_eq!(m.state().shift, ShiftState::Off);
    apply(&mut m, Command::ShiftCaps);
    assert_eq!(m.state().shift, ShiftState::Caps);
    let f = apply(&mut m, Command::ToggleAscii);
    assert!(m.state().is_ascii);
    assert!(f.is_ascii);
}

#[test]
fn apply_command_panel_sets_section() {
    let mut m = sim();
    let f = apply(
        &mut m,
        Command::SetPanel {
            section: "number".into(),
        },
    );
    // 副作用补齐：注入路径 state.section 同步（宿主重建承接）
    assert_eq!(m.state().section, "number");
    assert_eq!(f.section.as_deref(), Some("number"));
    assert!(f
        .commands
        .iter()
        .any(|c| matches!(c, Command::SetPanel { section } if section == "number")));
}

#[test]
fn apply_command_repeat_space_and_misc() {
    let mut m = sim();
    apply(&mut m, Command::RepeatSpace { times: 3 });
    assert_eq!(m.state().output, "   ");
    // 无状态副作用的命令：入帧即可
    let f = apply(&mut m, Command::CycleSchema);
    assert!(f.commands.iter().any(|c| matches!(c, Command::CycleSchema)));
    let f = apply(&mut m, Command::PressKey { key_id: "q".into() });
    assert!(f
        .commands
        .iter()
        .any(|c| matches!(c, Command::PressKey { key_id } if key_id == "q")));
    let f = apply(
        &mut m,
        Command::SwitchRoute {
            route: "emoji".into(),
        },
    );
    assert!(f
        .commands
        .iter()
        .any(|c| matches!(c, Command::SwitchRoute { route } if route == "emoji")));
}
