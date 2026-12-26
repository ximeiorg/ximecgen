//! Xime 配置生成器桌面应用（GPUI Kit 1.1.0；计划 §3.10）。
//!
//! 三栏工作台：左栏页签（模板库/我的工程/资源）+ 中栏预览舞台 + 右栏检查器，
//! 顶栏（项目/版本/命令）+ 底部状态栏。键盘预览为可复用 GPUI 组件
//! `xime-keyboard-gpui::KeyboardPreview`（阶段 4.2 正式接入，骨架期占位）。

use gpui_kit::*;

mod app;
mod form;
mod menu;
mod state;
mod ui;

use app::Workspace;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(
                // TitleBar 窗口选项：透明系统 titlebar + 交通灯定位 + 应用接管拖拽
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(120.0), px(80.0)),
                        size: size(px(1440.0), px(900.0)),
                    })),
                    ..gpui_kit::component::TitleBar::window_options()
                },
                cx,
                |window, cx| cx.new(|cx| Workspace::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}
