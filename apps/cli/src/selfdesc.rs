//! `tools` 子命令：help / commands / schema-version（AI 自描述，cli-spec §1/§2）。

use clap::Subcommand;
use serde_json::json;

use crate::{CliError, Output, SCHEMA_VERSION};

#[derive(Subcommand)]
#[command(disable_help_subcommand = true)]
pub enum ToolsCommand {
    /// 帮助（人类可读）
    Help,
    /// 命令树自描述（JSON）
    Commands,
    /// 当前输出信封 schema 版本
    SchemaVersion,
}

pub fn run(command: ToolsCommand) -> Result<Output, CliError> {
    match command {
        ToolsCommand::Help => {
            let text = r#"xcg — Xime 配置生成器 CLI

命令树：
  project  init / import / info / set-version     工程管理
  doc      get / set / remove / apply             文档操作
           resolve / validate / compat / diff
           describe / schema / actions
  version  list / show / features / matrix        版本目录
  preview  scene / render / hitmap                预览（PNG/命中图）
  template list / show / use / save-as / sync     模板库（内置+本地+远端）
  snapshot layouts / xime [--sync]                fixtures 快照差异/同步
  resource list / add / remove                    资源管理（引用校验）
  export   <in> [-o out] [--format yaml|xly]      导出（规范化/xly）
  import   <file> [dir] [--target <v>]            导入 .yaml/.xly 工程
  tools    help / commands / schema-version       自描述
  export   <in> [-o out] [--atomic]               规范化导出 YAML

全局：--json（信封 ximecgen.cli/1）
`-` 表示 stdin/stdout；@file 表示文件参数。

退出码：0 成功 / 1 校验或操作失败 / 2 用法错误 / 3 未找到 / 4 版本不兼容（--strict）。

示例：
  xcg project init ./myproj --target 3.7.2
  xcg doc set ./myproj --pointer /keyboard/qwerty/keys/q/tap --value '"q"'
  xcg doc resolve ./myproj --tablet --json
  xcg doc compat ./myproj --target-version 3.5.0 --prune out.yaml
  xcg version features --version 3.7.2 --json
  xcg doc apply ./myproj --ops - --dry-run < ops.json"#;
            Ok(Output {
                data: json!({ "schemaVersion": SCHEMA_VERSION, "commands": command_tree() }),
                text: text.into(),
            })
        }
        ToolsCommand::Commands => Ok(Output {
            data: json!({ "schemaVersion": SCHEMA_VERSION, "commands": command_tree() }),
            text: String::new(),
        }),
        ToolsCommand::SchemaVersion => Ok(Output {
            data: json!({ "schemaVersion": SCHEMA_VERSION }),
            text: SCHEMA_VERSION.into(),
        }),
    }
}

/// 命令树（与 clap 定义同源维护）。
fn command_tree() -> serde_json::Value {
    json!({
        "project": {
            "about": "工程管理",
            "subcommands": {
                "init": { "args": ["dir?"], "flags": ["--target <v>", "--no-clobber"] },
                "import": { "args": ["dir", "file"], "flags": ["--atomic"] },
                "info": { "args": ["dir?"] },
                "set-version": { "args": ["dir?", "version"] },
                "reset-template": { "args": ["dir?"], "flags": ["--yes"] },
            }
        },
        "doc": {
            "about": "文档操作",
            "subcommands": {
                "get": { "args": ["target"], "flags": ["--pointer <p>", "--format yaml|json"] },
                "set": { "args": ["target"], "flags": ["--pointer <p>", "--value <v|@file|->", "--type auto|json|yaml", "-o <out>", "--atomic"] },
                "remove": { "args": ["target"], "flags": ["--pointer <p>", "-o <out>", "--atomic"] },
                "apply": { "args": ["target"], "flags": ["--ops <file|@file|->", "--dry-run", "-o <out>", "--atomic"] },
                "resolve": { "args": ["target"], "flags": ["--base <v>", "--tablet", "--format json|yaml"] },
                "validate": { "args": ["target"], "flags": ["--strict"] },
                "compat": { "args": ["target"], "flags": ["--target-version <v>", "--prune <out>", "--atomic", "--strict"] },
                "diff": { "args": ["a", "b"] },
                "describe": { "args": ["target", "pointer"] },
                "schema": { "flags": ["--target <v>", "--format json|tsv"] },
                "actions": {},
            }
        },
        "version": {
            "about": "版本目录",
            "subcommands": {
                "list": { "flags": ["--with-base"] },
                "show": { "args": ["version?"] },
                "features": { "flags": ["--version <v>", "--ids-only"] },
                "matrix": { "flags": ["--features <id>..."] },
            }
        },
        "tools": {
            "about": "自描述",
            "subcommands": {
                "help": {},
                "commands": {},
                "schema-version": {},
            }
        },
        "export": {
            "about": "导出（yaml 规范化 / xly 布局包）",
            "args": ["input"],
            "flags": ["-o <out>", "--atomic", "--format yaml|xly", "--force"]
        },
        "import": {
            "about": "导入 .yaml/.xly 为工程",
            "args": ["file", "dir?"],
            "flags": ["--target <v>", "--force"]
        },
        "preview": {
            "about": "预览（配置 → SceneIR/PNG/命中图；阶段 2.4）",
            "subcommands": {
                "scene": { "args": ["target"], "flags": ["-o <out>", "--base <v>", "--width <dp>", "--height <dp>", "--scale <n>", "--dark light|dark|follow-system", "--device phone-portrait|phone-landscape|tablet|floating", "--section <id>", "--candidates <a,b>", "--scheme <name>", "--language <name>", "--ascii", "--shift off|single|caps", "--safe-area <t,r,b,l>", "--font <path>", "--meta"] },
                "render": { "args": ["target"], "flags": ["同 scene", "-o <png>", "--meta"] },
                "hitmap": { "args": ["target"], "flags": ["同 scene", "-o <png>", "--meta"] },
            }
        },
        "template": {
            "about": "模板库（内置快照 + 本地 store + 远端索引；阶段 3.1/3.2）",
            "subcommands": {
                "list": { "flags": ["--target <v>"] },
                "show": { "args": ["id"], "flags": ["--target <v>"] },
                "use": { "args": ["id?", "dir?"], "flags": ["--target <v>", "--no-clobber", "--all"] },
                "save-as": { "args": ["id", "dir"], "flags": ["--title", "--description"] },
                "sync": { "flags": ["--index <url|path>", "--target <v>", "--download <id>", "--dir <path>", "--force"] },
            }
        },
        "resource": {
            "about": "资源管理（白名单目录 + 引用校验；阶段 3.3）",
            "subcommands": {
                "list": { "args": ["dir?"] },
                "add": { "args": ["dir", "sources..."], "flags": ["--as sounds|themes|fonts", "--dry-run"] },
                "remove": { "args": ["dir", "names..."], "flags": ["--yes"] },
            }
        },
        "snapshot": {
            "about": "fixtures 快照差异/同步（模板库 + 基座；阶段 3.4）",
            "subcommands": {
                "layouts": { "flags": ["--source <path>", "--dest <dir>", "--sync"] },
                "xime": { "flags": ["--source <path>", "--dest <dir>", "--sync"] },
            }
        },
        "exit_codes": {
            "0": "成功",
            "1": "校验/操作失败",
            "2": "用法错误",
            "3": "未找到",
            "4": "版本不兼容（--strict）",
        },
        "envelope": {
            "schemaVersion": SCHEMA_VERSION,
            "fields": ["schemaVersion", "ok", "data", "error{code,message,path,hint}"],
        }
    })
}
