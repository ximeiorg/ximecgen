//! 设备推送抽象（计划 §3.6、`docs/device-push.md`）。
//!
//! 首版实现路径：Xime 局域网网页导入（`WirelessImportHelper`，端口 5000–5099，
//! `POST /upload`）。P2P（libximep2p）与 adb 兜底后续补充。
//!
//! 骨架阶段：定义抽象 + 载荷模型 + LAN HTTP 客户端占位；网络实现阶段 7.2。

use serde::{Deserialize, Serialize};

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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PushReceipt {
    pub ok: bool,
    pub device_id: String,
    /// 设备端导入结果/错误原因。
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LinkError {
    #[error("发现设备失败: {0}")]
    Discover(String),
    #[error("推送失败: {0}")]
    Push(String),
    #[error("未实现（阶段 7 落地）")]
    Unimplemented,
}

/// 统一抽象：`discover` / `pair` / `push` / `status`。
pub trait DeviceLink {
    fn discover(&mut self) -> Result<Vec<DeviceCandidate>, LinkError>;
    fn push(&mut self, device: &str, payload: &LayoutPayload) -> Result<PushReceipt, LinkError>;
}

/// 局域网网页导入客户端（骨架；阶段 7.2 实现 /config 预检、/upload、回执）。
pub struct LanHttpLink {
    /// 用户输入/扫码得到的 base URL，如 `http://192.168.1.5:5000`。
    pub base_url: String,
}

impl DeviceLink for LanHttpLink {
    fn discover(&mut self) -> Result<Vec<DeviceCandidate>, LinkError> {
        // 阶段 7.2：5000–5099 端口探测
        Err(LinkError::Unimplemented)
    }

    fn push(&mut self, device: &str, _payload: &LayoutPayload) -> Result<PushReceipt, LinkError> {
        let _ = (device, &self.base_url);
        Err(LinkError::Unimplemented)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_basics() {
        let p = LayoutPayload::YamlFile {
            file_name: "xime.custom.yaml".into(),
            yaml: b"a: 1".to_vec(),
        };
        assert_eq!(p.file_name(), "xime.custom.yaml");
        assert_eq!(p.byte_len(), 4);
    }
}
