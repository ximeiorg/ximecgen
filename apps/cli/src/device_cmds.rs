//! `device` 子命令：scan / push / pair（Xime 无线导入：LAN 发现 + multipart
//! 推送 + 二维码配对解码）。
//!
//! 编排复用 [`xime_workspace::device`]（与桌面 `device_push.rs` 同源）：
//! 发现 = 主网卡 /24 + 回环（或 `--host` 指定）扫 5000–5099，`/config`
//! 指纹验明；推送 = 工程目录（缺省 `.xly` 含白名单资源）或单 yaml/xly
//! 文件 → 预检 → multipart 上传 → 回执。

use clap::Subcommand;
use serde_json::json;
use xime_workspace::device::{self, DeviceError, PushFormat, ScanTuning};

use crate::{CliError, Output};

#[derive(Subcommand)]
pub enum DeviceCommand {
    /// LAN 发现（主网卡 /24 + 回环，端口 5000–5099，/config 指纹验明）
    Scan {
        /// 仅扫描该主机（IPv4 或主机名；缺省全网段）
        #[arg(long)]
        host: Option<String>,
        /// TCP 连接超时毫秒（缺省 150）
        #[arg(long)]
        timeout: Option<u64>,
        /// /config 响应读超时毫秒（缺省 3000）
        #[arg(long)]
        read_timeout: Option<u64>,
    },
    /// 推送到设备（Xime 无线导入：预检 + multipart 上传）
    Push {
        /// 工程目录或 yaml/xly 文件
        input: String,
        /// 设备地址（ip:port 或 http://ip:port；与 --qr 二选一）
        #[arg(long)]
        address: Option<String>,
        /// 二维码图片（手机无线导入页截图/照片；解码出地址，与 --address 二选一）
        #[arg(long)]
        qr: Option<String>,
        /// 载荷格式：xly（工程缺省，含白名单资源）/ yaml（单文件覆盖导入）
        #[arg(long)]
        format: Option<String>,
        /// 只预检 + 构建载荷校验，不推送
        #[arg(long)]
        dry_run: bool,
    },
    /// 扫码配对：二维码图片 → 解码导入 URL → /config 指纹预检（回执不推送）
    Pair {
        /// 二维码图片（PNG 截图/照片；手机 Xime 设置 → 无线导入 页面）
        image: String,
    },
}

/// [`DeviceError`] → [`CliError`]（code/exit 映射：device-not-found=3，
/// device-unreachable/push-failed/build=1，地址非法=usage）。
pub(crate) fn device_err(e: DeviceError) -> CliError {
    match e {
        DeviceError::NotFound { path, message } => {
            let mut err = CliError::new("device-not-found", format!("{path}: {message}"))
                .with_path(path)
                .with_hint("目录需含 .ximecgen/project.toml，或直接传 yaml/xly 文件");
            err.exit = crate::EXIT_NOT_FOUND;
            err
        }
        DeviceError::Address(m) => {
            CliError::new("usage", m).with_hint("device scan 发现设备，或 --address 传 ip:port")
        }
        DeviceError::Unreachable(m) => CliError::new("device-unreachable", m)
            .with_hint("设备端：Xime 设置 → 无线导入 开启；或 device scan 确认可达地址"),
        DeviceError::Build(m) => {
            CliError::new("build", m).with_hint("yaml/xly 解析或打包失败（yaml validate 检查配置）")
        }
        DeviceError::Gate(m) => CliError::new("push-gate", m).with_hint(
            "Xime 端必拒的门禁（2MiB 写入上限 / 布局包条目白名单）；兼容告警看 data.gate",
        ),
        DeviceError::Push(m) => CliError::new("push-failed", m),
        DeviceError::Qr(m) => CliError::new("qr", m)
            .with_hint("含 Xime 无线导入二维码的 PNG 图片（手机：Xime 设置 → 无线导入）"),
    }
}

pub fn run(command: DeviceCommand) -> Result<Output, CliError> {
    match command {
        DeviceCommand::Scan {
            host,
            timeout,
            read_timeout,
        } => {
            let tuning = ScanTuning {
                connect_ms: timeout,
                read_ms: read_timeout,
            };
            let hosts: Vec<String> = host.map(|h| vec![h]).unwrap_or_default();
            let devices = if hosts.is_empty() {
                device::discover(&tuning).map_err(device_err)?
            } else {
                device::scan_hosts(&hosts, &tuning).map_err(device_err)?
            };
            let list: Vec<serde_json::Value> = devices
                .iter()
                .map(|d| {
                    json!({
                        "id": d.id,
                        "address": d.address,
                        "name": d.name,
                        "mode": d.mode,
                        "transport": d.transport,
                    })
                })
                .collect();
            let text = if devices.is_empty() {
                "未发现设备（手机先开 Xime 设置 → 无线导入）".to_string()
            } else {
                format!("发现 {} 台 Xime 无线导入", devices.len())
            };
            Ok(Output {
                data: json!({
                    "count": devices.len(),
                    "devices": list,
                    "scan": {
                        "hosts": if hosts.is_empty() { json!("auto") } else { json!(hosts) },
                        "connectMs": timeout.unwrap_or(150),
                        "readMs": read_timeout.unwrap_or(3000),
                    },
                }),
                text,
            })
        }
        DeviceCommand::Push {
            input,
            address,
            qr,
            format,
            dry_run,
        } => {
            let address = resolve_device_address(qr.as_deref(), address.as_deref())?;
            let fmt = match format.as_deref() {
                None | Some("xly") => PushFormat::Xly,
                Some("yaml") => PushFormat::Yaml,
                Some(f) => {
                    return Err(CliError::new(
                        "usage",
                        format!("未知格式 {f}（xly / yaml）"),
                    ));
                }
            };
            let source = std::path::Path::new(&input);
            let payload = device::build_payload(source, fmt).map_err(device_err)?;
            // 推送前门禁（7.2）：硬失败（2MiB 写入上限 / 条目白名单）即错，
            // 软告警（目标版本兼容）随 data 透出
            let gate = device::push_gate(Some(source), &payload).map_err(device_err)?;
            let gate_note = if gate.is_empty() {
                String::new()
            } else {
                format!("；gate {} 告警", gate.len())
            };
            let mut precheck = json!({ "ok": true, "xime": true, "mode": null });
            let mut warning: Option<String> = None;
            let tuning = ScanTuning::default();
            if dry_run {
                // 预检仅参考：不可达不致命（dry-run 目标是校验载荷）
                match device::precheck(&address, &tuning) {
                    Ok(Some(mode)) => precheck["mode"] = json!(mode),
                    Ok(None) => {
                        precheck["xime"] = json!(false);
                        warning = Some("地址可达但 /config 指纹非 Xime 无线导入".into());
                    }
                    Err(e) => {
                        precheck =
                            json!({ "ok": false, "xime": null, "mode": null, "why": e.message() });
                    }
                }
            } else {
                // 实推：预检不可达即错；非 Xime 指纹告警继续
                match device::precheck(&address, &tuning).map_err(device_err)? {
                    Some(mode) => precheck["mode"] = json!(mode),
                    None => {
                        precheck["xime"] = json!(false);
                        warning =
                            Some("地址可达但 /config 指纹非 Xime 无线导入（继续推送）".into());
                    }
                }
                let receipt = device::push(&address, &payload).map_err(device_err)?;
                let data = json!({
                    "input": input,
                    "address": address,
                    "format": match fmt { PushFormat::Xly => "xly", PushFormat::Yaml => "yaml" },
                    "file": payload.file_name(),
                    "bytes": payload.byte_len(),
                    "assets": payload.manifest_len(),
                    "dryRun": false,
                    "precheck": precheck,
                    "warning": warning,
                    "gate": gate,
                    "receipt": {
                        "ok": receipt.ok,
                        "deviceId": receipt.device_id,
                        "kind": receipt.kind,
                        "detail": receipt.detail,
                    },
                });
                let text = format!(
                    "已推送 {} → {}（{}，{} B{}{}）",
                    input,
                    address,
                    payload.file_name(),
                    payload.byte_len(),
                    receipt
                        .kind
                        .as_deref()
                        .map(|k| format!("，{k}"))
                        .unwrap_or_default(),
                    gate_note,
                );
                return Ok(Output { data, text });
            }
            Ok(Output {
                data: json!({
                    "input": input,
                    "address": address,
                    "format": match fmt { PushFormat::Xly => "xly", PushFormat::Yaml => "yaml" },
                    "file": payload.file_name(),
                    "bytes": payload.byte_len(),
                    "assets": payload.manifest_len(),
                    "dryRun": true,
                    "precheck": precheck,
                    "warning": warning,
                    "gate": gate,
                }),
                text: format!(
                    "将推送 {} → {}（{}，{} B{gate_note}）",
                    input,
                    address,
                    payload.file_name(),
                    payload.byte_len()
                ),
            })
        }
        DeviceCommand::Pair { image } => {
            let bytes =
                std::fs::read(&image).map_err(|e| CliError::new("io", format!("{image}: {e}")))?;
            let address = device::decode_qr(&bytes).map_err(device_err)?;
            let tuning = ScanTuning::default();
            let mut precheck = json!({ "ok": true, "xime": true, "mode": null });
            let mut warning: Option<String> = None;
            match device::precheck(&address, &tuning) {
                Ok(Some(mode)) => precheck["mode"] = json!(mode),
                Ok(None) => {
                    precheck["xime"] = json!(false);
                    warning = Some("地址可达但 /config 指纹非 Xime 无线导入".into());
                }
                Err(e) => {
                    precheck["ok"] = json!(false);
                    precheck["why"] = json!(e.message());
                    warning =
                        Some("二维码已解码但地址暂不可达（手机端：Xime 设置 → 无线导入）".into());
                }
            }
            let text = match (
                precheck["ok"].as_bool().unwrap_or(false),
                precheck["xime"].as_bool().unwrap_or(false),
            ) {
                (true, true) => format!("二维码 → {address}（指纹预检通过）"),
                (true, false) => format!("二维码 → {address}（可达，非 Xime 指纹）"),
                _ => format!("二维码 → {address}（暂不可达，回执仅记录地址）"),
            };
            Ok(Output {
                data: json!({
                    "source": image,
                    "address": address,
                    "precheck": precheck,
                    "warning": warning,
                }),
                text,
            })
        }
    }
}

/// `--address` / `--qr` 归一为设备地址（二选一；`--qr` 读图解码）。
fn resolve_device_address(qr: Option<&str>, address: Option<&str>) -> Result<String, CliError> {
    match (qr, address) {
        (Some(q), Some(a)) => Err(CliError::new(
            "usage",
            format!("--qr 与 --address 二选一（qr={q}，address={a}）"),
        )),
        (None, None) => Err(CliError::new(
            "usage",
            "缺少设备地址：--address ip:port 或 --qr <二维码图片>",
        )),
        (Some(q), None) => {
            let bytes = std::fs::read(q).map_err(|e| CliError::new("io", format!("{q}: {e}")))?;
            device::decode_qr(&bytes).map_err(device_err)
        }
        (None, Some(a)) => Ok(a.to_string()),
    }
}
