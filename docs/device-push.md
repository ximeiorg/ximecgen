# 设备推送（device-push）

> 状态：骨架 + 调研记录（源自计划 §3.6）。落地：`crates/xime-device-link`。
> 现状调研对象：Xime `settings/WirelessImportHelper.kt`、`third_party/libximep2p`、`ImportManager`。

## 1. 需求

电脑端把当前布局以 `.yaml` 单文件或 `.xly` 布局包推送到手机 Xime。

## 2. 可复用能力

### 2.1 局域网网页导入（首版路径，无需改 Xime）

- Xime 手机起 HTTP 服务：端口 **5000–5099**，二维码给出 `http://<ip>:<port>`。
- 已知端点（待源码逐行核对补全）：
  - `GET /`、`/config`（`any` | `lexicon` 模式）、`/tree`、`/read?path=`、`/download?path=`
  - `POST /delete`、`/write`（路径白名单 `WirelessTextFilePolicy`）、`/upload`（multipart → `ImportManager` 导入并自动刷新）
- 桌面端客户端流程：发现/输入地址或扫码 → 预检 `/config` 模式与 `/tree` → 上传 → 展示导入结果。

### 2.2 设备互联 P2P（后续，需协议扩展）

- `libximep2p`（Rust；SPAKE2 + X25519 + Ed25519 + ChaCha20；配对码 60s 有效），现用于剪贴板同步与消息主题。
- 常驻推送需扩展消息类型/文件传输；桌面端可复用同一协议 crate（GPL 与版本基线注意）。

### 2.3 USB / adb（开发兜底）

- `adb push` 到 `rime/` 或触发导入。

## 3. 预留抽象

```rust
trait DeviceLink {
    fn discover() -> …;
    fn pair() -> …;
    fn push(payload: LayoutPayload) -> …;
    fn status() -> …;
}
enum LayoutPayload { YamlFile { … }, XlyPackage { manifest: … } }
```

- 首版桌面 UI：推送到设备入口（网页导入说明 / 粘贴 URL 上传 / 导出文件）。
- 推送前后：本地校验、目标版本兼容（可探测则比对）、导入回执、覆盖确认/备份。
- 安全：局域网明文限用户主动开启的服务；P2P 走配对加密；无云服务。

## 4. 错误码与流程

TODO（阶段 7.1）：版本不兼容 / 包过大 / 资源非法 / 模式不匹配 / 上传失败 / 回执解析。

## 5. 调研 TODO

- [ ] 通读 `WirelessImportHelper.kt`：端点、端口选择、白名单策略、`/config` 模式含义
- [ ] 通读 `ImportManager`：`.xly` 导入路径与刷新触发
- [ ] 通读 `libximep2p`：消息类型、配对流程、可复用性
- [ ] 本地仓库参考：`~/StudioProjects/Xime`、`~/vscode/libximep2p`