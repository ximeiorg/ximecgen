//! 设备推送编排：LAN 发现 / `/config` 预检 / 载荷构建 / multipart 推送。
//!
//! CLI `device scan|push` 与桌面 `device_push.rs` 共用；底层为
//! [`xime_device_link`]（手搓最小 HTTP）。载荷构建（工程目录 → `.xly` /
//! 单 yaml）在此收口，避免桌面与 CLI 各写一份打包逻辑。

use std::net::ToSocketAddrs;
use std::path::Path;
use std::time::Duration;

use xime_config_core::parser;
use xime_device_link::{
    self, DeviceCandidate, DeviceLink, LanHttpLink, LayoutPayload, LinkError, PushReceipt,
    ScanOptions,
};
use xime_layouts::{export_xly, looks_like_xly, unpack_xly, XlyLimits};

use crate::session::ProjectMeta;

/// 推送载荷格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PushFormat {
    /// `.xly` 布局包（根级 custom + 白名单资源；工程缺省）。
    #[default]
    Xly,
    /// 单 `xime.custom.yaml`（覆盖导入语义）。
    Yaml,
}

/// 设备编排错误（CLI/desktop 映射到各自错误类型）。
#[derive(Debug, Clone, PartialEq)]
pub enum DeviceError {
    /// 来源不存在 / 既非工程也非文件。
    NotFound { path: String, message: String },
    /// 地址非法或解析失败。
    Address(String),
    /// 设备不可达（TCP 连接失败/超时）。
    Unreachable(String),
    /// 载荷构建失败（解析/打包）。
    Build(String),
    /// 推送失败（HTTP 层）。
    Push(String),
    /// 二维码解码失败（图像/无码/非导入 URL）。
    Qr(String),
}

impl DeviceError {
    pub fn message(&self) -> String {
        match self {
            DeviceError::NotFound { path, message } => format!("{path}: {message}"),
            DeviceError::Address(m) => m.clone(),
            DeviceError::Unreachable(m) => m.clone(),
            DeviceError::Build(m) => m.clone(),
            DeviceError::Push(m) => m.clone(),
            DeviceError::Qr(m) => m.clone(),
        }
    }
}

impl std::fmt::Display for DeviceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for DeviceError {}

impl From<LinkError> for DeviceError {
    fn from(e: LinkError) -> Self {
        match e {
            LinkError::Unreachable(m) => DeviceError::Unreachable(m),
            LinkError::Push(m) => DeviceError::Push(m),
            LinkError::Address(m) => DeviceError::Address(m),
            LinkError::Discover(m) => DeviceError::Unreachable(m),
        }
    }
}

/// 扫描超时（毫秒；连接/读分别可配，缺省 150ms / 3s）。
#[derive(Debug, Clone, Copy, Default)]
pub struct ScanTuning {
    pub connect_ms: Option<u64>,
    pub read_ms: Option<u64>,
}

impl ScanTuning {
    fn apply(self) -> ScanOptions {
        let mut opts = ScanOptions::default();
        if let Some(ms) = self.connect_ms {
            opts.connect = Duration::from_millis(ms);
        }
        if let Some(ms) = self.read_ms {
            opts.read = Duration::from_millis(ms);
        }
        opts
    }
}

/// LAN 发现：主网卡 /24 + 回环（5000–5099，`/config` 指纹验明）。
pub fn discover(tuning: &ScanTuning) -> Result<Vec<DeviceCandidate>, DeviceError> {
    Ok(xime_device_link::discover_with(&tuning.apply())?)
}

/// 扫描给定主机（IPv4 字面量或可 DNS 解析主机名；`device scan --host`）。
pub fn scan_hosts(
    hosts: &[String],
    tuning: &ScanTuning,
) -> Result<Vec<DeviceCandidate>, DeviceError> {
    let mut ips: Vec<std::net::Ipv4Addr> = Vec::new();
    for h in hosts {
        let h = h.trim();
        if let Ok(ip) = h.parse::<std::net::Ipv4Addr>() {
            ips.push(ip);
            continue;
        }
        // 主机名 → DNS 解析（仅 A 记录，v4 段才有设备端口）
        let resolved = (h, 0u16)
            .to_socket_addrs()
            .map_err(|e| DeviceError::Address(format!("{h}: 解析失败：{e}")))?;
        for addr in resolved.filter_map(|a| match a {
            std::net::SocketAddr::V4(v) => Some(*v.ip()),
            std::net::SocketAddr::V6(_) => None,
        }) {
            if !ips.contains(&addr) {
                ips.push(addr);
            }
        }
    }
    if ips.is_empty() {
        return Err(DeviceError::Address("未解析出任何 IPv4 地址".into()));
    }
    Ok(xime_device_link::scan_hosts_with(&ips, &tuning.apply()))
}

/// `/config` 预检：`Ok(Some(mode))` = Xime 无线导入；`Ok(None)` = 可达但非 Xime。
pub fn precheck(address: &str, tuning: &ScanTuning) -> Result<Option<String>, DeviceError> {
    Ok(xime_device_link::probe_config_with(
        address,
        &tuning.apply(),
    )?)
}

/// 推送载荷构建：工程目录（`.xly` 缺省）或单 yaml/xly 文件。
///
/// 工程模式：`project.toml` + custom yaml 规范化 + `sounds/ themes/ fonts/`
/// 白名单资源 → `XlyPackage`；`PushFormat::Yaml` 则只推规范化 custom。
/// 文件模式：`.xly`（或魔数嗅探）原样 `XlyPackage`（manifest 取自解包），
/// 否则视为 yaml → `YamlFile`（规范化校验）。
pub fn build_payload(source: &Path, format: PushFormat) -> Result<LayoutPayload, DeviceError> {
    if source.join(".ximecgen/project.toml").is_file() {
        return build_project_payload(source, format);
    }
    if source.is_dir() {
        return Err(DeviceError::NotFound {
            path: source.display().to_string(),
            message: "目录缺 .ximecgen/project.toml（非工程）".into(),
        });
    }
    if !source.is_file() {
        return Err(DeviceError::NotFound {
            path: source.display().to_string(),
            message: "不存在（需工程目录或 yaml/xly 文件）".into(),
        });
    }
    let bytes = std::fs::read(source)
        .map_err(|e| DeviceError::Build(format!("{}: {e}", source.display())))?;
    let name = source
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "payload".into());
    if looks_like_xly(&bytes) || name.ends_with(".xly") || name.ends_with(".zip") {
        // 布局包透传：解包只为资源清单（zip 炸弹防护走默认限额）
        let contents = unpack_xly(&bytes, &XlyLimits::default()).map_err(DeviceError::Build)?;
        return Ok(LayoutPayload::XlyPackage {
            file_name: name,
            package: bytes,
            manifest: contents.assets.iter().map(|a| a.path.clone()).collect(),
        });
    }
    Ok(LayoutPayload::YamlFile {
        file_name: name,
        yaml: normalize_yaml(&bytes)?,
    })
}

/// 工程目录 → 载荷（meta 读取失败按 NotFound）。
fn build_project_payload(dir: &Path, format: PushFormat) -> Result<LayoutPayload, DeviceError> {
    let meta_path = dir.join(".ximecgen/project.toml");
    let text = std::fs::read_to_string(&meta_path)
        .map_err(|e| DeviceError::Build(format!("{}: {e}", meta_path.display())))?;
    let meta: ProjectMeta =
        toml::from_str(&text).map_err(|e| DeviceError::Build(format!("project.toml: {e}")))?;
    let custom_path = dir.join(&meta.custom);
    let raw = std::fs::read_to_string(&custom_path)
        .map_err(|e| DeviceError::Build(format!("{}: {e}", custom_path.display())))?;
    let yaml = normalize_yaml(raw.as_bytes())?;
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "xime".into());
    if format == PushFormat::Yaml {
        return Ok(LayoutPayload::YamlFile {
            file_name: meta.custom,
            yaml,
        });
    }
    let assets = collect_project_assets(dir)?;
    let manifest: Vec<String> = assets.iter().map(|(r, _)| r.clone()).collect();
    let pairs: Vec<(&str, &[u8])> = assets
        .iter()
        .map(|(r, d)| (r.as_str(), d.as_slice()))
        .collect();
    let package = export_xly(&yaml, &pairs).map_err(DeviceError::Build)?;
    Ok(LayoutPayload::XlyPackage {
        file_name: format!("{name}.xly"),
        package,
        manifest,
    })
}

/// 推送（LanHttp multipart 上传 + 回执解析）。
pub fn push(address: &str, payload: &LayoutPayload) -> Result<PushReceipt, DeviceError> {
    let mut link = LanHttpLink {
        base_url: address.to_string(),
    };
    Ok(link.push(address, payload)?)
}

/// 推送编排：`/config` 预检（不可达即错；非 Xime 指纹仅告警继续）+ 推送。
/// 返回 `(预检 mode, 回执)`。
pub fn push_checked(
    address: &str,
    payload: &LayoutPayload,
    tuning: &ScanTuning,
) -> Result<(Option<String>, PushReceipt), DeviceError> {
    let mode = precheck(address, tuning)?;
    let receipt = push(address, payload)?;
    Ok((mode, receipt))
}

/// custom yaml 规范化（解析校验 + 重序列化；去注释，与导出同语义）。
fn normalize_yaml(bytes: &[u8]) -> Result<Vec<u8>, DeviceError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| DeviceError::Build(format!("非 UTF-8 文本: {e}")))?;
    let value = parser::yaml_to_value(text).map_err(|e| DeviceError::Build(e.to_string()))?;
    Ok(parser::value_to_yaml(&value)
        .map_err(|e| DeviceError::Build(e.to_string()))?
        .into_bytes())
}

/// 二维码配对：图像字节 → Xime 无线导入地址（`scheme://host:port`）。
///
/// 手机侧二维码给出真实端口，解码后免 LAN 扫描/手填；调用方（CLI `device pair` /
/// 桌面推送对话框拖图）可再走 [`precheck`] 验指纹。
pub fn decode_qr(bytes: &[u8]) -> Result<String, DeviceError> {
    xime_device_link::qr::decode_import_qr(bytes).map_err(|e| DeviceError::Qr(e.to_string()))
}

/// 工程白名单资源收集（`sounds/ themes/ fonts/` 递归；相对工程目录，排序）。
pub fn collect_project_assets(root: &Path) -> Result<Vec<(String, Vec<u8>)>, DeviceError> {
    let mut out = Vec::new();
    for dir in ["sounds", "themes", "fonts"] {
        let base = root.join(dir);
        if base.is_dir() {
            walk_assets(&base, root, &mut out)?;
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn walk_assets(
    dir: &Path,
    root: &Path,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), DeviceError> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| DeviceError::Build(format!("{}: {e}", dir.display())))?;
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk_assets(&path, root, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = std::fs::read(&path)
                .map_err(|e| DeviceError::Build(format!("{}: {e}", path.display())))?;
            out.push((rel, bytes));
        }
    }
    Ok(())
}
