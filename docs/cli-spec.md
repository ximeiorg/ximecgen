# CLI 规格（cli-spec）

> 状态：骨架（源自计划 §3.11，落地 `tools/ximecgen-cli`）。命令树与计划一致；输出信封/退出码/自描述 schema 为实现依据。
> 定位：AI / 脚本 / CI 不经过 GUI 完成「读配置 → 查询字段与版本能力 → 修改 → 校验 → 渲染预览 → 导出/导入」闭环；与桌面端共享 core/versions/layouts/render，不依赖 GPUI。

## 1. 设计原则（实现约束）

- **机器可读优先**：所有命令支持 `--json`，统一信封 `{ schemaVersion, ok, data, error }`；默认人类可读；`--json` 输出禁止混入人类提示；非 TTY 不输出颜色/进度动画；日志走 stderr。
- **稳定退出码**：`0` 成功；`1` 校验/操作失败；`2` 用法错误；`3` 未找到；`4` 版本不兼容（按需细化）。
- **错误结构**：`{ code, message, path, hint }`，`path` 为 JSON Pointer，可定位到字段；未知动作/命令/预设告警复用同结构。
- **可脚本化**：`-` 表示 stdin/stdout；非交互永不提问（破坏性操作显式 `--yes`/`--force`）；原子写（`--atomic`，失败不留半成品）；`--dry-run` 输出变化不落盘。
- **同一文档模型**：操作走 WorkingDocument + ops（保留字段顺序/未知字段/YAML 1.2 `y/n` 字符串）；导出规范化不保留注释；修改先经过 validate。
- **可发现性（AI 自描述）**：`help --json` / `commands --json`（命令树、参数、输出 schema 版本）；`schema --json`（字段描述/默认/版本/平台）；`actions --json`（动作/命令/图标 token，见 `docs/action-registry.md`）；`version features`（特性矩阵）。
- **安全边界**：路径限制在项目/指定文件内；`.xly` 解包白名单 + 防路径穿越（不执行包内脚本）；网络命令（模板远端同步、设备推送）显式参数开启。

## 2. 命令树（与计划 §3.11.2 一致）

```
ximecgen
├── project   init / import / info / set-version / save|format
├── doc       get / describe / set / remove / apply(--ops) / resolve / validate
│             / compat / diff / schema / actions
├── template  list / show / use / sync
├── resource  list / add / remove
├── version   list / show / features / matrix
├── preview   render / scene / hitmap
├── export    export(yaml|xly) / import / bundle
├── device    scan / push            （阶段 7）
└── tools     help / commands / schema-version / completions
```

关键参数（完整以计划为准）：`render --out <png> [--device phone|landscape|tablet] [--section <s>] [--dark|--light] [--scheme <id>] [--scale <f>] [--width <dp>] [--interaction '<key>:<gesture>'] [--meta <json>]`；`apply --ops <file|-> [--dry-run] [--atomic]`；`compat --target <v>`（可选清理）。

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

## 4. ops 语法（doc apply）

- 文件/stdin JSON 数组，每项 `{ op, path, value }`；`op ∈ set / remove / add / insert / replace / rename`（与桌面编辑器共用）。
- `set` 值支持 `--type yaml|json` 或字符串自动识别（标量/内联）；列表整段替换语义与合并规则一致（`docs/config-merge-rules.md`）。

## 5. AI 典型工作流

1. `template list --json` → `project init --template <id> --dir <path>`。
2. `doc schema --target latest --json` / `doc describe <dir> <pointer> --json`。
3. `doc apply <dir> --ops - --dry-run --json` → 确认后去掉 dry-run 执行。
4. `doc validate --json` → 按 `path`/`code` 修正。
5. `preview render --out preview.png --device phone --dark --section qwerty --interaction 'q:long_press' --meta meta.json`（多设备/状态批量）。
6. `export --format xly --out <file.xly>` 或 `device push`。

## 6. 分阶段落地

| 阶段 | 命令 |
| --- | --- |
| 1 | `project` 基础、`doc get/set/remove/apply/resolve/validate/compat/diff/schema/actions`、`version list/show/features/matrix`、`tools help/commands/schema-version` |
| 2 | `preview render/scene/hitmap`（接 xime-keyboard-render） |
| 3 | `template list/show/use/sync`、`resource list/add/remove`、`export/import/bundle` |
| 7 | `device scan/push` |

## 7. 验收

- 无 GUI Linux CI 闭环：模板 → 修改 → 校验 → PNG 渲染 → 导出 `.xly`。
- `--json` 有 schemaVersion 与稳定结构；错误可定位 path/code；退出码符合约定；`--dry-run` 不写盘；原子写无半成品。
- `help/commands --json` 自描述完整；关键命令有 shell 冒烟测试与 AI 工作流集成测试。
- 同一工程 CLI 与桌面端产出的 Resolved/Scene/PNG 一致（共享逻辑 + 黄金测试）。

## 8. 现状与缺口

- 当前 `tools/ximecgen-cli` 骨架已有：`validate`、`export`、`fields`、`apply-ops`、`scene`（部分）、`snapshot`（占位）。
- 缺口：`--json` 信封、退出码、`help/commands --json` 自描述、stdin/stdout、`--dry-run`/`--atomic`、`project/template/resource/version/preview` 子命令（阶段 1–3 逐步补齐）。