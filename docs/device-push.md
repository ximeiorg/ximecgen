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

### 2.2 设备互联 P2P（调研存档；2026-12-27 降级——LAN scan + 扫码配对 + 手填已覆盖地址获取，重启需 Xime 侧扩 topic/配对流程）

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

## 4. 错误码与流程（首版已落地）

编排收口 `xime-workspace::device`（CLI `device_cmds.rs` 与桌面 `device_push.rs` 同源）：
`build_payload`（工程 → `.xly` / 单 yaml；xly 文件透传）→ `precheck`（`GET /config` 指纹）→
`push`（`POST /upload` multipart + 回执解析）。

| code | 退出码 | 触发 |
| --- | --- | --- |
| `device-not-found` | 3 | 来源既非工程（缺 `.ximecgen/project.toml`）也非文件 |
| `device-unreachable` | 1 | TCP 连接失败/超时（预检或上传；实推致命，`--dry-run` 仅告警） |
| `push-failed` | 1 | HTTP 层失败（无响应/非 200） |
| `build` | 1 | 载荷构建失败（yaml/xly 解析或打包） |
| `push-gate` | 1 | 门禁硬失败：yaml 超 2MiB 写入上限 / xly 条目越 Xime 白名单 |
| `qr` | 1 | 二维码解码失败（图像损坏/无码/内容非导入 URL） |
| `usage` | 1 | 地址非法 / 未知 `--format` / `--address` 与 `--qr` 未二选一 |

非 Xime 指纹（`/config` 200 但无 `mode`/`app:"xime"`）：告警继续推送（`data.warning` /
`precheck.xime=false`）。**推送前门禁** `device::push_gate`（`build_payload` 之后、
`push_checked` 之前，双端同源）：

- 硬失败（`build`(1)）：单 yaml 载荷超 Xime 写入上限 2MiB（真源
  `WirelessTextFilePolicy.MAX_WRITE_BYTES`，Xime CONFIG 导入逐文件写）；xly 条目越出
  Xime 白名单（真源 `XimeIndexSource.validateLayoutPackage`：仅根级
  `xime.custom.yaml` 与 `themes/`、`fonts/`、`sounds/`，段内不得为空 / `.` / `..`——
  越界条目 Xime 整包拒绝，预检提前拦截）。
- 软告警（`data.gate` 数组 / 桌面状态栏「gate N 告警」）：目标版本兼容不支持字段
  （工程读 meta `target`，单 yaml / 缺省回退 latest；`source=None` 跳过）。

### 4.1 二维码配对（扫码获取地址）

Xime 无线导入页的二维码给出 `http://<ip>:<port>`（§2.1 真实端口），是 LAN 扫描
（AP 隔离/跨网段/多网卡时失效）与手填 URL 之间的第三条路——零输入拿地址。

- **共享解码**：`xime_device_link::qr`（`rqrr` 灰度 capstone 定位 + 纠错解码 →
  `normalize_import_url`：接受 `http(s)://host:port[/…]` 或裸 `host:port`，端口必填，
  路径/查询丢弃）；编排出口 `xime_workspace::device::decode_qr`。
- **CLI**：`xcg device pair <image>`（解码 + `/config` 指纹预检回执，不可达仍 exit 0
  ——回执记录地址）；`xcg device push <dir> --qr <image>`（与 `--address` 二选一，
  解码后一步推送）。
- **桌面**：推送对话框开着时**拖入二维码 PNG** → 窗口拖放 Submit 分流
  `device_qr_drop`（解码 → 落手填 URL 框 + 选中，与 CLI 同源）。
- **v1 限制**：仅 PNG（image crate 只带 png 特性；手机截图即 PNG）；摄像头实时扫码
  归后续增强。测试：`qr` 单测 4（roundtrip/规范化/非 URL/空白图）+
  `device_cli_test` pair×3 + push --qr×1。

## 5. 调研 TODO

- [x] 通读 `WirelessImportHelper.kt`：端点、端口选择、白名单策略、`/config` 模式含义（见 §2.1）
- [x] 通读 `ImportManager`：`.xly` 导入路径与刷新触发（`importStream` 流式导入；`.xly` 在 UPLOAD_SUFFIXES 白名单内，路由到 LAYOUT_PACKAGE）
- [x] 通读 `libximep2p`：消息类型、配对流程、可复用性（见 §2.2；帧层 topic 通用，扩展点明确）
- 本地仓库参考：`~/StudioProjects/Xime`、`~/vscode/libximep2p`