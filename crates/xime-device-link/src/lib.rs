//! 设备推送抽象（计划 §3.6、`docs/device-push.md`）。
//!
//! LAN 实现路径：Xime 局域网网页导入（`WirelessImportHelper`，端口 5000–5099，
//! `GET /config` 预检 + `POST /upload` multipart 上传）。P2P（libximep2p）
//! 与 adb 兜底后续补充。
//!
//! 发现 = 本机 /24 + 回环逐主机扫端口段；`/config` 响应**指纹验明**：
//! 有 `"app":"xime"` 标识优先（Xime 侧可选加），无标识回落 `mode` 键指纹
//! （现版 WirelessImportHelper 就返回 `{"mode":"any|lexicon"}`）。
//!
//! HTTP 为手搓最小实现（局域网单请求/响应，不引客户端依赖）：
//! `Connection: close` + Content-Length/chunked/读到 EOF 三态。

pub mod qr;

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Xime 无线导入服务端口段（`findAvailablePort` 5000–5099）。
pub const PORT_MIN: u16 = 5000;
pub const PORT_MAX: u16 = 5099;

/// 推送载荷：明确区分单文件与布局包。
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutPayload {
    /// 单 `xime.custom.yaml`（覆盖导入语义）。
    YamlFile { file_name: String, yaml: Vec<u8> },
    /// `.xly` 布局包（导入解压到 `rime/`，含资源清单）。
    XlyPackage {
        file_name: String,
        package: Vec<u8>,
        /// 资源清单（相对路径）。
        manifest: Vec<String>,
    },
}

impl LayoutPayload {
    pub fn file_name(&self) -> &str {
        match self {
            LayoutPayload::YamlFile { file_name, .. } => file_name,
            LayoutPayload::XlyPackage { file_name, .. } => file_name,
        }
    }

    pub fn byte_len(&self) -> usize {
        match self {
            LayoutPayload::YamlFile { yaml, .. } => yaml.len(),
            LayoutPayload::XlyPackage { package, .. } => package.len(),
        }
    }

    /// 资源清单条目数（YamlFile 恒 0）。
    pub fn manifest_len(&self) -> usize {
        match self {
            LayoutPayload::YamlFile { .. } => 0,
            LayoutPayload::XlyPackage { manifest, .. } => manifest.len(),
        }
    }

    fn bytes(&self) -> &[u8] {
        match self {
            LayoutPayload::YamlFile { yaml, .. } => yaml,
            LayoutPayload::XlyPackage { package, .. } => package,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    /// Xime 网页导入 HTTP 服务。
    LanHttp,
    /// libximep2p 配对直连（后续）。
    P2p,
    /// adb 兜底（开发）。
    Adb,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceCandidate {
    pub id: String,
    pub name: Option<String>,
    /// `http://<ip>:<port>`（LanHttp）等。
    pub address: Option<String>,
    pub transport: Transport,
    /// `/config` 模式（any/lexicon）——指纹识别顺带带回。
    pub mode: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PushReceipt {
    pub ok: bool,
    pub device_id: String,
    /// 导入种类（CONFIG/LAYOUT_PACKAGE/…）。
    pub kind: Option<String>,
    /// 设备端导入结果/错误原因。
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LinkError {
    #[error("发现设备失败: {0}")]
    Discover(String),
    #[error("推送失败: {0}")]
    Push(String),
    #[error("地址非法: {0}")]
    Address(String),
    /// 设备不可达（TCP 连接失败/超时）。
    #[error("设备不可达: {0}")]
    Unreachable(String),
}

/// 扫描超时选项（`device scan --timeout`；缺省 150ms 连接 / 3s 读）。
#[derive(Debug, Clone, Copy)]
pub struct ScanOptions {
    /// 单主机 TCP 连接超时。
    pub connect: Duration,
    /// `/config` 响应读超时。
    pub read: Duration,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            connect: Duration::from_millis(150),
            read: Duration::from_secs(3),
        }
    }
}

/// 统一抽象：`discover` / `push`。
pub trait DeviceLink {
    fn discover(&mut self) -> Result<Vec<DeviceCandidate>, LinkError>;
    fn push(&mut self, device: &str, payload: &LayoutPayload) -> Result<PushReceipt, LinkError>;
}

// ── 局域网发现 ──────────────────────────────────────────

/// 主网卡 IPv4（UDP connect 技巧：无实际发包，仅按路由选源地址）。
pub fn local_ipv4() -> Option<Ipv4Addr> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    for target in ["10.255.255.255", "172.16.255.255", "192.168.255.255"] {
        if sock.connect((target, 9)).is_ok() {
            if let IpAddr::V4(ip) = sock.local_addr().ok()?.ip() {
                return Some(ip);
            }
        }
    }
    None
}

/// `/config` 响应验明 Xime 无线导入：`app == "xime"` 标识优先，
/// 无标识回落 `mode` 键指纹（现版响应 `{"mode":"any|lexicon"}`）。
/// 返回 mode 值。
fn config_is_xime(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json.trim()).ok()?;
    let obj = v.as_object()?;
    let app = obj.get("app").and_then(serde_json::Value::as_str);
    if app == Some("xime") {
        return Some(
            obj.get("mode")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("any")
                .to_string(),
        );
    }
    // 无标识指纹：有 mode 键即认（误报面：恰好落在端口段且返回同形 JSON）
    obj.get("mode")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
}

/// 子串位置（小工具，避免引入字节搜索依赖）。
fn find_sub(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// chunked 响应体解码（十六进制块长 + CRLF 分界）。
fn decode_chunked(mut b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(rel) = find_sub(b, b"\r\n") {
        // 块长行
        let Ok(size) = usize::from_str_radix(String::from_utf8_lossy(&b[..rel]).trim(), 16) else {
            break;
        };
        if size == 0 {
            break;
        }
        let start = rel + 2;
        let end = start.saturating_add(size).min(b.len());
        out.extend_from_slice(&b[start..end]);
        b = b.get(end..).unwrap_or(&[]);
        // 块尾 CRLF 跳过（下一轮块长行从 0 起）
        if b.starts_with(b"\r\n") {
            b = &b[2..];
        }
    }
    out
}

/// 最小 HTTP/1.1 交换：写请求 → 状态码 + 响应体
/// （Content-Length 优先；chunked 解码；否则读到 EOF/超时为止）。
fn http_exchange(st: &mut TcpStream, req: &[u8], read: Duration) -> Option<(u16, String)> {
    st.set_read_timeout(Some(read)).ok()?;
    st.write_all(req).ok()?;
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 4096];
    let hdr_end = loop {
        if let Some(p) = find_sub(&buf, b"\r\n\r\n") {
            break p + 4;
        }
        let n = st.read(&mut tmp).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.len() > 65536 {
            return None;
        }
    };
    let head = String::from_utf8_lossy(&buf[..hdr_end]).to_lowercase();
    let mut lines = head.lines();
    let status: u16 = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let content_len = head.lines().find_map(|l| {
        l.strip_prefix("content-length:")
            .and_then(|v| v.trim().parse::<usize>().ok())
    });
    let chunked = head.contains("transfer-encoding: chunked");
    let mut body = buf[hdr_end..].to_vec();
    if let Some(cl) = content_len {
        while body.len() < cl {
            let n = st.read(&mut tmp).unwrap_or(0);
            if n == 0 {
                break;
            }
            body.extend_from_slice(&tmp[..n]);
        }
        body.truncate(cl.min(body.len()));
    } else if chunked {
        body = decode_chunked(&body);
    }
    Some((status, String::from_utf8_lossy(&body).into_owned()))
}

/// 单主机扫描：端口段逐个探测；**连续 3 次超时判主机不在**跳过
///（拒连 = 主机活着端口关着，不判死）。
fn scan_host(host: Ipv4Addr, opts: &ScanOptions, out: &Mutex<Vec<DeviceCandidate>>) {
    let mut timeouts = 0u32;
    for port in PORT_MIN..=PORT_MAX {
        let addr = SocketAddr::V4(SocketAddrV4::new(host, port));
        let mut st = match TcpStream::connect_timeout(&addr, opts.connect) {
            Ok(st) => {
                timeouts = 0;
                st
            }
            Err(e) => {
                if e.kind() == ErrorKind::TimedOut {
                    timeouts += 1;
                    if timeouts >= 3 {
                        return; // 死主机
                    }
                }
                continue;
            }
        };
        st.set_nodelay(true).ok();
        let req = format!(
            "GET /config HTTP/1.1\r\nHost: {host}:{port}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
        );
        if let Some((status, body)) = http_exchange(&mut st, req.as_bytes(), opts.read) {
            if status == 200 {
                if let Some(mode) = config_is_xime(&body) {
                    out.lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(DeviceCandidate {
                            id: format!("{host}:{port}"),
                            name: Some(format!("Xime 无线导入 {host}:{port}")),
                            address: Some(format!("http://{host}:{port}")),
                            transport: Transport::LanHttp,
                            mode: Some(mode),
                        });
                }
            }
        }
    }
}

/// 给定主机列表逐台扫描（发现核心；`discover` 用主网卡 /24 + 回环）。
pub fn scan_hosts_with(hosts: &[Ipv4Addr], opts: &ScanOptions) -> Vec<DeviceCandidate> {
    let out = std::sync::Arc::new(Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for h in hosts {
            let o = out.clone();
            s.spawn(move || scan_host(*h, opts, &o));
        }
    });
    let mut v = out.lock().unwrap_or_else(|e| e.into_inner()).clone();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

/// 给定主机列表逐台扫描（缺省超时）。
pub fn scan_hosts(hosts: &[Ipv4Addr]) -> Vec<DeviceCandidate> {
    scan_hosts_with(hosts, &ScanOptions::default())
}

/// LAN 发现：主网卡 /24 + 回环（本机跑 mock/真机同机调试）。
pub fn discover_with(opts: &ScanOptions) -> Result<Vec<DeviceCandidate>, LinkError> {
    let mut hosts: Vec<Ipv4Addr> = vec![Ipv4Addr::LOCALHOST];
    if let Some(ip) = local_ipv4() {
        let [a, b, c, _] = ip.octets();
        hosts.extend((1..=254u8).map(|h| Ipv4Addr::new(a, b, c, h)));
    }
    Ok(scan_hosts_with(&hosts, opts))
}

/// LAN 发现（缺省超时）。
pub fn discover() -> Result<Vec<DeviceCandidate>, LinkError> {
    discover_with(&ScanOptions::default())
}

/// `GET /config` 预检（推送前验明设备）：
/// `Ok(Some(mode))` = Xime 无线导入；`Ok(None)` = 可达但非 Xime；
/// `Err(Unreachable)` = 连接失败/超时；`Err(Address)` = 地址非法。
pub fn probe_config(device: &str) -> Result<Option<String>, LinkError> {
    probe_config_with(device, &ScanOptions::default())
}

/// `probe_config` 可配超时（连接/读）。
pub fn probe_config_with(device: &str, opts: &ScanOptions) -> Result<Option<String>, LinkError> {
    let addr = parse_host_port(device)?;
    let mut st = TcpStream::connect_timeout(&addr, opts.connect)
        .map_err(|e| LinkError::Unreachable(format!("{addr} 连不上：{e}")))?;
    st.set_nodelay(true).ok();
    let host = device
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/');
    let req = format!(
        "GET /config HTTP/1.1\r\nHost: {host}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
    );
    let Some((status, body)) = http_exchange(&mut st, req.as_bytes(), opts.read) else {
        return Err(LinkError::Unreachable(format!(
            "{addr} 无响应（超时/断连）"
        )));
    };
    if status != 200 {
        return Ok(None);
    }
    Ok(config_is_xime(&body))
}

// ── LAN 推送 ────────────────────────────────────────────

/// multipart 请求体（Xime 端解析只看 `filename="…"`，name 随意）。
fn multipart_body(boundary: &str, filename: &str, bytes: &[u8]) -> Vec<u8> {
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// 回执解析：`{"success":true,"file":…,"kind":…,"message":…}` 或
/// `{"success":false,"error":…}`。
fn parse_receipt(json: &str, device_id: &str) -> PushReceipt {
    let v: serde_json::Value = serde_json::from_str(json.trim()).unwrap_or_default();
    let obj = v.as_object();
    let ok = obj
        .and_then(|o| o.get("success"))
        .and_then(serde_json::Value::as_bool)
        == Some(true);
    let detail = obj.and_then(|o| {
        o.get("message")
            .or_else(|| o.get("error"))
            .and_then(serde_json::Value::as_str)
    });
    PushReceipt {
        ok,
        device_id: device_id.to_string(),
        kind: obj
            .and_then(|o| o.get("kind"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        detail: detail.map(str::to_string),
    }
}

/// `ip:port` 解析（接受带 `http://` 前缀的 URL 形态）。
fn parse_host_port(device: &str) -> Result<SocketAddr, LinkError> {
    let s = device
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/');
    let (host, port) = s
        .rsplit_once(':')
        .ok_or_else(|| LinkError::Address(device.to_string()))?;
    let port: u16 = port
        .parse()
        .map_err(|_| LinkError::Address(device.to_string()))?;
    host.parse::<Ipv4Addr>()
        .map(|h| SocketAddr::from((h, port)))
        .map_err(|_| LinkError::Address(device.to_string()))
}

/// 局域网网页导入客户端。
pub struct LanHttpLink {
    /// 用户输入/扫码得到的 base URL，如 `http://192.168.1.5:5000`。
    pub base_url: String,
}

impl DeviceLink for LanHttpLink {
    fn discover(&mut self) -> Result<Vec<DeviceCandidate>, LinkError> {
        discover()
    }

    fn push(&mut self, device: &str, payload: &LayoutPayload) -> Result<PushReceipt, LinkError> {
        let addr = parse_host_port(device)?;
        let mut st = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
            .map_err(|e| LinkError::Unreachable(format!("{addr} 连不上：{e}")))?;
        st.set_nodelay(true).ok();
        st.set_read_timeout(Some(Duration::from_secs(15))).ok();
        let boundary = "----ximecgenBoundary7MA4YWxk";
        let body = multipart_body(boundary, payload.file_name(), payload.bytes());
        let host = device
            .trim()
            .trim_start_matches("http://")
            .trim_end_matches('/');
        let req = format!(
            "POST /upload HTTP/1.1\r\nHost: {host}\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        st.write_all(req.as_bytes())
            .map_err(|e| LinkError::Push(format!("写请求失败：{e}")))?;
        st.write_all(&body)
            .map_err(|e| LinkError::Push(format!("写正文失败：{e}")))?;
        st.flush().ok();
        let (status, resp) = http_exchange(&mut st, b"", Duration::from_secs(15))
            .ok_or_else(|| LinkError::Push("无响应（超时/断连）".into()))?;
        if status != 200 {
            return Err(LinkError::Push(format!("HTTP {status}")));
        }
        Ok(parse_receipt(&resp, device))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn payload_basics() {
        let p = LayoutPayload::YamlFile {
            file_name: "xime.custom.yaml".into(),
            yaml: b"a: 1".to_vec(),
        };
        assert_eq!(p.file_name(), "xime.custom.yaml");
        assert_eq!(p.byte_len(), 4);
    }

    #[test]
    fn fingerprint_prefers_app_then_mode() {
        assert_eq!(
            config_is_xime(r#"{"app":"xime","mode":"lexicon","version":"3.7.2"}"#),
            Some("lexicon".into())
        );
        assert_eq!(config_is_xime(r#"{"mode":"any"}"#), Some("any".into()));
        assert_eq!(config_is_xime(r#"{"hello":"world"}"#), None);
        assert_eq!(config_is_xime("not json"), None);
    }

    #[test]
    fn multipart_shape() {
        let body = multipart_body("bnd", "xime.custom.yaml", b"key: v");
        let s = String::from_utf8(body.clone()).unwrap();
        assert!(s.starts_with("--bnd\r\nContent-Disposition: form-data; name=\"file\"; filename=\"xime.custom.yaml\"\r\n"));
        assert!(s.contains("key: v\r\n--bnd--\r\n"));
    }

    #[test]
    fn receipt_parses_both_shapes() {
        let ok = parse_receipt(
            r#"{"success":true,"file":"xime.custom.yaml","kind":"CONFIG","message":"已导入"}"#,
            "d",
        );
        assert!(ok.ok && ok.kind.as_deref() == Some("CONFIG"));
        let bad = parse_receipt(r#"{"success":false,"error":"No boundary"}"#, "d");
        assert!(!bad.ok && bad.detail.as_deref() == Some("No boundary"));
    }

    #[test]
    fn host_port_parsing() {
        assert_eq!(
            parse_host_port("http://192.168.1.5:5000").unwrap(),
            "192.168.1.5:5000".parse::<SocketAddr>().unwrap()
        );
        assert!(parse_host_port("garbage").is_err());
        assert!(parse_host_port("1.2.3.4:x").is_err());
    }

    #[test]
    fn chunked_decode() {
        let raw = b"5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        assert_eq!(decode_chunked(raw), b"hello world");
    }

    /// mock Xime 无线导入：/config 指纹 + /upload 回执。
    /// 循环 accept 每个请求都回（两测试并发时扫描连接与推送连接互不抢占）；
    /// 线程 detach（accept 常态阻塞，join 会悬死；进程退出自然回收）。
    /// 返回实际绑上的端口（find_map 依次试段内端口）。
    fn mock_server(port: u16) -> Option<u16> {
        let ls = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)).ok()?;
        let bound = ls.local_addr().ok().map(|a| a.port())?;
        let handle = std::thread::spawn(move || {
            while let Ok((mut st, _)) = ls.accept() {
                st.set_read_timeout(Some(Duration::from_secs(5))).ok();
                // 读到头部结束 + Content-Length 正文
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let mut hdr_end = None;
                loop {
                    if let Some(p) = find_sub(&buf, b"\r\n\r\n") {
                        hdr_end = Some(p + 4);
                        break;
                    }
                    match st.read(&mut tmp) {
                        Ok(n) if n > 0 => buf.extend_from_slice(&tmp[..n]),
                        _ => break,
                    }
                }
                let Some(hdr_end) = hdr_end else { continue };
                let head = String::from_utf8_lossy(&buf[..hdr_end]).to_lowercase();
                let cl: usize = head
                    .lines()
                    .find_map(|l| {
                        l.strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse().ok())
                    })
                    .unwrap_or(0);
                let mut body = buf[hdr_end..].to_vec();
                while body.len() < cl {
                    match st.read(&mut tmp) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => body.extend_from_slice(&tmp[..n]),
                    }
                }
                let is_upload = head.starts_with("post /upload");
                let resp_body = if is_upload {
                    // 正文里应含 filename 与包内容
                    let s = String::from_utf8_lossy(&body);
                    assert!(s.contains("filename=\"xime.custom.yaml\""));
                    assert!(s.contains("keyboard:"));
                    r#"{"success":true,"file":"xime.custom.yaml","kind":"CONFIG","message":"已导入 rime/"}"#
                        .to_string()
                } else {
                    r#"{"mode":"any"}"#.to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                    resp_body.len()
                );
                st.write_all(resp.as_bytes()).ok();
                st.flush().ok();
            }
        });
        // 不 join：accept 常态阻塞，进程退出自然回收
        drop(handle);
        Some(bound)
    }

    #[test]
    fn push_against_mock() {
        // 端口取段内首个可绑（占用则跳过）
        let Some(port) = (PORT_MIN..PORT_MAX).find_map(mock_server) else {
            return;
        };
        let device = format!("127.0.0.1:{port}");
        let mut link = LanHttpLink {
            base_url: format!("http://{device}"),
        };
        let payload = LayoutPayload::YamlFile {
            file_name: "xime.custom.yaml".into(),
            yaml: b"keyboard:\n  qwerty: {}\n".to_vec(),
        };
        let rec = link.push(&device, &payload).expect("push 回执");
        assert!(rec.ok, "{rec:?}");
        assert_eq!(rec.kind.as_deref(), Some("CONFIG"));
        assert_eq!(rec.detail.as_deref(), Some("已导入 rime/"));
    }

    #[test]
    fn discover_finds_loopback_mock() {
        // 端口取段内首个可绑（占用则跳过）
        if (PORT_MIN..PORT_MAX).find_map(mock_server).is_none() {
            return;
        }
        let hits = scan_hosts(&[Ipv4Addr::LOCALHOST]);
        assert!(
            hits.iter().any(|c| c.id.starts_with("127.0.0.1:")),
            "回环 mock 未被发现: {hits:?}"
        );
        assert_eq!(hits[0].mode.as_deref(), Some("any"));
    }
}
