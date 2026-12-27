# 设备推送（device-push）

> 状态：骨架 + 调研记录（源自计划 §3.6）。落地：`crates/xime-device-link`。
> 现状调研对象：Xime `settings/WirelessImportHelper.kt`、`third_party/libximep2p`、`ImportManager`。

## 1. 需求

电脑端把当前布局以 `.yaml` 单文件或 `.xly` 布局包推送到手机 Xime。

> **落地进度**：LAN 首版已实现——`crates/xime-device-link/src/lib.rs`（发现/指纹/multipart/回执，mock 测试 8 项）+ 桌面「文件 → 导出到手机…」（`apps/desktop/src/app/device_push.rs`：自动扫描列表 + 手填 URL + 推送回执）。Xime 侧零改动。

## 2. 可复用能力

### 2.1 局域网网页导入（首版路径，无需改 Xime）

源码定位：`settings/WirelessImportHelper.kt`（621 行，Ktor CIO 内嵌服务）。

- 端口：**5000–5099** 顺序探测可绑定端口（`findAvailablePort`），二维码给出 `http://<ip>:<port>`。
- 两种模式（`/config` 返回 `mode`）：`lexicon`（仅词库导入，`lexiconSchemeIds` 非空）/ `any`（全类型）。
- 端点（已逐行核对）：
  - `GET /`（首页）、`GET /assets/{file...}`（前端静态资源）
  - `GET /config` → `{"mode":"any|lexicon"}`
  - `GET /tree` → filesDir 递归文件树（name/path/size/mtime）
  - `GET /read?path=`（文本内容）、`GET /download?path=`（流式下载）
  - `POST /delete`、`POST /write`（路径白名单 `WirelessTextFilePolicy.isWritableTarget` + 原子写 `writeTextAtomically`）
  - `POST /upload`（multipart，流式落盘）→ `ImportManager` 按后缀路由导入 → 回执 `{success,file,kind,message}`
- 路径安全：`safeResolve` 阻止 `..` 目录穿越（解析失败回退按 filesDir 相对路径）。
- 上传支持后缀（`ImportManager.UPLOAD_SUFFIXES`）：`.schema.yaml` `.dict.yaml` `.yaml` `.yml` `.gram` `.zip` `.tar.gz` `.tgz` **`.xly`** `.xipk` `.scel` `.bdict` `.bin` `.dict` `.txt` 图片 `.jpg/.jpeg/.png` 字体 `.ttf/.otf/.woff/.woff2` 音频 `.ogg/.wav/.mp3`。
- 导入类型（`ImportKind`）：LEXICON / LAYOUT_PACKAGE / SCHEME_PACKAGE / CONFIG / GRAMMAR / SOUND / FONT / IMAGE / PLUGIN；回执 `kind` + `message`（kindHint 按类型给提示文案）。
- 桌面端客户端流程：发现/输入地址或扫码 → 预检 `/config` 模式与 `/tree` → 上传 → 展示导入结果回执。

### 2.2 设备互联 P2P（后续，需协议扩展）

- `libximep2p`（Rust，`~/vscode/libximep2p`；SPAKE2（6 位码零填充 ASCII 作密码）+ Ed25519Group + ChaCha20Poly1305 帧加密；配对码 60s 有效、`MAX_ATTEMPTS` 限制），模块：`app/code/error/frame/identity/node/pair_session/pairing/proto/random/session/store/transport`。
- 帧层通用：`send_message(topic, payload)`（`TopicMessage {topic, ...}`），剪贴板同步即 `topic = "clipboard"` 的 JSON——**新增布局推送只需定义新 topic，不必扩展帧层**（proto.rs 注释明确）。
- 常驻推送需新增 topic（如 `layout`/`file`）+ 文件传输分块；桌面端可复用同一协议 crate（GPL 与版本基线注意）。
- Xime 侧子模块：`third_party/libximep2p` + `xime-p2p`/`xime-p2p-c`/`xime-sync-domain`。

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

- [x] 通读 `WirelessImportHelper.kt`：端点、端口选择、白名单策略、`/config` 模式含义（见 §2.1）
- [x] 通读 `ImportManager`：`.xly` 导入路径与刷新触发（`importStream` 流式导入；`.xly` 在 UPLOAD_SUFFIXES 白名单内，路由到 LAYOUT_PACKAGE）
- [x] 通读 `libximep2p`：消息类型、配对流程、可复用性（见 §2.2；帧层 topic 通用，扩展点明确）
- 本地仓库参考：`~/StudioProjects/Xime`、`~/vscode/libximep2p`