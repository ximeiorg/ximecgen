# CLI 规格（cli-spec）

> 状态：阶段 1/2/3/7 与共享核心对齐（M0–M6）已落地（源自计划 §3.11，落地 `apps/cli`，二进制名 **`xcg`**）。输出信封/退出码/自描述 schema 为实现依据。
> 共享核心与 CLI 领域能力对齐的开发计划见 [`xcg-gui-parity-plan.md`](xcg-gui-parity-plan.md)（配置编辑直接走 `yaml` 的 YAML key/value；不镜像桌面会话状态）。
> 定位：AI / 脚本 / CI 不经过 GUI 完成「读配置 → 查询字段与版本能力 → 修改 → 校验 → 渲染预览 → 导出/导入」闭环；与桌面端共享 core/versions/layouts/render，不依赖 GPUI。
> 用户手册见 [`xcg.md`](xcg.md)（本文是实现规格：信封/退出码/语法约束）。

## 1. 设计原则（实现约束）

- **机器可读优先**：所有命令支持 `--json`，统一信封 `{ schemaVersion, ok, data, error }`；默认人类可读；`--json` 输出禁止混入人类提示；非 TTY 不输出颜色/进度动画；日志走 stderr。
- **稳定退出码**：`0` 成功；`1` 校验/操作失败；`2` 用法错误；`3` 未找到；`4` 版本不兼容（按需细化）。
- **错误结构**：`{ code, message, path, hint }`，`path` 为 JSON Pointer，可定位到字段；未知动作/命令/预设告警复用同结构。
- **可脚本化**：`-` 表示 stdin/stdout；非交互永不提问（破坏性操作显式 `--yes`/`--force`）；原子写（`--atomic`，失败不留半成品）；`--dry-run` 输出变化不落盘。
- **同一文档模型**：操作走 WorkingDocument + ops（保留字段顺序/未知字段/YAML 1.2 `y/n` 字符串）；导出规范化不保留注释；修改先经过 validate。
- **可发现性（AI 自描述）**：`help --json` / `commands --json`（命令树、参数、输出 schema 版本）；`schema --json`（字段描述/默认/版本/平台）；`actions --json`（动作/命令/图标 token，见 `docs/action-registry.md`）；`version features`（特性矩阵）。
- **安全边界**：路径限制在项目/指定文件内；`.xly` 解包白名单 + 防路径穿越（不执行包内脚本）；网络命令（模板远端同步、设备推送）显式参数开启。

## 2. 命令树（目标态，与 parity plan §6 一致）

```
xcg
├── project   init / import / info / set-version / save / format
│             / save-as / rename / duplicate / delete / reset-template
├── yaml      get / set / remove / apply / replace / format / resolve
│             / validate / compat / diff / describe / schema / actions
│             （--key YAML 键路径与 --pointer 互斥）
├── settings  get / set / reset
├── template  list / show / use / save-as / sync（--query / --offline / --refresh）
├── resource  list / add（--overwrite）/ replace / remove
├── preview   scene / render / hitmap / interact
├── version   list / show / features / matrix（--query / --category）/ compare
├── device    scan（--host / --timeout）/ push（--address / --qr / --format / --dry-run）
│             pair（二维码图片 → 解码地址 + 指纹预检）
├── export    export(yaml|xly)（--prune / --apply-app-version / --target）
│             / import / bundle
└── tools     help / commands / schema-version / completions / parity
              / info / shortcuts
```

> 配置编辑统一 `yaml` 的 YAML key/value（不镜像桌面 `scheme`/`layout`/`preset` 包装命令）；
> 工程会话状态（最近工程/撤销重做/恢复缓冲/自动保存）只属于桌面。

关键参数（完整以 `tools commands --json` 为准）：`yaml set <dir> --key <k> --value <v|@file|-> [--type auto|json|yaml] [--dry-run] [--expect-sha256 <sha>]`；`apply --ops <file|-> [--dry-run] [--atomic]`；`compat --target-version <v> [--prune] [--strict]`；`device push <dir|file> --address <addr> | --qr <image> [--format xly|yaml] [--dry-run]`；`device pair <image>`。

## 3. JSON 输出信封

```json
{
  "schemaVersion": "ximecgen.cli/1",
  "ok": true,
  "data": { },
  "error": { "code": "...", "message": "...", "path": "/keyboard/qwerty/keys/q", "hint": "..." }
}
```

- `schemaVersion` 随命令输出结构变更递增（`tools schema-version` 查询当前值）。
- 失败信封：`ok: false` + `error`；退出码按 §1 映射。

## 4. ops 语法（yaml apply）

- 文件/stdin JSON 数组，每项 `{ op, path, value }`；`op ∈ set / remove / add / insert / replace / rename`（与桌面编辑器共用）。
- `set` 值支持 `--type yaml|json` 或字符串自动识别（标量/内联）；列表整段替换语义与合并规则一致（`docs/config-merge-rules.md`）。

## 5. AI 典型工作流

1. `template list --json` → `template use <id> <dir>`（模板起步）或 `project init <dir>`（空白起步）。
2. `yaml schema --target latest --json` / `yaml describe <dir> <pointer> --json`。
3. `yaml apply <dir> --ops - --dry-run --json` → 确认后去掉 dry-run 执行。
4. `yaml validate --json` → 按 `path`/`code` 修正。
5. `preview render --out preview.png --device phone --dark --section qwerty --interaction 'q:long_press' --meta meta.json`（多设备/状态批量）。
6. `export --format xly --out <file.xly>` 或 `device push`。

## 6. 分阶段落地

| 阶段 | 命令 |
| --- | --- |
| 1 | `project` 基础、`yaml get/set/remove/apply/resolve/validate/compat/diff/schema/actions`、`version list/show/features/matrix`、`tools help/commands/schema-version` |
| 2 | `preview render/scene/hitmap`（接 xime-keyboard-render） |
| 3 | `template list/show/use/sync`、`resource list/add/remove`、`export/import/bundle` |
| 7 | `device scan/push` |

## 7. 验收

- 无 GUI Linux CI 闭环：模板 → 修改 → 校验 → PNG 渲染 → 导出 `.xly`。
- `--json` 有 schemaVersion 与稳定结构；错误可定位 path/code；退出码符合约定；`--dry-run` 不写盘；原子写无半成品。
- `help/commands --json` 自描述完整；关键命令有 shell 冒烟测试与 AI 工作流集成测试。
- 同一工程 CLI 与桌面端产出的 Resolved/Scene/PNG 一致（共享逻辑 + 黄金测试）。

## 8. 现状与缺口

- 阶段 1 已落地（`apps/cli`）：
  - 命令树 `project init/import/info/set-version`、`yaml get/set/remove/apply/resolve/validate/compat/diff/describe/schema/actions`、`version list/show/features/matrix`、`tools help/commands/schema-version`、`export`。
  - 统一信封 `{schemaVersion:"ximecgen.cli/1", ok, data, error{code,message,path,hint}}`；`--json` 全局；退出码 0/1/2/3/4（`compat --strict` 不满足 → 4）。
  - `-` stdin/stdout、`@file` 文件参数、`--dry-run`、`--atomic`（临时文件 + rename）。
  - ops 批量格式 `set/add/remove/insert/replace/rename`（`rename` 的 `value` 为新路径）；`walk_to_parent` 新建容器按 `ARRAY_FIELDS` 白名单判定数组/对象（`keys` 数字形态键为对象）。
  - `yaml resolve` 接 `xime-config-core::resolved`（基座快照 + CapabilitySet 门控 + `unsupported_fields`）；`yaml compat` 接 `compat` 报告（不支持字段/资源要求/app_version 建议/`--prune` 清理）。
  - 集成测试 `tests/cli_test.rs`：AI 典型工作流闭环 + 信封/退出码（5 用例）。
- 阶段 2 已落地：
  - `preview render/scene/hitmap`（`preview_cmds.rs`，接 `xime-keyboard-core` 布局 + `xime-keyboard-render`）：`--device/--dark/--section/--scale/--interaction` 参数；PNG 恒写 `-o`（`scene` 仅输出元数据）+ `--meta` JSON（层哈希/键数）；字体 `--font` 可重复、缺省扫工程根/文件同级/cwd 的 `assets/fonts`。
- 阶段 3 已落地（第一批）：
  - `template list/show/use`（`template_cmds.rs`，接 `xime-layouts` 内置快照）：`list --target <v>` 兼容标记；`show <id>` 详情（min_app_version/覆盖范围/资源/兼容降级提示）；`use <id> <dir> --target <v> [--no-clobber]` 派生工作副本（配置原样拷入 + `sounds/themes/fonts` 白名单资源拷入 + `project.toml.template` 来源记录）。
  - `export --format yaml|xly [--force]`：yaml 规范化（含资源工程无 `--force` → `needs-xly` 拦截 exit 1）；xly 打包（根级 custom 规范化 + 白名单资源，`-o` 必填二进制）。
  - `import <file> [dir] [--target <v>] [--force]`：`.yaml` 校验导入 / `.xly` 安全解包（`xime-layouts::xly`：路径穿越/符号链接/扩展名/压缩炸弹/总量上限，被拒条目报告不中断）；已有工程需 `--force`。
- 阶段 3 已落地（第二批，阶段 3 收口）：
  - 远端模板：`template sync [--index <url|path>] [--target <v>]`（`index.ximei.me/layouts/index.yaml` 兼容解析 `xime-layouts::remote`：21 条报告 + builtin/remoteOnly 标记 + 版本兼容判定）；`sync --download <id> --dir <path> [--force]`（当前版本 Release 附件 .xly/.zip/.yaml → ureq 拉取 → sha256 校验 → 复用 import 字节导入；网络代理走 `https_proxy` 环境变量）。
  - 模板管理：`template save-as <id> <dir> [--title] [--description]`（本地 store `$XIMECGEN_TEMPLATES` > XDG > `~/.local/share/ximecgen/templates`；custom+资源+template.json 派生记录）；`project reset-template <dir> --yes`（恢复 project.toml 记录模板）；`template use --all <root>`（批量派生全部模板）；`template list` 并入本地条目（source=local），`resolve_files` 内置优先/本地回退。
  - 资源管理：`resource list <dir>`（`xime-layouts::assets::check_resources`：清单/引用/missing/unreferenced/invalid/total_bytes；引用源 `keys.<id>.sound`/`keyboard.fonts.*`/`background{type:image,src}`）；`resource add <dir> <sources...> [--as sounds|themes|fonts] [--dry-run]`（文件/目录/zip/xly 资源包，扩展名推断或显式，`--as` 跳过扩展名白名单）；`resource remove <dir> <names...> --yes`（白名单路径范围校验）。
  - 快照同步：`snapshot layouts [--source <path>] [--dest <dir>] [--sync]`（模板仓库 ↔ fixtures/xime-layouts；sha256 文件级 diff + 模板级 added/removed/changed/unchanged；sync 重拷 + MANIFEST.json 重生成）；`snapshot xime [...] [--sync]`（base/xime.yaml + config_examples diff；sync 更新 SOURCE.json sha256/synced_at/commit 保留其余字段）。
  - 测试：`remote_test.rs`（4）+ `template_remote_test.rs`（4，`XIMECGEN_REMOTE_TEST=1` 网络门控）+ `resource_cli_test.rs`（5）+ `snapshot_cli_test.rs`（4）+ `template_roundtrip_test.rs`（2：模板库全遍历 yaml 等价 + 资源模板 xly 字节一致）+ `cli_e2e_test.rs`（2：无 GUI 全链路 use→apply→validate→preview PNG→export xly→import→resolve）；release：`.github/workflows/cli-release.yml`（三平台 matrix + SHA256SUMS + INSTALL）。
- 审查修正（2026-12）：`yaml schema` 字段描述符扩至 175 条（含 `{section}/{key}/{name}` 模板）；`yaml describe` 占位匹配；`yaml schema --section` 过滤；`yaml validate --json` 失败也输出 `data.errors`（按 path 可定位）。
- 缺口（阶段 3 后续+）：
  - `xcg mcp` 包装（计划明确「不在首版承诺」）
- 审查修正（2026-12 第二批）：已补 `tools completions bash|zsh|fish`、`project format/save`、`bundle <dir> --out <dir|.xly>`（目录→各 `<id>.xly`+manifest / 文件→单 zip：`manifest.json`+`<id>/...`）；`yaml validate` 输出带 `resources`（工程目录：missing/unreferenced/invalid/totalBytes）与 `compat`（unsupported/appVersion）；`template show` 输出 `requiredFeatures`（含目标是否支持）。
- 校验通道结构化（2026-12-27）：`ValidationResult` 三通道同构 `Vec<ValidationError{path, message, severity}>`——errors（`"error"`）/ warnings（`"warning"`，原 `Vec<String>`，30 处产点补 path）/ hints（`"hint"`，`legacy.rs` 旧 schema 对照：`'`→`comma`、数组绑定、3 行 rows，Q-18/Q-22，不影响 valid/strict）；`yaml validate --json` 三通道齐发，桌面校验面板 warnings/hints 行均可点击定位（`jump_to_path`），web `ValidationPanel` 渲染 path+message。
- 共享核心与领域能力对齐（M0–M6，2026-12；见 `xcg-gui-parity-plan.md`）：
  - 共享 crate：`xime-workspace`（session 工程文件操作 / paths 状态目录 / settings 共享设置 / templates 索引缓存 / device 推送编排 / parity 清单），CLI 与桌面同源；桌面会话状态不进 CLI。
  - 工程生命周期：`project save-as|rename|duplicate|delete --yes`；`settings get/set/reset`（`$XIMECGEN_HOME/settings.json` 与桌面同源）。
  - 文档编辑：`yaml --key <yaml键路径>`（与 `--pointer` 互斥；下标/引号键/往返）；`yaml replace --file`；`yaml format`；字段提交语义共享（hex/标量/平台/剪枝，`--dry-run` diff + `--expect-sha256` 乐观锁）。
  - 模板：`template list --query`；`sync [--index] [--offline|--refresh]` 本地索引缓存（`$XIMECGEN_HOME/template_index.yaml`，拉取失败回落缓存 + warning；与桌面共用存储）。
  - 资源：`resource replace <dir> <target> <source> --yes [--dry-run]`（文件目标单文件覆盖 / 目录目标清空落位）；`resource add --overwrite`（目标已存在缺省拒绝）。
  - 导出：`export --prune [--apply-app-version] [--target <v>]`（compat 报告 + 清理 + app_version 建议，只作用导出值不回写工程；warnings 随 data）。
  - 版本：`version compare <a> <b>`（能力集 added/removed/changed_in 区间 + 基座快照差异）；`version matrix --query <q> [--category <c>]`。
  - 预览：`preview interact --events <file|->`（事件脚本 `ximecgen.preview/1` 驱动状态机；默认设备读 `settings.default_device`）。
  - 设备（阶段 7 / M5）：`device scan [--host <ip>] [--timeout <ms>] [--read-timeout <ms>]`（主网卡 /24 + 回环，5000–5099，`/config` 指纹）；`device push <dir|file> --address <addr> [--format xly|yaml] [--dry-run]`（`xime-workspace::device` 编排：`push_gate` 门禁——yaml 超 2MiB / xly 条目越 Xime 白名单硬错 + 目标版本兼容软告警 `data.gate` → 预检不可达 → `device-unreachable` exit 1、非 Xime 指纹告警继续 → multipart 上传 + 回执；mock HTTP 全链路测试 `device_cli_test.rs`）；桌面 `device_push.rs` 复用同一编排。
  - 设备·二维码配对（2026-12-27）：`xime_device_link::qr` 解码（rqrr 灰度 capstone + 导入 URL 规范化）→ `device pair <image>`（解码 + 指纹预检回执）/ `device push --qr <image>`（与 `--address` 二选一）；桌面推送对话框拖入二维码 PNG → `device_qr_drop` 同源解码落地址。详见 `device-push.md` §4.1。
  - 自描述（M6）：`tools parity`（GUI↔CLI 映射清单，PLANNED 清零）；`tools info`（版本/平台/状态目录/版本目录规模）；`tools shortcuts`（桌面菜单快捷键 ↔ CLI 映射，menu.rs 同源）；`tools commands` 命令树 + completions 全面同步。
  - 测试加固：`cli_e2e_test.rs` tmp_root 加 pid 后缀（并发/重跑不互删）。
- 二进制名：`xcg`（包名仍 `ximecgen-cli`，Cargo `[[bin]]` 显式指定；信封 `schemaVersion` 仍为 `ximecgen.cli/1` 不变）。