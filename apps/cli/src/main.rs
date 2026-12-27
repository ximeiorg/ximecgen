//! `xcg`（ximecgen CLI，`docs/cli-spec.md`，TODO 阶段 1.3）。
//!
//! 命令树：`project` / `doc` / `version` / `tools` / `export`。
//! 统一 JSON 信封 `{schemaVersion, ok, data, error}`；退出码 0/1/2/3/4。

mod doc_cmds;
mod import_cmds;
mod preview_cmds;
mod project_cmds;
mod resource_cmds;
mod selfdesc;
mod snapshot_cmds;
mod template_cmds;
mod version_cmds;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use serde::Serialize;
use serde_json::{json, Value};
use xime_config_core::parser;

/// CLI 输出信封 schema 版本。
pub const SCHEMA_VERSION: &str = "ximecgen.cli/1";

/// 退出码（cli-spec §1）。
pub const EXIT_OK: u8 = 0;
/// 校验/操作失败。
pub const EXIT_FAIL: u8 = 1;
/// 用法错误（clap 默认）。
pub const EXIT_USAGE: u8 = 2;
/// 未找到。
pub const EXIT_NOT_FOUND: u8 = 3;
/// 版本不兼容（`--strict`）。
pub const EXIT_INCOMPAT: u8 = 4;

/// JSON 输出信封。
#[derive(Serialize)]
pub struct Envelope {
    #[serde(rename = "schemaVersion")]
    pub schema_version: &'static str,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorBody>,
}

/// 错误结构（code/message/path/hint）。
#[derive(Serialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// CLI 错误（携带退出码与定位）。
pub struct CliError {
    pub code: String,
    pub message: String,
    pub path: Option<String>,
    pub hint: Option<String>,
    pub exit: u8,
    /// 失败时仍可携带的结构化结果（如 validate 的 errors 明细；Box 控 Err 体积）。
    pub data: Option<Box<serde_json::Value>>,
}

impl CliError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            path: None,
            hint: None,
            exit: EXIT_FAIL,
            data: None,
        }
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            exit: EXIT_NOT_FOUND,
            ..Self::new("not-found", message)
        }
    }
    pub fn incompatible(message: impl Into<String>) -> Self {
        Self {
            exit: EXIT_INCOMPAT,
            ..Self::new("version-incompatible", message)
        }
    }
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(Box::new(data));
        self
    }
}

impl From<xime_versions::CatalogError> for CliError {
    fn from(e: xime_versions::CatalogError) -> Self {
        CliError::new("version", format!("{e}"))
    }
}

/// 命令输出：JSON data + 人类可读文本。
pub struct Output {
    pub data: Value,
    pub text: String,
}

impl Output {
    pub fn json(data: Value) -> Self {
        Self {
            data,
            text: String::new(),
        }
    }
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            data: Value::Null,
        }
    }
}

// ── 输入/输出辅助 ──

/// 读取 `-`（stdin）或文件。
pub fn read_source(arg: &str) -> Result<String, CliError> {
    if arg == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| CliError::new("io", format!("stdin: {e}")))?;
        return Ok(buf);
    }
    if let Some(file) = arg.strip_prefix('@') {
        return std::fs::read_to_string(file)
            .map_err(|e| CliError::new("io", format!("{file}: {e}")));
    }
    std::fs::read_to_string(arg).map_err(|e| {
        let exists = Path::new(arg).exists();
        if exists {
            CliError::new("io", format!("{arg}: {e}"))
        } else {
            CliError::not_found(format!("{arg}: {e}"))
        }
    })
}

/// 读取 `-`（stdin）或文件（字节，`.xly` 导入用）。
pub fn read_bytes(arg: &str) -> Result<Vec<u8>, CliError> {
    if arg == "-" {
        let mut buf = Vec::new();
        std::io::stdin()
            .read_to_end(&mut buf)
            .map_err(|e| CliError::new("io", format!("stdin: {e}")))?;
        return Ok(buf);
    }
    if let Some(file) = arg.strip_prefix('@') {
        return std::fs::read(file).map_err(|e| CliError::new("io", format!("{file}: {e}")));
    }
    std::fs::read(arg).map_err(|e| {
        let exists = Path::new(arg).exists();
        if exists {
            CliError::new("io", format!("{arg}: {e}"))
        } else {
            CliError::not_found(format!("{arg}: {e}"))
        }
    })
}

/// 写出二进制（`-` = stdout；`--atomic` 临时文件 + rename）。
pub fn write_output_bytes(arg: Option<&str>, bytes: &[u8], atomic: bool) -> Result<(), CliError> {
    match arg {
        None | Some("-") => {
            use std::io::Write as _;
            std::io::stdout()
                .write_all(bytes)
                .map_err(|e| CliError::new("io", format!("stdout: {e}")))?;
            Ok(())
        }
        Some(path) => {
            if atomic {
                let tmp = PathBuf::from(path).with_extension("tmp-write");
                std::fs::write(&tmp, bytes)
                    .map_err(|e| CliError::new("io", format!("{}: {e}", tmp.display())))?;
                std::fs::rename(&tmp, path).map_err(|e| CliError::new("io", format!("{path}: {e}")))
            } else {
                std::fs::write(path, bytes).map_err(|e| CliError::new("io", format!("{path}: {e}")))
            }
        }
    }
}

/// 写出（`-` = stdout；`--atomic` 临时文件 + rename）。
pub fn write_output(arg: Option<&str>, text: &str, atomic: bool) -> Result<(), CliError> {
    match arg {
        None | Some("-") => {
            print!("{text}");
            Ok(())
        }
        Some(path) => {
            if atomic {
                let tmp = PathBuf::from(path).with_extension("tmp-write");
                std::fs::write(&tmp, text)
                    .map_err(|e| CliError::new("io", format!("{}: {e}", tmp.display())))?;
                std::fs::rename(&tmp, path).map_err(|e| CliError::new("io", format!("{path}: {e}")))
            } else {
                std::fs::write(path, text).map_err(|e| CliError::new("io", format!("{path}: {e}")))
            }
        }
    }
}

/// 值 → YAML/JSON 文本。
pub fn value_text(value: &Value, format: &str) -> Result<String, CliError> {
    match format {
        "json" => serde_json::to_string_pretty(value)
            .map_err(|e| CliError::new("io", format!("JSON 序列化: {e}"))),
        _ => parser::value_to_yaml(value).map_err(|e| CliError::new("io", format!("{e}"))),
    }
}

/// 解析 --value：JSON 优先，回退 YAML 标量。
pub fn parse_value_arg(raw: &str, kind: &str) -> Result<Value, CliError> {
    match kind {
        "yaml" => {
            parser::yaml_to_value(raw).map_err(|e| CliError::new("bad-value", format!("{e}")))
        }
        "json" => serde_json::from_str(raw)
            .map_err(|e| CliError::new("bad-value", format!("ops 不是合法 JSON: {e}"))),
        _ => serde_json::from_str(raw)
            .or_else(|_| parser::yaml_to_value(raw))
            .map_err(|e| CliError::new("bad-value", format!("值解析失败: {e}"))),
    }
}

// ── 命令树 ──

#[derive(Parser)]
#[command(name = "xcg", about = "Xime 配置生成器 CLI", version)]
struct Cli {
    /// JSON 信封输出（ximecgen.cli/1）
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// 工程管理（init/import/info/set-version）
    Project {
        #[command(subcommand)]
        command: project_cmds::ProjectCommand,
    },
    /// 文档操作（get/set/remove/apply/resolve/validate/compat/diff/describe/schema/actions）
    Doc {
        #[command(subcommand)]
        command: doc_cmds::DocCommand,
    },
    /// 版本目录（list/show/features/matrix）
    Version {
        #[command(subcommand)]
        command: version_cmds::VersionCommand,
    },
    /// 自描述（help/commands/schema-version）
    Tools {
        #[command(subcommand)]
        command: selfdesc::ToolsCommand,
    },
    /// 导出（yaml 规范化 / xly 布局包）
    Export {
        /// 输入（工程目录或 yaml 文件；或 `-` stdin）
        input: String,
        /// 输出文件（yaml 缺省 stdout；xly 必填）
        #[arg(short, long)]
        output: Option<String>,
        /// 原子写
        #[arg(long)]
        atomic: bool,
        /// 导出格式：yaml（规范化单文件）/ xly（根级 custom + 白名单资源）
        #[arg(long, default_value = "yaml")]
        format: String,
        /// 工程含自定义资源仍导出单文件 yaml（默认拒绝并提示 .xly）
        #[arg(long)]
        force: bool,
    },
    /// 预览（scene/render/hitmap：配置 → SceneIR/PNG/命中图）
    Preview {
        #[command(subcommand)]
        command: Box<preview_cmds::PreviewCommand>,
    },
    /// 导入 .yaml / .xly 为工程
    Import {
        /// 输入文件（.yaml / .xly / .zip；或 `-` stdin 仅 yaml）
        file: String,
        /// 工程目录（缺省当前目录）
        #[arg(default_value = ".")]
        dir: String,
        /// 目标版本（缺省目录 latest）
        #[arg(long)]
        target: Option<String>,
        /// 已有工程/custom 时覆盖导入
        #[arg(long)]
        force: bool,
    },
    /// 资源管理（list/add/remove：白名单资源 + 引用校验）
    Resource {
        #[command(subcommand)]
        command: resource_cmds::ResourceCommand,
    },
    /// 模板库（list/show/use/save-as/sync：内置快照 + 本地 + 远端）
    Template {
        #[command(subcommand)]
        command: template_cmds::TemplateCommand,
    },
    /// fixtures 快照差异/同步（模板库 + 基座）
    Snapshot {
        #[command(subcommand)]
        command: snapshot_cmds::SnapshotCommand,
    },
    /// 多工程捆绑（单工程目录或工程集合 → 目录（各 <id>.xly + manifest）或 .xly/.zip）
    Bundle {
        /// 工程目录或包含多个工程的目录
        dir: String,
        /// 输出：目录（写 <id>.xly + manifest.json）或文件 .xly/.zip
        #[arg(short, long)]
        out: String,
        /// 覆盖已存在的输出文件
        #[arg(long)]
        force: bool,
    },
}

/// 多工程捆绑：目录 → 各 `<id>.xly` + manifest.json；文件 → 单 zip（manifest.json + `<id>/...`）。
fn bundle_cmd(dir: String, out: String, force: bool) -> Result<Output, CliError> {
    let base = Path::new(&dir);
    let mut projects: Vec<String> = Vec::new();
    if base.join(".ximecgen/project.toml").is_file() {
        projects.push(dir.clone());
    } else if base.is_dir() {
        let mut entries: Vec<_> = std::fs::read_dir(base)
            .map_err(|e| CliError::new("io", format!("{dir}: {e}")))?
            .filter_map(|e| e.ok())
            .filter(|e| e.path().join(".ximecgen/project.toml").is_file())
            .map(|e| e.path().to_string_lossy().to_string())
            .collect();
        entries.sort();
        projects = entries;
    }
    if projects.is_empty() {
        return Err(CliError::not_found(format!(
            "{dir} 下没有工程（.ximecgen/project.toml）"
        )));
    }
    let mut manifest_items = Vec::new();
    let mut packed: Vec<xime_layouts::xly::BundleProject> = Vec::new();
    for pdir in &projects {
        let project = project_cmds::load_project(pdir)?;
        let value = project.custom_value()?;
        let yaml = parser::value_to_yaml(&value)
            .map_err(|e| CliError::new("parse", format!("{e}")))?
            .into_bytes();
        let assets = collect_project_assets(Path::new(pdir))?;
        let id = Path::new(pdir)
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_else(|| "project".into());
        let asset_paths: Vec<String> = assets.iter().map(|(rel, _)| rel.clone()).collect();
        manifest_items.push(json!({
            "id": id,
            "target": project.meta.target,
            "assets": asset_paths,
        }));
        packed.push((id, yaml, assets));
    }
    let manifest = serde_json::to_string_pretty(&json!({
        "schemaVersion": "ximecgen.bundle/1",
        "projects": manifest_items,
    }))
    .unwrap_or_default()
    .into_bytes();

    let out_path = Path::new(&out);
    let is_zip = out_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("xly") || e.eq_ignore_ascii_case("zip"));
    if is_zip {
        if out_path.exists() && !force {
            return Err(CliError::new(
                "exists",
                format!("{out} 已存在（--force 覆盖）"),
            ));
        }
        let bytes = xime_layouts::export_bundle(&manifest, &packed)
            .map_err(|e| CliError::new("bundle", e))?;
        std::fs::write(out_path, bytes).map_err(|e| CliError::new("io", format!("{out}: {e}")))?;
        Ok(Output {
            data: json!({
                "format": "zip",
                "out": out,
                "projects": packed.iter().map(|(id, _, a)| json!({ "id": id, "assets": a.len() })).collect::<Vec<_>>(),
            }),
            text: format!("{dir} → {out}（捆绑 {} 个工程）", packed.len()),
        })
    } else {
        std::fs::create_dir_all(out_path)
            .map_err(|e| CliError::new("io", format!("{out}: {e}")))?;
        for (id, yaml, assets) in &packed {
            let refs: Vec<(&str, &[u8])> = assets
                .iter()
                .map(|(r, d)| (r.as_str(), d.as_slice()))
                .collect();
            let xly =
                xime_layouts::export_xly(yaml, &refs).map_err(|e| CliError::new("bundle", e))?;
            std::fs::write(out_path.join(format!("{id}.xly")), xly)
                .map_err(|e| CliError::new("io", format!("{out}/{id}.xly: {e}")))?;
        }
        std::fs::write(out_path.join("manifest.json"), &manifest)
            .map_err(|e| CliError::new("io", format!("{out}/manifest.json: {e}")))?;
        Ok(Output {
            data: json!({
                "format": "dir",
                "out": out,
                "projects": packed.iter().map(|(id, _, a)| json!({ "id": id, "assets": a.len() })).collect::<Vec<_>>(),
            }),
            text: format!(
                "{dir} → {out}（{} 个工程各自 .xly + manifest.json）",
                packed.len()
            ),
        })
    }
}

/// 导出：yaml 规范化（不保留注释）/ xly 布局包（根级 custom + 白名单资源）。
fn export_cmd(
    input: String,
    output: Option<String>,
    atomic: bool,
    format: &str,
    force: bool,
) -> Result<Output, CliError> {
    // 工程 or 文件
    let base = Path::new(&input);
    let (custom_path, project_assets): (Option<std::path::PathBuf>, Vec<(String, Vec<u8>)>) =
        if base.is_dir() {
            let project = project_cmds::load_project(&input)?;
            (
                Some(project.custom_path.clone()),
                collect_project_assets(base)?,
            )
        } else {
            (None, Vec::new())
        };

    // custom 文本（工程 custom 或输入文件；xly 导入/导出走 read_bytes 嗅探）
    let text = match &custom_path {
        Some(p) => std::fs::read_to_string(p)
            .map_err(|e| CliError::new("io", format!("{}: {e}", p.display())))?,
        None => {
            let raw = read_bytes(&input)?;
            String::from_utf8(raw)
                .map_err(|e| CliError::new("parse", format!("{input}: 非 UTF-8 文本: {e}")))?
        }
    };

    match format {
        "xly" => {
            let out = output
                .as_deref()
                .filter(|o| *o != "-")
                .ok_or_else(|| CliError::new("usage", "xly 导出需要 -o 输出文件（二进制）"))?;
            // 导出规范化（不保留注释，计划 §3.3.2/§3.3.4）
            let value =
                parser::yaml_to_value(&text).map_err(|e| CliError::new("parse", format!("{e}")))?;
            let normalized = parser::value_to_yaml(&value)
                .map_err(|e| CliError::new("parse", format!("{e}")))?;
            let assets: Vec<(&str, &[u8])> = project_assets
                .iter()
                .map(|(rel, data)| (rel.as_str(), data.as_slice()))
                .collect();
            let xly = xime_layouts::export_xly(normalized.as_bytes(), &assets)
                .map_err(|e| CliError::new("xly", e))?;
            write_output_bytes(Some(out), &xly, atomic)?;
            Ok(Output {
                data: json!({
                    "format": "xly",
                    "output": out,
                    "assets": assets.len(),
                }),
                text: format!("{input} → {out}（xly，资源 {}）", assets.len()),
            })
        }
        _ => {
            // yaml 规范化（不保留注释）；含自定义资源的工程 → 提示 .xly
            if !project_assets.is_empty() && !force {
                return Err(CliError::new(
                    "needs-xly",
                    format!(
                        "工程含 {} 个自定义资源，单文件导出会丢失",
                        project_assets.len()
                    ),
                )
                .with_hint("--format xly 导出布局包（或 --force 仍导出单文件）"));
            }
            // 规范化（不保留注释）
            let value =
                parser::yaml_to_value(&text).map_err(|e| CliError::new("parse", format!("{e}")))?;
            let yaml = parser::value_to_yaml(&value)
                .map_err(|e| CliError::new("parse", format!("{e}")))?;
            write_output(output.as_deref(), &yaml, atomic)?;
            Ok(match output {
                Some(out) if out != "-" => Output::text(format!("{input} → {out}")),
                _ => Output::json(serde_json::json!({ "ok": true })),
            })
        }
    }
}

/// 工程白名单资源收集（`sounds/ themes/ fonts/` 递归；相对工程目录）。
fn collect_project_assets(root: &Path) -> Result<Vec<(String, Vec<u8>)>, CliError> {
    let mut out = Vec::new();
    for dir in ["sounds", "themes", "fonts"] {
        let base = root.join(dir);
        if base.is_dir() {
            collect_dir_files(&base, root, &mut out)?;
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn collect_dir_files(
    dir: &Path,
    root: &Path,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), CliError> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| CliError::new("io", format!("{}: {e}", dir.display())))?;
    for entry in entries {
        let entry = entry.map_err(|e| CliError::new("io", format!("{e}")))?;
        let path = entry.path();
        if path.is_dir() {
            collect_dir_files(&path, root, out)?;
        } else {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| CliError::new("io", format!("{e}")))?
                .to_string_lossy()
                .replace('\\', "/");
            let data = std::fs::read(&path)
                .map_err(|e| CliError::new("io", format!("{}: {e}", path.display())))?;
            out.push((rel, data));
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;
    let result: Result<Output, CliError> = match cli.command {
        Command::Project { command } => project_cmds::run(command),
        Command::Doc { command } => doc_cmds::run(command),
        Command::Version { command } => version_cmds::run(command),
        Command::Tools { command } => selfdesc::run(command),
        Command::Export {
            input,
            output,
            atomic,
            format,
            force,
        } => export_cmd(input, output, atomic, &format, force),
        Command::Preview { command } => preview_cmds::run(*command, json),
        Command::Import {
            file,
            dir,
            target,
            force,
        } => import_cmds::run(import_cmds::ImportArgs {
            file,
            dir,
            target,
            force,
        }),
        Command::Resource { command } => resource_cmds::run(command),
        Command::Template { command } => template_cmds::run(command),
        Command::Snapshot { command } => snapshot_cmds::run(command),
        Command::Bundle { dir, out, force } => bundle_cmd(dir, out, force),
    };
    match result {
        Ok(out) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&Envelope {
                        schema_version: SCHEMA_VERSION,
                        ok: true,
                        data: Some(out.data),
                        error: None,
                    })
                    .unwrap_or_default()
                );
            } else if !out.text.is_empty() {
                println!("{}", out.text);
            }
            ExitCode::from(EXIT_OK)
        }
        Err(err) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&Envelope {
                        schema_version: SCHEMA_VERSION,
                        ok: false,
                        data: err.data.as_deref().cloned(),
                        error: Some(ErrorBody {
                            code: err.code.clone(),
                            message: err.message.clone(),
                            path: err.path.clone(),
                            hint: err.hint.clone(),
                        }),
                    })
                    .unwrap_or_default()
                );
            } else {
                eprintln!("error[{}]: {}", err.code, err.message);
                if let Some(d) = err.data.as_deref() {
                    if let Some(errors) = d.get("errors").and_then(Value::as_array) {
                        for e in errors {
                            let path = e.get("path").and_then(Value::as_str).unwrap_or("");
                            let msg = e.get("message").and_then(Value::as_str).unwrap_or("");
                            eprintln!("  {}  {}", path, msg);
                        }
                    }
                    if let Some(warnings) = d.get("warnings").and_then(Value::as_array) {
                        for w in warnings {
                            if let Some(w) = w.as_str() {
                                eprintln!("  warn: {w}");
                            }
                        }
                    }
                }
                if let Some(hint) = &err.hint {
                    eprintln!("hint: {hint}");
                }
            }
            ExitCode::from(err.exit)
        }
    }
}
