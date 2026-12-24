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
    /// 生成 shell 补全脚本（bash/zsh/fish）
    Completions {
        /// 目标 shell
        shell: String,
    },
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
  bundle   <dir> --out <dir|.xly>                 多工程捆绑（各 <id>.xly + manifest）
  tools    help / commands / schema-version       自描述
           completions bash|zsh|fish              shell 补全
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
        ToolsCommand::Completions { shell } => {
            let script = completion_script(&shell)?;
            Ok(Output {
                data: json!({ "shell": shell, "script": script }),
                text: script,
            })
        }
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
                "format": { "args": ["dir?"] },
                "save": { "args": ["dir?"] },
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
                "schema": { "flags": ["--target <v>", "--section <s>", "--format json|tsv"] },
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
                "completions": { "args": ["bash|zsh|fish"] },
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
        "bundle": {
            "about": "多工程捆绑（目录→各 <id>.xly + manifest；文件→单 zip）",
            "args": ["dir"],
            "flags": ["-o <out>", "--force"]
        },
        "preview": {
            "about": "预览（配置 → SceneIR/PNG/命中图；阶段 2.4）",
            "subcommands": {
                "scene": { "args": ["target"], "flags": ["-o <out>", "--base <v>", "--width <dp>", "--height <dp>", "--scale <n>", "--dark light|dark|follow-system", "--device phone-portrait|phone-landscape|tablet|floating", "--section <id>", "--candidates <a,b>", "--scheme <name>", "--language <name>", "--ascii", "--shift off|single|caps", "--safe-area <t,r,b,l>", "--font <path>", "--backdrop none|warm|cool|night", "--meta"] },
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

/// 静态补全脚本（命令树与 selfdesc commands 同源维护）。
fn completion_script(shell: &str) -> Result<String, CliError> {
    const TOP: &str =
        "project doc version tools export import bundle preview template resource snapshot";
    const SUBS: &[(&str, &str)] = &[
        (
            "project",
            "init import info set-version format save reset-template",
        ),
        (
            "doc",
            "get set remove apply resolve validate compat diff describe schema actions",
        ),
        ("version", "list show features matrix"),
        ("tools", "help commands schema-version completions"),
        ("bundle", ""),
        ("preview", "scene render hitmap"),
        ("template", "list show use save-as sync"),
        ("resource", "list add remove"),
        ("snapshot", "layouts xime"),
    ];
    let script = match shell {
        "bash" => {
            let mut cases = String::new();
            for (cmd, subs) in SUBS {
                cases.push_str(&format!(
                    "    {cmd}) COMPREPLY=( $(compgen -W '{subs}' -- \"${{cur}}\") ) ;;\n"
                ));
            }
            format!(
                "_xcg() {{\n  local cur=\"${{COMP_WORDS[COMP_CWORD]}}\"\n  local prev=\"${{COMP_WORDS[COMP_CWORD-1]}}\"\n  case \"$prev\" in\n{cases}    *) COMPREPLY=( $(compgen -W \"{TOP} --json --help\" -- \"${{cur}}\") ) ;;\n  esac\n}}\ncomplete -F _xcg xcg\n"
            )
        }
        "zsh" => {
            let mut cases = String::new();
            for (cmd, subs) in SUBS {
                cases.push_str(&format!("    {cmd}) _values '{cmd}子命令' {subs} ;;\n"));
            }
            format!(
                "#compdef xcg\n_xcg() {{\n  local -a commands\n  commands=({TOP})\n  case \"$words[2]\" in\n{cases}    *) _describe 'command' commands ;;\n  esac\n}}\ncompdef _xcg xcg\n"
            )
        }
        "fish" => {
            let mut out = format!("complete -c xcg -n '__fish_use_subcommand' -a '{TOP}'\n");
            for (cmd, subs) in SUBS {
                out.push_str(&format!(
                    "complete -c xcg -n '__fish_seen_subcommand_from {cmd}' -a '{subs}'\n"
                ));
            }
            out
        }
        other => {
            return Err(CliError::new(
                "usage",
                format!("不支持的 shell: {other}（可选 bash/zsh/fish）"),
            ));
        }
    };
    Ok(script)
}
