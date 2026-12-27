# xcg 使用手册

> **定位**：用户手册。`cli-spec.md` 是实现规格（信封/退出码/语法的约束依据），本文教你怎么用。
> 命令面唯一权威是 `xcg tools commands --json`（与 clap 同源）；本文示例均为可复跑的真实命令。
> 计划沿革见 `xcg-gui-parity-plan.md`（M0–M6，已完成），遗留缺口见 `cli-spec.md` §8。

---

## 1. xcg 是什么

Xime 配置生成器的命令行工具，与桌面 App **共享同一套核心库**（`xime-workspace` /
`xime-config-core` / `xime-keyboard-core` / `xime-keyboard-render` / `xime-layouts` /
`xime-versions`），不依赖 GPUI。面向 AI、脚本、CI 与日常手敲，覆盖完整闭环：

**建工程 → 探查字段 → 改配置 → 校验 → 渲染预览 → 回放交互 → 导出 → 推送到手机**。

三条心法：

1. **工程** = `xime.custom.yaml`（无损文档树：保留字段顺序/未知字段/键序）
   + 白名单资源目录（`sounds/` `themes/` `fonts/`）+ `.ximecgen/project.toml`（目标版本、模板来源）。
2. **配置编辑只有一个入口**：`yaml` 子命令的 key/value 与 ops；二进制素材走 `resource`。
   两边的接缝对账用 `resource list`（refs = 配置里引用了资源的路径数）。
3. **一切可脚本化**：`--json` 信封、`-` 表示 stdin/stdout、`@file` 文件参数、
   `--dry-run` 只看变化、`--atomic` 原子写、`--expect-sha256` 乐观锁、破坏性操作显式 `--yes`。

---

## 2. 安装与状态目录

```bash
# 本地构建（产物 xcg）
cargo build -p ximecgen-cli            # debug
cargo build -p ximecgen-cli --release
# CI 发布：.github/workflows/cli-release.yml（三平台 + SHA256SUMS）
```

| 路径 | 用途 |
| --- | --- |
| `$XIMECGEN_HOME/settings.json` | 应用设置（与桌面设置对话框同源） |
| `$XIMECGEN_HOME/template_index.yaml` | 远端模板索引缓存（`template sync` 写） |
| `$XIMECGEN_TEMPLATES` | 本地模板库 store（`template save-as` 写；缺省 XDG 路径） |

```bash
# shell 补全（bash/zsh/fish）
xcg tools completions zsh > "${fpath[1]}/_xcg"
```

---

## 3. 十分钟上手：从零到手机

以做一套「夏日苏打」主题为例（每步可独立复跑）：

```bash
P=~/my-summer

# ① 建工程（骨架 = 最新基座 + 空 custom）
xcg project init $P --target 3.7.3

# ② 探查字段（不知道字段名时）
xcg yaml schema --section color_scheme            # 分区过滤
xcg yaml describe $P /color_schemes/summer        # 任意指针 → 字段说明

# ③ 写配置（单键 or 批量 ops）
xcg yaml set $P --key metadata.app_name --value '"夏日苏打"'
xcg yaml set $P --key color_schemes.summer.key_bg_color --value '"0xFFFFFDF4"'   # 颜色走 fieldcommit
xcg yaml set $P --key color_schemes.summer.keyboard_background.colors \
    --type yaml --value '[0xFFDFF7EF, 0xFF7ECFC0]'                                # 列表用 yaml 类型
xcg yaml apply $P --ops ops.json --dry-run        # 批量先看 diff
xcg yaml apply $P --ops ops.json

# ④ 校验（每次改动后的守门员）
xcg yaml validate $P          # 或 --json 取 data.errors/warnings/hints（均带 path 定位）

# ⑤ 资源（音效/图片/字体）
xcg resource add $P ./sounds ./themes ./fonts
xcg resource list $P          # refs/missing/unreferenced 对账

# ⑥ 预览自查（PNG 落盘，不弹 GUI）
xcg preview render $P --output light.png --dark light --candidates '苏打,素打'
xcg preview render $P --output dark.png  --dark dark
xcg preview interact $P --events script.json      # 手势/按键回放（§7）

# ⑦ 导出布局包（--prune 顺带清理目标版本不支持的字段）
xcg export $P --format xly --output $P/summer.xly --prune

# ⑧ 推送到手机（Xime → 设置 → 无线导入 先打开）
xcg device scan --json
xcg device push $P --address http://192.168.31.115:5000
# 回执 ok + 「布局包已导入」→ 手机 Xime 布局管理里应用
```

---

## 4. 通用约定

### 4.1 target 与值

- **target**：工程目录 / 单个 `.yaml` 文件 / `-`（stdin）。
- **`--key` vs `--pointer`**（互斥）：`--key` 是 YAML 键路径
  （`color_schemes.summer.key_bg_color`，数组下标 `keys.0.sound`，含点/空格的键加引号）；
  `--pointer` 是 JSON Pointer（`/color_schemes/summer/key_bg_color`）。
- **`--value`**：内联标量 / `@file` / `-`。解析类型 `--type auto|json|yaml`：
  - 颜色字段（键名含 `color`）传 `"0xRRGGBB[AA]"` **字符串**即走 fieldcommit 落 hex；
  - 列表/嵌套结构用 `--type yaml --value '[...]'` 或 `@file`。
- **写入类命令**都支持 `--dry-run`（diff 不落盘）、`--atomic`（临时文件 + rename）、
  `--expect-sha256 <sha>`（乐观锁，防并发覆盖）。

### 4.2 JSON 信封与退出码

```json
{ "schemaVersion": "ximecgen.cli/1", "ok": true, "data": { … } }
{ "schemaVersion": "ximecgen.cli/1", "ok": false, "error": { "code": "…", "message": "…", "path": "/…", "hint": "…" } }
```

| 退出码 | 含义 |
| --- | --- |
| 0 | 成功 |
| 1 | 校验/操作失败（含 `needs-xly` 拦截、`push-failed`） |
| 2 | 用法错误 |
| 3 | 未找到（`device-not-found` 等） |
| 4 | 版本不兼容（`yaml compat --strict`） |

### 4.3 自描述（AI 起步三连）

```bash
xcg tools commands --json    # 命令树 + 参数 + 信封/退出码
xcg yaml schema --json       # 字段描述符（175 条，含默认/版本/平台）
xcg yaml actions --json      # 动作/命令/手势槽/样式字段闭集
```

---

## 5. 命令参考

> 完整参数以 `xcg tools commands --json` / `xcg <cmd> --help` 为准；这里列常用形态。

### 5.1 project — 工程管理

```bash
xcg project init <dir> [--target <v>] [--no-clobber]   # 空白起步
xcg template use <id> <dir>                            # 模板起步（直接建新工程，免 init）
xcg project import <dir> <file>            # .yaml/.xly 导入为工程（安全解包）
xcg project info <dir>                     # 元数据/目标版本/校验摘要
xcg project set-version <dir> <v|latest>   # 切目标版本（仅元数据）
xcg project format|save <dir>              # 规范化 / 落盘
xcg project save-as <from> <to>            # 复制工程
xcg project rename <dir> --name <name>     # 改名
xcg project duplicate <from> <to>          # 克隆
xcg project delete <dir> --yes             # 删除
xcg project reset-template <dir> --yes     # 恢复 project.toml 记录的模板
```

### 5.2 yaml — 文档操作（配置编辑唯一入口）

```bash
xcg yaml get <target> [--key <k> | --pointer <p>] [--format yaml|json]
xcg yaml set <target> --key <k> --value <v|@file|-> [--type …] [--dry-run]
xcg yaml remove <target> --key <k> [--dry-run]
xcg yaml apply <target> --ops <file|-> [--dry-run]     # 批量 ops（§6）
xcg yaml replace <target> --file <f|->                 # 整文件替换
xcg yaml format <target>                               # 规范化
xcg yaml resolve <target> [--base <v>] [--format json|yaml]   # 合并后配置 + unsupported_fields
xcg yaml validate <target> [--strict]                  # 校验（errors/warnings/resources/compat）
xcg yaml compat <target> [--target-version <v>] [--prune <out>] [--strict]
xcg yaml diff <a> <b>                                  # 结构差异（路径级）
xcg yaml describe <target> <pointer>                   # 字段说明（位置参数）
xcg yaml schema [--section <s>] [--format json|tsv]    # 字段描述符
xcg yaml actions                                      # 动作/命令/槽位/样式字段
```

### 5.3 template — 模板库

```bash
xcg template list [--query <q>] [--target <v>]        # 内置 + 本地 + 远端标记
xcg template show <id> [--target <v>]                 # 详情（资源/所需特性/兼容）
xcg template use <id> <dir> [--target <v>] [--no-clobber]
xcg template use --all <root>                         # 批量派生全部模板
xcg template save-as <id> <dir> [--title …]           # 工程 → 本地模板
xcg template sync [--index <url|path>] [--offline|--refresh]
xcg template sync --download <id> --dir <path> [--force]   # 远端拉取导入
```

缺省源解析：`--index` > `settings.template_source` > 内置默认（index.ximei.me）。
拉取失败回落本地缓存 + warning；`--offline` 只读缓存；`--refresh` 强制失败即错。

### 5.4 resource — 资源管理

```bash
xcg resource list <dir>                    # 清单/refs/missing/unreferenced/invalid/total_bytes
xcg resource add <dir> <sources...> [--as sounds|themes|fonts] [--overwrite] [--dry-run]
xcg resource replace <dir> <target> <source> --yes [--dry-run]   # 文件目标覆盖 / 目录目标清空落位
xcg resource remove <dir> <names...> --yes
```

白名单：`sounds/`（ogg）`themes/`（png/jpg/svg/9.png）`fonts/`（ttf/otf）。
`add` 来源可为文件/目录/zip/xly；被拒条目报告不中断；`replace` 连 `--dry-run` 也要 `--yes`。

### 5.5 preview — 预览

```bash
xcg preview scene <target> [--meta]        # SceneIR 元数据（层哈希/键数）
xcg preview render <target> --output <png> [--meta]
xcg preview hitmap <target> --output <png> [--meta]
xcg preview interact <target> --events <file|-> [--out-dir <dir>]
```

场景公共参数：`--device phone-portrait|phone-landscape|tablet|floating`、
`--dark light|dark|follow-system`、`--section <id>`、`--candidates a,b,c`、
`--scheme <color_scheme 键>`、`--language <空格键文案>`、`--shift off|single|caps`、
`--ascii`、`--width/--height/--scale`、`--safe-area t,r,b,l`、`--backdrop none|warm|cool|night`、
`--font <path>`（可重复）、`--interaction <key>:<slot>`、`--scheme/--language`。

### 5.6 version — 版本目录

```bash
xcg version list [--with-base]             # 27 个版本
xcg version show <v>                       # 单版本详情 + 基座 sha
xcg version features [--version <v>] [--ids-only]
xcg version matrix [--query <q>] [--category <c>] [--features <id>…]
xcg version compare <a> <b>                # 能力集 added/removed/changed(区间) + 基座差异
```

### 5.7 device — 设备推送

```bash
xcg device scan [--host <ip>] [--timeout <ms>] [--read-timeout <ms>]
xcg device push <dir|file> --address <addr> [--format xly|yaml] [--dry-run]
xcg device push <dir|file> --qr <二维码图片.png>          # 与 --address 二选一
xcg device pair <二维码图片.png>                          # 解码 + 指纹预检（不推送）
```

发现：主网卡 /24 + 回环，5000–5099 端口，`GET /config` 指纹验明（`app:"xime"`）。
推送：预检（不可达 → `device-unreachable`；非 Xime 指纹 → 告警继续）→
`POST /upload` multipart → 回执（`layout_package`）。缺省推 `<工程名>.xly`。
**推送前门禁**（`data.gate` / 状态栏「gate N 告警」）：单 yaml 超 Xime 写入上限
2MiB（`WirelessTextFilePolicy.MAX_WRITE_BYTES`）或 xly 条目越出白名单
（根级 `xime.custom.yaml` + `themes/ fonts/ sounds/`）→ `build`(1) 硬错；
目标版本兼容不支持字段 → 告警清单不阻止（工程读 meta `target`，缺省 latest）。
**扫码配对**：手机 Xime 无线导入页二维码给出 `http://<ip>:<port>`，`--qr`/`pair`
解码即得地址（免 LAN 扫描/手填；AP 隔离/跨网段时的兜底路）。`pair` 不可达仍 exit 0
（回执记录地址）；解码失败 → `qr`(1)。桌面：推送对话框开着时拖入二维码 PNG 同效。
错误码：`device-not-found`(3) / `device-unreachable` / `push-failed` / `push-gate` / `qr`。
详见 `device-push.md`。

### 5.8 export / import / bundle

```bash
xcg export <input> --format yaml|xly --output <out> [--force]
            [--prune] [--apply-app-version] [--target <v>]
xcg import <file> [dir] [--target <v>] [--force]   # .yaml/.xly → 工程
xcg bundle <dir> --output <dir|.xly|.zip> [--force] # 目录→各 <id>.xly+manifest / zip
```

`--prune`/`--apply-app-version` 只改**导出值**不回写工程；资源工程导出 yaml 无 `--force`
→ `needs-xly` 拦截（exit 1）。bundle 输出目录需预先存在。

### 5.9 settings — 共享设置

```bash
xcg settings get [key]                     # 全部或单键
xcg settings set --appearance light|dark|system --default-device phone-portrait|… \
                 --font-size <px> --mono-font-size <px> --ui-font <f> --template-source <url|path>
xcg settings reset <keys...>
```

与桌面设置对话框同一份 `$XIMECGEN_HOME/settings.json`。

### 5.10 snapshot / tools

```bash
xcg snapshot layouts [--source <path>] [--dest <dir>] [--sync]   # 模板仓库 ↔ fixtures 差异/同步
xcg snapshot xime [--sync]                                        # 基座快照同步
xcg tools help|commands|schema-version|parity|info|shortcuts [--json]
xcg tools completions bash|zsh|fish
```

---

## 6. ops 语法（`yaml apply`）

文件/stdin JSON 数组，每项 `{ "op", "path", "value" }`：

| op | 语义 |
| --- | --- |
| `set` | 写值（容器缺失自动建；`ARRAY_FIELDS` 白名单判定数组/对象） |
| `add` / `insert` / `rename` | 列表追加 / 下标插入 / `value` 为新路径 |
| `replace` | 整段替换（**不走 fieldcommit**——颜色请用 `yaml set` 或 ops 里给整数） |
| `remove` | 删字段 |

```bash
xcg yaml apply $P --ops ops.json --dry-run    # 冻结格式 diff 预览
cat ops.json | xcg yaml apply $P --ops -      # stdin
```

> 实测经验：大批量结构化改动（几十上百条）走 `apply --ops` 一个事务；
> 单键探索/颜色修正走 `yaml set --key`（有 fieldcommit）。

---

## 7. 事件脚本（`preview interact`，`ximecgen.preview/1`）

```json
{
  "schemaVersion": "ximecgen.preview/1",
  "context": { "device": "phone-portrait", "section": "qwerty", "dark": "light" },
  "events": [ { "type": "tap", "key": "q" }, … ],
  "output": { "dir": "…", "hitmap": false, "scene": false }
}
```

裸事件数组 = 仅 events。31 种事件（`snake_case`）：

| 类别 | 事件 |
| --- | --- |
| 手势合成 | `tap`（300ms 内二次 = double_tap 绑定）/ `double_tap` / `long_press`（`ms`、`item` 气泡项）/ `swipe`（`from`+`direction` 或 `to`）/ `slide`（气泡拖选） |
| 指针级 | `down` / `move`（`to` 或 x/y）/ `up` / `cancel` / `tick` |
| 命令级 | `clear_all` / `undo_clear` / `delete`（count）/ `commit`（text）/ `select_candidate`（index）/ `repeat_space`（times）/ `move_cursor`（delta）/ `cycle_schema` / `shift_toggle` / `shift_caps` / `ascii_toggle` |
| 编辑器动作 | `select_all` / `copy` / `cut` / `paste` / `undo` / `redo` / `repeat`（输出区/预览剪贴板；`repeat` 重复上次上屏，redo 为预览补全对偶） |
| 场景 | `panel`（section 切段）/ `route`（emoji/symbol/… UI 路由）/ `press_key` |

每步返回完整状态：`output` / `selectAll` / `selectedKey` / `bubble` / `shift` / `ascii` / `track` /
`candidates` / `keyStates` / `sceneHash`；`final` 为终态。`--out-dir` 可落每步
`step-NN.png` / hitmap / scene JSON。

---

## 8. 配方

**换一套主题色**：`yaml set color_schemes.<id>.*`（颜色传 `"0x…"` 字符串）→
`yaml validate` → `preview render` 明暗双版 → `export` → `device push`。

**加数字行**：`yaml apply` 一条 ops 改 `keyboard.<sec>/layout/rows` 为 5 排 +
数字键 `keys.{1..0}` 各写 `{tap, long_press:{display:"bubble", values:[d, sym]}}`。

**给按键挂音效**：`resource add` 导入 ogg → ops 批量
`keyboard.<sec>/keys/<k>/sound = sounds/<dir>/<file>.ogg`。

**自定义手势预设**：`keyboard.actions.<name> = {label, action|use, icon}` →
槽位引用 `keyboard.<sec>/keys/<k>/swipe_left = {use: <name>}`
（槽闭集见 `yaml actions`：tap/double_tap/long_press/四方向）。

**模板横向对比**：`template use --all ~/tpls` → 每个模板 `preview render` 出图墙。

**CI 守门**：`yaml validate --strict` + `export --prune`（比对 warnings）+
`preview render` 黄金像素（`--meta` 层哈希字节级对比）。

---

## 9. 排错速查

| 症状 | 处置 |
| --- | --- |
| `needs-xly` 拦截 | 工程有资源，导出 yaml 需 `--force` 或改 `--format xly` |
| `device-not-found` / scan 0 命中 | 手机「Xime → 设置 → 无线导入」没开；`--host` 直指 IP 复核 |
| `device-unreachable` | 非同网段/防火墙；dry-run 预检只告警不拦截 |
| scan 扫不到（AP 隔离/跨网段） | 手机二维码截图 → `xcg device pair shot.png` 拿地址 |
| `qr` 解码失败 | PNG 截图（v1 只解 png）；图里得有完整二维码（别裁掉定位角） |
| 颜色落成十进制 | `replace` 绕过了 fieldcommit——改 `yaml set --key … --value '"0x…"'` |
| `resource add` 有 rejected | 扩展名不在白名单——看报告，必要时 `--as` |
| 列表写进去变字符串 | 加 `--type yaml`（或 `@file`） |
| 想知道某个动作合法值 | `yaml actions --json`（actions/commands/slots/style_fields 闭集） |
| GUI↔CLI 能力对账 | `tools parity`（43 条映射）/ `tools shortcuts`（15 快捷键） |

---

*文档随命令树演进维护；命令面出入以 `tools commands --json` 为准。*