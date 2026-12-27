//! 导出到手机：Xime 无线导入 LAN 发现 + multipart 推送对话框。
//!
//! 流程：打开对话框 → 主网卡 /24 + 回环自动扫描（5000–5099，
//! `/config` 指纹验明）→ 选中设备 → `POST /upload` 推当前
//! `xime.custom.yaml` → 回执（kind/message）。手填 URL 兜底
//! （扫码/已知地址）。阻塞网络活走后台执行器（schedule_save 同款）。

use xime_device_link::{DeviceCandidate, LayoutPayload, PushReceipt};
use xime_workspace::device::{self, ScanTuning};

use super::*;

/// 扫描状态。
pub enum DeviceScan {
    Idle,
    Scanning,
    Done(Vec<DeviceCandidate>),
    Err(String),
}

/// 推送进度/回执。
pub enum DevicePushState {
    Pushing,
    Ok(PushReceipt),
    Err(String),
}

/// 二维码图片扩展名（v1 解 PNG；手机截图即 PNG，照片 jpg/heic 后续）。
pub(super) fn is_qr_image_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
}

impl Workspace {
    /// 启动扫描（打开对话框/重新扫描）。
    pub(super) fn device_scan_start(&mut self, cx: &mut Context<Self>) {
        self.device_scan = DeviceScan::Scanning;
        self.device_sel = None;
        self.device_push = None;
        let weak = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| {
            // 阻塞 LAN 扫描走后台执行器（~1s 量级，255 台并发）
            let hits = device::discover(&ScanTuning::default());
            cx.update(|cx| {
                if let Some(t) = weak.upgrade() {
                    t.update(cx, |t, cx| {
                        t.device_scan = match hits {
                            Ok(h) => {
                                t.status = format!("扫描到 {} 台 Xime 无线导入", h.len()).into();
                                if t.device_sel.is_none() {
                                    t.device_sel = h.first().and_then(|c| c.address.clone());
                                }
                                DeviceScan::Done(h)
                            }
                            Err(e) => DeviceScan::Err(e.to_string()),
                        };
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    /// 推送当前 custom YAML 到选中设备。
    pub(super) fn device_push_start(&mut self, cx: &mut Context<Self>) {
        let Some(device) = self.device_sel.clone() else {
            self.status = "先选择设备（或手填 URL）".into();
            cx.notify();
            return;
        };
        let payload = match self.build_xly_bytes() {
            // 统一 .xly 布局包：Xime 端 /upload 路由 LAYOUT_PACKAGE 解压到 rime/
            Ok((bytes, manifest)) => LayoutPayload::XlyPackage {
                file_name: format!("{}.xly", self.project.name()),
                package: bytes,
                manifest,
            },
            Err(e) => {
                self.status = format!("打包失败：{e}").into();
                self.device_push = Some(DevicePushState::Err(e));
                cx.notify();
                return;
            }
        };
        // 推送前门禁（7.2，与 CLI `device push` 同源）：硬失败即错；软告警并入状态
        let gate = match device::push_gate(
            self.project.dir.as_deref().map(std::path::Path::new),
            &payload,
        ) {
            Ok(w) => w,
            Err(e) => {
                self.status = format!("推送失败：{e}").into();
                self.device_push = Some(DevicePushState::Err(e.to_string()));
                cx.notify();
                return;
            }
        };
        let gate_note = if gate.is_empty() {
            String::new()
        } else {
            format!("；gate {} 告警", gate.len())
        };
        self.device_push = Some(DevicePushState::Pushing);
        cx.notify();
        let weak = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| {
            // 推送编排与 CLI `device push` 同源：预检（不可达即错）+ multipart 上传
            let result = device::push_checked(
                &device,
                &payload,
                &ScanTuning {
                    connect_ms: None,
                    read_ms: None,
                },
            );
            cx.update(|cx| {
                if let Some(t) = weak.upgrade() {
                    t.update(cx, |t, cx| {
                        t.device_push = Some(match result {
                            Ok((_mode, r)) => {
                                t.status = format!(
                                    "已推送 {}（{}{gate_note}）",
                                    device,
                                    r.detail.as_deref().unwrap_or("导入成功")
                                )
                                .into();
                                DevicePushState::Ok(r)
                            }
                            Err(e) => {
                                t.status = format!("推送失败：{e}").into();
                                DevicePushState::Err(e.to_string())
                            }
                        });
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    /// 拖入二维码截图 → 解码 → 落手填 URL 框并选中（扫码配对；
    /// 与 CLI `device pair` 同源解码 `xime_device_link::qr`）。
    pub(super) fn device_qr_drop(
        &mut self,
        path: std::path::PathBuf,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                self.status = format!("二维码图片读取失败：{e}").into();
                cx.notify();
                return;
            }
        };
        match device::decode_qr(&bytes) {
            Ok(address) => {
                self.device_url
                    .update(cx, |i, cx| i.set_value(address.clone(), window, cx));
                self.device_sel = Some(address.clone());
                self.device_push = None;
                self.status = format!("二维码 → {address}").into();
                cx.notify();
            }
            Err(e) => {
                self.status = format!("二维码解码失败：{e}").into();
                cx.notify();
            }
        }
    }

    /// 手填 URL → 选中。
    pub(super) fn device_url_commit(&mut self, cx: &mut Context<Self>) {
        let url = self
            .device_url
            .read(cx)
            .value()
            .to_string()
            .trim()
            .to_string();
        if url.is_empty() {
            return;
        }
        self.device_sel = Some(url);
        self.status = "已选手动设备".into();
        cx.notify();
    }

    pub(super) fn render_device_push(
        &mut self,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
        let scrim_weak = weak.clone();

        // 扫描状态行 + 重新扫描
        let scan_row = {
            let w = weak.clone();
            let status_text = match &self.device_scan {
                DeviceScan::Idle | DeviceScan::Scanning => "正在扫描同网段 5000–5099…".to_string(),
                DeviceScan::Err(e) => format!("扫描失败：{e}"),
                DeviceScan::Done(v) if v.is_empty() => {
                    "未发现设备（手机先开 Xime 设置 → 无线导入）".to_string()
                }
                DeviceScan::Done(v) => format!("发现 {} 台设备", v.len()),
            };
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rems(0.5))
                .child(
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(status_text),
                )
                .child({
                    let w2 = w.clone();
                    div()
                        .id("dev-rescan")
                        .cursor_pointer()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .hover(|s| s.text_color(colors.foreground))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            if let Some(t) = w2.upgrade() {
                                t.update(cx, |t, cx| t.device_scan_start(cx));
                            }
                        })
                        .child("重新扫描")
                })
        };

        // 设备列表
        let list = match &self.device_scan {
            DeviceScan::Done(v) if !v.is_empty() => {
                let mut col = div().flex().flex_col().gap(px(2.));
                for c in v {
                    let addr = c.address.clone().unwrap_or_else(|| c.id.clone());
                    let active = self.device_sel.as_deref() == Some(addr.as_str());
                    let addr_for_row = addr.clone();
                    let addr_child = addr.clone();
                    let w = weak.clone();
                    col = col.child(
                        div()
                            .id(gpui_kit::ElementId::from(format!("dev-{addr}")))
                            .cursor_pointer()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rems(0.5))
                            .px(rems(0.5))
                            .py(rems(0.25))
                            .rounded_md()
                            .bg(if active {
                                colors.sidebar_accent.opacity(0.7)
                            } else {
                                colors.muted.opacity(0.35)
                            })
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                if let Some(t) = w.upgrade() {
                                    t.update(cx, |t, cx| {
                                        t.device_sel = Some(addr_for_row.clone());
                                        cx.notify();
                                    });
                                }
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(colors.foreground)
                                    .child(addr_child),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child(c.mode.clone().unwrap_or_default()),
                            )
                            .child(if active { "●" } else { "○" }),
                    );
                }
                col
            }
            _ => div(),
        };

        // 手动 URL
        let manual = {
            let w = weak.clone();
            div()
                .flex()
                .flex_row()
                .gap(rems(0.375))
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&self.device_url).cleanable(true)),
                )
                .child(
                    div()
                        .id("dev-url-go")
                        .cursor_pointer()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .hover(|s| s.text_color(colors.foreground))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            if let Some(t) = w.upgrade() {
                                t.update(cx, |t, cx| t.device_url_commit(cx));
                            }
                        })
                        .child("用此地址"),
                )
        };

        // 推送状态/回执
        let push_status = match &self.device_push {
            None => String::new(),
            Some(DevicePushState::Pushing) => "推送中…".to_string(),
            Some(DevicePushState::Ok(r)) => format!(
                "✓ 已导入{}{}",
                r.kind
                    .as_deref()
                    .map(|k| format!("（{k}）"))
                    .unwrap_or_default(),
                r.detail
                    .as_deref()
                    .map(|d| format!(" · {d}"))
                    .unwrap_or_default(),
            ),
            Some(DevicePushState::Err(e)) => format!("✗ {e}"),
        };

        // 推送按钮
        let can_push = self.device_sel.is_some()
            && !matches!(self.device_push, Some(DevicePushState::Pushing));
        let push_btn = {
            let w = weak.clone();
            div()
                .id("dev-push")
                .cursor_pointer()
                .text_xs()
                .px(rems(0.75))
                .py(rems(0.25))
                .rounded_md()
                .text_color(if can_push {
                    colors.foreground
                } else {
                    colors.muted_foreground
                })
                .bg(if can_push {
                    colors.sidebar_accent.opacity(0.8)
                } else {
                    colors.muted.opacity(0.35)
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(t) = w.upgrade() {
                        t.update(cx, |t, cx| t.device_push_start(cx));
                    }
                })
                .child("推送到手机")
        };

        // 包字节数只在打开对话框时算一次（避免每帧重打包）
        if self.device_pkg_bytes.is_none() {
            self.device_pkg_bytes = self.build_xly_bytes().ok().map(|(b, _)| b.len());
        }
        let bytes = self.device_pkg_bytes.unwrap_or(0);
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                if let Some(t) = scrim_weak.upgrade() {
                    t.update(cx, |t, cx| {
                        t.close_overlay(OverlayKind::DevicePush);
                        cx.notify();
                    });
                }
            })
            .child(
                div()
                    .w(px(480.))
                    .flex()
                    .flex_col()
                    .gap(rems(0.5))
                    .rounded_xl()
                    .shadow_lg()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .p(rems(1.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(dialog_header(
                        colors,
                        "导出到手机",
                        "Xime 设置 → 无线导入 开启后自动发现（同网段 5000–5099，/config 指纹）",
                    ))
                    .child(scan_row)
                    .child(list)
                    .child(manual)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .border_t_1()
                            .border_color(colors.border)
                            .pt(rems(0.5))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(colors.foreground)
                                            .child(format!("{}.xly", self.project.name())),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(colors.muted_foreground)
                                            .child(format!("{bytes} B · 布局包导入")),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .gap(rems(0.25))
                                    .when(!push_status.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .text_color(colors.muted_foreground)
                                                .child(push_status),
                                        )
                                    })
                                    .child(push_btn),
                            ),
                    ),
            )
    }
}
