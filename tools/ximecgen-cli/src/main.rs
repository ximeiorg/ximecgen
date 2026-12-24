//! ximecgen CLI（计划 §3.4 tools / TODO 阶段 3.4）。
//!
//! - `validate <file>`：解析 + 校验，输出错误/警告（阶段 1 接版本兼容级别）。
//! - `export <in> -o <out>`：YAML 规范化导出（不保留注释）。
//! - `fields`：输出字段描述符表（与 Android/Web 表单同源）。
//! - `scene <file>`：合并 + 布局 → KeyboardScene JSON/哈希（阶段 2 接入）。
//! - `snapshot`：PNG 黄金快照（阶段 2.4 接入 xime-keyboard-render）。

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use xime_config_core::{ops, parser, validator};

#[derive(Parser)]
#[command(name = "ximecgen", about = "Xime 配置生成器开发工具")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// 解析并校验配置文件
    Validate {
        /// xime.custom.yaml 路径
        path: String,
    },
    /// 规范化导出 YAML（不保留注释）
    Export {
        /// 输入文件
        input: String,
        /// 输出文件（缺省打印到 stdout）
        #[arg(short, long)]
        output: Option<String>,
    },
    /// 输出字段描述符表（TSV：section / path / label / type / default）
    Fields,
    /// 应用 JSON Pointer ops（调试文档编辑）
    ApplyOps {
        /// 配置文件路径
        path: String,
        /// ops JSON（或 @file）
        ops: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli.command) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<ExitCode, String> {
    match command {
        Command::Validate { path } => {
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
            let value = parser::yaml_to_value(&text).map_err(|e| format!("{path}: {e}"))?;
            let result = validator::validate(&value);
            println!("{path}: {}", if result.valid { "OK" } else { "INVALID" });
            for err in &result.errors {
                println!("  [{}] {} — {}", err.severity, err.path, err.message);
            }
            for w in &result.warnings {
                println!("  [warn] {w}");
            }
            Ok(if result.valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        Command::Export { input, output } => {
            let text = std::fs::read_to_string(&input).map_err(|e| format!("{input}: {e}"))?;
            let json = parser::yaml_to_json(&text).map_err(|e| format!("{input}: {e}"))?;
            let yaml = parser::json_to_yaml(&json).map_err(|e| format!("{input}: {e}"))?;
            match output {
                Some(out) => {
                    std::fs::write(&out, &yaml).map_err(|e| format!("{out}: {e}"))?;
                    println!("{input} → {out}");
                    Ok(ExitCode::SUCCESS)
                }
                None => {
                    print!("{yaml}");
                    Ok(ExitCode::SUCCESS)
                }
            }
        }
        Command::Fields => {
            println!("section\tpath\tlabel\ttype\tdefault");
            for f in parser::get_field_descriptors() {
                println!(
                    "{}\t{}\t{}\t{}\t{}",
                    f.section, f.path, f.label, f.field_type, f.default
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::ApplyOps { path, ops } => {
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
            let mut value = parser::yaml_to_value(&text).map_err(|e| format!("{path}: {e}"))?;
            let ops_json = if let Some(file) = ops.strip_prefix('@') {
                std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?
            } else {
                ops.clone()
            };
            let ops = ops::parse_ops(&ops_json)?;
            ops::apply_ops(&mut value, &ops)?;
            print!(
                "{}",
                parser::value_to_yaml(&value).map_err(|e| format!("{path}: {e}"))?
            );
            Ok(ExitCode::SUCCESS)
        }
    }
}
