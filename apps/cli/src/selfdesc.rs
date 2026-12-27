//! `tools` 子命令：help / commands / schema-version / completions / parity /
//! info / shortcuts（AI 自描述，cli-spec §1/§2）。

use clap::Subcommand;
use serde_json::json;
use xime_versions::Catalog;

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
    /// GUI 操作 ↔ CLI 命令映射清单（parity plan §2/§4）
    Parity,
    /// 运行环境/能力信息（版本/平台/状态目录/版本目录规模）
    Info,
    /// 桌面菜单快捷键 ↔ CLI 命令映射（menu.rs 同源）
    Shortcuts,
}

pub fn run(command: ToolsCommand) -> Result<Output, CliError> {
    match command {
        ToolsCommand::Help => {
            let text = r#"xcg — Xime 配置生成器 CLI

命令树：
  project  init / import / info / set-version     工程管理
           save / format / save-as / rename
           duplicate / delete / reset-template
  yaml     get / set / remove / apply / replace   YAML 文档操作（--key 键路径）
           format / resolve / validate / compat
           diff / describe / schema / actions
  settings get / set / reset                      共享设置（与桌面同源）
  version  list / show / features / matrix        版本目录
           compare
  device   scan / push                            设备推送（Xime 无线导入）
  preview  scene / render / hitmap / interact     预览（PNG/命中图/交互回放）
  template list / show / use / save-as / sync     模板库（内置+本地+远端）
  resource list / add / replace / remove          资源管理（引用校验）
  snapshot layouts / xime [--sync]                fixtures 快照差异/同步
  export   <in> [-o out] [--format yaml|xly]      导出（规范化/xly；--prune）
  import   <file> [dir] [--target <v>]            导入 .yaml/.xly 工程
  bundle   <dir> --out <dir|.xly>                 多工程捆绑（各 <id>.xly + manifest）
  tools    help / commands / schema-version       自描述
           completions bash|zsh|fish
           parity / info / shortcuts

全局：--json（信封 ximecgen.cli/1）
`-` 表示 stdin/stdout；@file 表示文件参数。

退出码：0 成功 / 1 校验或操作失败 / 2 用法错误 / 3 未找到 / 4 版本不兼容（--strict）。

示例：
  xcg project init ./myproj --target 3.7.2
  xcg yaml set ./myproj --pointer /keyboard/qwerty/keys/q/tap --value '"q"'
  xcg yaml resolve ./myproj --tablet --json
  xcg yaml compat ./myproj --target-version 3.5.0 --prune out.yaml
  xcg version features --version 3.7.2 --json
  xcg yaml apply ./myproj --ops - --dry-run < ops.json"#;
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
        ToolsCommand::Parity => {
            let entries = xime_workspace::parity::PARITY;
            let counts = xime_workspace::parity::counts();
            let text = entries
                .iter()
                .map(|e| {
                    if e.cli.is_empty() {
                        format!("[{}] {}", e.status, e.gui)
                    } else {
                        format!("[{}] {}  →  {}", e.status, e.gui, e.cli)
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            Ok(Output {
                data: json!({
                    "entries": entries,
                    "counts": {
                        "done": counts[0].1,
                        "planned": counts[1].1,
                        "ui_only": counts[2].1,
                        "desktop_only": counts[3].1,
                    },
                }),
                text,
            })
        }
        ToolsCommand::Info => {
            let catalog = Catalog::builtin();
            let latest = catalog.latest_version().map(|v| v.version.clone());
            let home = xime_workspace::paths::XimeHome::detect();
            let data = json!({
                "name": "xcg",
                "version": env!("CARGO_PKG_VERSION"),
                "schemaVersion": SCHEMA_VERSION,
                "platform": {
                    "os": std::env::consts::OS,
                    "arch": std::env::consts::ARCH,
                    "family": std::env::consts::FAMILY,
                },
                "home": home.as_ref().map(|h| h.root().display().to_string()),
                "templates": home.as_ref().map(|h| h.templates().display().to_string()),
                "targets": {
                    "latest": latest,
                    "count": catalog.versions_sorted().len(),
                },
                "features": catalog.features.len(),
                "parity": {
                    "entries": xime_workspace::parity::PARITY.len(),
                },
                "exitCodes": {
                    "0": "成功",
                    "1": "校验/操作失败",
                    "2": "用法错误",
                    "3": "未找到",
                    "4": "版本不兼容（--strict）",
                },
                "envelope": {
                    "schemaVersion": SCHEMA_VERSION,
                    "fields": ["schemaVersion", "ok", "data", "error{code,message,path,hint}"],
                },
            });
            let text = format!(
                "xcg {}（{}-{}）· 信封 {} · 版本目录 {} 条（latest {}）· 特性 {} 条\n状态目录：{}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH,
                SCHEMA_VERSION,
                catalog.versions_sorted().len(),
                latest.as_deref().unwrap_or("?"),
                catalog.features.len(),
                home.as_ref()
                    .map(|h| h.root().display().to_string())
                    .unwrap_or_else(|| "(未检测)".into()),
            );
            Ok(Output { data, text })
        }
        ToolsCommand::Shortcuts => {
            let entries = xime_workspace::parity::SHORTCUTS;
            let text = entries
                .iter()
                .map(|e| {
                    if e.cli.is_empty() {
                        format!("{:<8} {:<12} {}", e.display, e.action, "（桌面）")
                    } else {
                        format!("{:<8} {:<12} {}", e.display, e.action, e.cli)
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            Ok(Output {
                data: json!({ "shortcuts": entries }),
                text,
            })
        }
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
                "save-as": { "args": ["from", "to"] },
                "rename": { "args": ["dir"], "flags": ["--name <name>"] },
                "duplicate": { "args": ["from", "to"] },
                "delete": { "args": ["dir"], "flags": ["--yes"] },
            }
        },
        "yaml": {
            "about": "YAML 文档操作（--key 键路径与 --pointer 互斥）",
            "subcommands": {
                "get": { "args": ["target"], "flags": ["--key <k>", "--pointer <p>", "--format yaml|json"] },
                "set": { "args": ["target"], "flags": ["--key <k>", "--pointer <p>", "--value <v|@file|->", "--type auto|json|yaml", "-o <out>", "--atomic", "--dry-run", "--expect-sha256 <sha>"] },
                "remove": { "args": ["target"], "flags": ["--key <k>", "--pointer <p>", "-o <out>", "--atomic", "--dry-run", "--expect-sha256 <sha>"] },
                "apply": { "args": ["target"], "flags": ["--ops <file|@file|->", "-o <out>", "--atomic", "--dry-run", "--expect-sha256 <sha>"] },
                "replace": { "args": ["target"], "flags": ["--file <f|@file|->", "-o <out>", "--atomic", "--dry-run", "--expect-sha256 <sha>"] },
                "format": { "args": ["target"] },
                "resolve": { "args": ["target"], "flags": ["--base <v>", "--tablet", "--format json|yaml"] },
                "validate": { "args": ["target"], "flags": ["--strict"] },
                "compat": { "args": ["target"], "flags": ["--target-version <v>", "--prune <out>", "--atomic", "--strict"] },
                "diff": { "args": ["a", "b"] },
                "describe": { "args": ["target", "pointer"] },
                "schema": { "flags": ["--target <v>", "--section <s>", "--format json|tsv"] },
                "actions": {},
            }
        },
        "settings": {
            "about": "共享设置（$XIMECGEN_HOME/settings.json，与桌面同源）",
            "subcommands": {
                "get": { "args": ["key?"] },
                "set": { "flags": ["--appearance light|dark|system", "--font-size <px>", "--mono-font-size <px>", "--ui-font <f>", "--default-device phone-portrait|phone-landscape|tablet", "--template-source <url|path>"] },
                "reset": { "args": ["keys..."] },
            }
        },
        "version": {
            "about": "版本目录",
            "subcommands": {
                "list": { "flags": ["--with-base"] },
                "show": { "args": ["version?"] },
                "features": { "flags": ["--version <v>", "--ids-only"] },
                "matrix": { "flags": ["--features <id>...", "--query <q>", "--category <c>"] },
                "compare": { "args": ["a", "b"] },
            }
        },
        "device": {
            "about": "设备推送（Xime 无线导入：LAN 发现 + multipart 上传 + 二维码配对）",
            "subcommands": {
                "scan": { "flags": ["--host <ip>", "--timeout <ms>", "--read-timeout <ms>"] },
                "push": { "args": ["input"], "flags": ["--address <addr>", "--qr <image>", "--format xly|yaml", "--dry-run"] },
                "pair": { "args": ["image"], "flags": [] },
            }
        },
        "tools": {
            "about": "自描述",
            "subcommands": {
                "help": {},
                "commands": {},
                "schema-version": {},
                "completions": { "args": ["bash|zsh|fish"] },
                "parity": {},
                "info": {},
                "shortcuts": {},
            }
        },
        "export": {
            "about": "导出（yaml 规范化 / xly 布局包）",
            "args": ["input"],
            "flags": ["-o <out>", "--atomic", "--format yaml|xly", "--force", "--prune", "--apply-app-version", "--target <v>"]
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
            "about": "预览（配置 → SceneIR/PNG/命中图/交互回放）",
            "subcommands": {
                "scene": { "args": ["target"], "flags": ["-o <out>", "--base <v>", "--width <dp>", "--height <dp>", "--scale <n>", "--dark light|dark|follow-system", "--device phone-portrait|phone-landscape|tablet|floating", "--section <id>", "--candidates <a,b>", "--scheme <name>", "--language <name>", "--ascii", "--shift off|single|caps", "--safe-area <t,r,b,l>", "--font <path>", "--backdrop none|warm|cool|night", "--meta"] },
                "render": { "args": ["target"], "flags": ["同 scene", "-o <png>", "--meta"] },
                "hitmap": { "args": ["target"], "flags": ["同 scene", "-o <png>", "--meta"] },
                "interact": { "args": ["target"], "flags": ["--events <file|->", "--out-dir <dir>", "--base <v>", "--device <d>", "--section <id>", "--dark <d>", "--width <dp>", "--height <dp>", "--scale <n>", "--font <path>"] },
            }
        },
        "template": {
            "about": "模板库（内置快照 + 本地 store + 远端索引）",
            "subcommands": {
                "list": { "flags": ["--target <v>", "--query <q>"] },
                "show": { "args": ["id"], "flags": ["--target <v>"] },
                "use": { "args": ["id?", "dir?"], "flags": ["--target <v>", "--no-clobber", "--all"] },
                "save-as": { "args": ["id", "dir"], "flags": ["--title", "--description"] },
                "sync": { "flags": ["--index <url|path>", "--target <v>", "--offline", "--refresh", "--download <id>", "--dir <path>", "--force"] },
            }
        },
        "resource": {
            "about": "资源管理（白名单目录 + 引用校验）",
            "subcommands": {
                "list": { "args": ["dir?"] },
                "add": { "args": ["dir", "sources..."], "flags": ["--as sounds|themes|fonts", "--overwrite", "--dry-run"] },
                "replace": { "args": ["dir", "target", "source"], "flags": ["--dry-run", "--yes"] },
                "remove": { "args": ["dir", "names..."], "flags": ["--yes"] },
            }
        },
        "snapshot": {
            "about": "fixtures 快照差异/同步（模板库 + 基座）",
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
    const TOP: &str = "project yaml settings version device tools export import bundle preview template resource snapshot";
    const SUBS: &[(&str, &str)] = &[
        (
            "project",
            "init import info set-version format save reset-template save-as rename duplicate delete",
        ),
        (
            "yaml",
            "get set remove apply replace format resolve validate compat diff describe schema actions",
        ),
        ("settings", "get set reset"),
        ("version", "list show features matrix compare"),
        ("device", "scan push pair"),
        ("tools", "help commands schema-version completions parity info shortcuts"),
        ("bundle", ""),
        ("preview", "scene render hitmap interact"),
        ("template", "list show use save-as sync"),
        ("resource", "list add replace remove"),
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
