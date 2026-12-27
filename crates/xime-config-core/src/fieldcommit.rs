//! 共享字段提交与 dry-run diff（parity plan §3.1「共享字段提交语义」/ §3.4 冻结格式）。
//!
//! 配置值写回的**唯一规范化点**：桌面 formui 表单写回与 CLI `doc set/remove/apply/replace`
//! 都经 [`commit_value`]，保证两端写出的规范化 YAML 一致：
//!
//! - **颜色 hex 落盘**：颜色类键（descriptor Color 类型或叶名含 `color`）的 `0x` 前缀串/
//!   裸 hex/≤24 位整数互转为 `0xFFRRGGBB` 整数（≤6 位补满 alpha，与 [`color::parse_hex_string`]
//!   同口径）；非 hex 字符串（主题记号 `primary` 等、`dynamic_color` 布尔）原样保留；
//! - **数字/布尔收敛**：数字文本 → 正确标量（i64/f64）；布尔文本（`true/1/yes/是`）→ bool；
//!   当前值已是数字、或 Select 选项全为数字（如 `style.dark_mode` 0/1/2——Xime 原生整数）
//!   时，数字形态选项文本按数字落盘；
//! - **平台标量 ↔ 数组**：`metadata.platform` 单元素（去重保序）→ 标量（Xime 原生形态），
//!   多元素 → 数组，空 → 剪枝；
//! - **空值剪枝**：null / 空串（含纯空白）/ 空数组 → 删键（回退基座默认）；
//! - **`dynamic` 方案只读保护**：`/color_schemes/dynamic/…` 下的写入经同一判定报
//!   warning（运行时动态配色，写入可能被覆盖；桌面 formui 与 CLI `doc set` 同源）。
//!
//! 值参数解析 [`parse_commit_value`] 支持 JSON / 任意根 YAML（saphyr，`y`/`n` 保持字符串，
//! 与配置解析同口径），供 `doc set --value` 收标量/列表/映射。
//!
//! [`diff_report`] / [`unified_diff`] 输出 §3.4 冻结的 `--dry-run` 报告
//! （`changes/added/removed/changed` + 上下文 3 行 unified diff），`doc set/remove/apply/replace`
//! 与桌面保存共用。

use crate::color;
use crate::model::{FieldDescriptor, FieldType};
use crate::parser;
use serde_json::{json, Value};

/// 字段提交上下文：JSON Pointer 路径 + descriptor 字段类型/选项。
pub struct FieldCtx<'a> {
    /// JSON Pointer 路径（叶名参与颜色/平台语义推断）。
    pub pointer: &'a str,
    /// descriptor 字段类型（None = 按路径叶名/值形态推断）。
    pub field_type: Option<FieldType>,
    /// Select 选项（全数字选项决定数字落盘，如 `style.dark_mode`）。
    pub options: Option<&'a [String]>,
}

impl<'a> FieldCtx<'a> {
    /// 从描述符构建（`doc set --key` / 表单写回；无描述符传 None = 按路径推断）。
    pub fn from_descriptor(pointer: &'a str, d: Option<&'a FieldDescriptor>) -> Self {
        Self {
            pointer,
            field_type: d.map(|d| d.field_type),
            options: d.and_then(|d| d.options.as_deref()),
        }
    }
}

/// 叶键名（pointer 末段）。
fn leaf_name(pointer: &str) -> &str {
    pointer.rsplit('/').next().unwrap_or("")
}

/// 是否空值（剪枝候选）：null / 空串（含纯空白）/ 空数组。
fn is_empty_value(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Array(a) => a.is_empty(),
        Value::String(s) => s.trim().is_empty(),
        _ => false,
    }
}

/// 提交结果：落盘值（None = 剪枝删键）+ 告警（桌面与 CLI 同一判定上报）。
pub struct CommitOutcome {
    /// 落盘值；None = 剪枝（删键回退基座默认）。
    pub value: Option<Value>,
    /// 告警（如 `dynamic` 方案只读）；空 = 无告警。
    pub warnings: Vec<String>,
}

impl CommitOutcome {
    /// 拆出落盘值（告警丢弃；只关心写不写/写什么的调用方用）。
    pub fn into_value(self) -> Option<Value> {
        self.value
    }
}

/// `dynamic` 方案只读判定：`/color_schemes/dynamic` 本身或其子路径。
fn dynamic_readonly_warning(pointer: &str) -> Option<String> {
    if pointer == "/color_schemes/dynamic" || pointer.starts_with("/color_schemes/dynamic/") {
        Some(
            "配色方案 `dynamic` 为 Xime 运行时动态配色（只读），写入可能在运行时被覆盖".to_string(),
        )
    } else {
        None
    }
}

/// 字段提交：`(old, new)` → 落盘值 / 剪枝（删键回退基座默认）+ 告警。
///
/// 纯函数；`old` 仅参与形态保持判定（数字当前值 → 数字落盘），不参与其他合并。
pub fn commit_value(old: Option<&Value>, new: Value, ctx: &FieldCtx<'_>) -> CommitOutcome {
    let mut warnings = Vec::new();
    if let Some(w) = dynamic_readonly_warning(ctx.pointer) {
        warnings.push(w);
    }
    let mut v = new;
    // 1. 空值剪枝（null/空串/空数组 → 删键）
    if is_empty_value(&v) {
        return CommitOutcome {
            value: None,
            warnings,
        };
    }
    // 2. 平台标量 ↔ 数组归一（单元素标量、多元素去重数组、空剪枝）
    if leaf_name(ctx.pointer) == "platform" {
        match normalize_platform(v) {
            Some(nv) => v = nv,
            None => {
                return CommitOutcome {
                    value: None,
                    warnings,
                }
            }
        }
    }
    // 3. 颜色 hex 落盘（Color 类型或叶名含 color；非 hex 串/布尔原样）
    if matches!(ctx.field_type, Some(FieldType::Color)) || leaf_name(ctx.pointer).contains("color")
    {
        v = normalize_color(v);
    }
    // 4. 数字/布尔收敛（YAML 文本 → 正确标量）
    let numeric_form = matches!(ctx.field_type, Some(FieldType::Number))
        || matches!(old, Some(Value::Number(_)))
        || ctx
            .options
            .is_some_and(|o| !o.is_empty() && o.iter().all(|s| s.parse::<i64>().is_ok()));
    if numeric_form {
        v = coerce_number(v);
    }
    if matches!(ctx.field_type, Some(FieldType::Boolean)) {
        v = coerce_bool(v);
    }
    // 5. 收敛后复查空值（平台归一/收敛可能产空）
    if is_empty_value(&v) {
        return CommitOutcome {
            value: None,
            warnings,
        };
    }
    CommitOutcome {
        value: Some(v),
        warnings,
    }
}

/// 平台归一：数组去重保序（仅字符串成员参与去重）→ 0 项剪枝 / 1 项标量 / 多项数组；
/// 标量去空白。
fn normalize_platform(v: Value) -> Option<Value> {
    match v {
        Value::Array(items) => {
            let mut out: Vec<Value> = Vec::new();
            for item in items {
                if let Value::String(s) = &item {
                    let t = s.trim();
                    if t.is_empty() {
                        continue;
                    }
                    if !out.contains(&Value::String(t.to_string())) {
                        out.push(Value::String(t.to_string()));
                    }
                } else {
                    out.push(item);
                }
            }
            match out.len() {
                0 => None,
                1 => out.into_iter().next(),
                _ => Some(Value::Array(out)),
            }
        }
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(Value::String(t.to_string()))
            }
        }
        other => Some(other),
    }
}

/// 颜色归一：hex 串（`0x` 前缀/裸 hex，≤6 位补满 alpha）→ 整数；≤24 位整数补 alpha；
/// 其余（主题记号/布尔/复合值）原样。
fn normalize_color(v: Value) -> Value {
    match v {
        Value::Number(n) => match n.as_u64() {
            Some(x) if x <= 0xFF_FF_FF => Value::Number((x | 0xFF00_0000).into()),
            _ => Value::Number(n),
        },
        Value::String(s) => color::parse_hex_string(s.trim())
            .map(|x| Value::Number(x.into()))
            .unwrap_or(Value::String(s)),
        other => other,
    }
}

/// 数字文本 → 标量（i64 优先，回退 f64）；非数字串原样。
fn coerce_number(v: Value) -> Value {
    let Value::String(s) = &v else {
        return v;
    };
    let t = s.trim();
    if let Ok(n) = t.parse::<i64>() {
        return Value::Number(n.into());
    }
    if let Some(n) = t.parse::<f64>().ok().and_then(serde_json::Number::from_f64) {
        return Value::Number(n);
    }
    v
}

/// 布尔文本收敛（与表单 `text_value` 同口径：`true/1/yes/是` 为真，其余为假）。
fn coerce_bool(v: Value) -> Value {
    match v {
        Value::String(s) => {
            let t = s.trim().to_lowercase();
            Value::Bool(matches!(t.as_str(), "true" | "1" | "yes" | "是"))
        }
        other => other,
    }
}

/// 值参数解析（`doc set --value`）：`json` = 严格 JSON；`yaml` = 任意根 YAML
/// （saphyr，`strict_booleans`——`y`/`n`/`yes` 保持字符串，与配置解析同口径）；
/// `auto` = JSON 优先、YAML 回退。空白文本 → Null（后续提交按空值剪枝）。
pub fn parse_commit_value(raw: &str, kind: &str) -> Result<Value, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(Value::Null);
    }
    match kind {
        "json" => serde_json::from_str(t).map_err(|e| format!("JSON 解析失败: {e}")),
        "yaml" => yaml_any(t),
        _ => serde_json::from_str(t)
            .or_else(|_| yaml_any(t))
            .map_err(|e| format!("值解析失败: {e}")),
    }
}

/// 任意根 YAML（与 [`crate::parser`] 同解析选项：strict_booleans + 重复键 LastWins）。
fn yaml_any(text: &str) -> Result<Value, String> {
    serde_saphyr::from_str_with_options(
        text,
        serde_saphyr::options! {
            strict_booleans: true,
            duplicate_keys: serde_saphyr::DuplicateKeyPolicy::LastWins,
        },
    )
    .map_err(|e| format!("YAML 解析失败: {e}"))
}

// ── dry-run diff（§3.4 冻结格式） ──

/// 单条变更：叶 JSON Pointer + before/after 规范化 YAML 片段（缺失为 null）。
#[derive(Debug, Clone, PartialEq)]
pub struct DiffChange {
    /// 叶节点 JSON Pointer。
    pub path: String,
    /// 变更前规范化 YAML 片段（新增为 None）。
    pub before: Option<String>,
    /// 变更后规范化 YAML 片段（删除为 None）。
    pub after: Option<String>,
}

/// `--dry-run` 报告（§3.4 冻结：changes/added/removed/changed；text 为附加的
/// unified diff 文本，人类可读输出与 JSON 均可用）。
#[derive(Debug, Clone, PartialEq)]
pub struct DiffReport {
    /// 全部叶级变更（按 path 排序）。
    pub changes: Vec<DiffChange>,
    /// 新增叶数。
    pub added: usize,
    /// 删除叶数。
    pub removed: usize,
    /// 变更叶数。
    pub changed: usize,
    /// 规范化 YAML 的 unified diff（上下文 3 行；无变化为空串）。
    pub text: String,
}

impl DiffReport {
    /// §3.4 冻结 JSON 形态（`data.dryRun`）。
    pub fn to_json(&self) -> Value {
        json!({
            "changes": self.changes.iter().map(|c| json!({
                "path": c.path,
                "before": c.before,
                "after": c.after,
            })).collect::<Vec<_>>(),
            "added": self.added,
            "removed": self.removed,
            "changed": self.changed,
            "text": self.text,
        })
    }
}

/// 叶路径转义（JSON Pointer `~0`/`~1`）。
fn escape_seg(seg: &str) -> String {
    seg.replace('~', "~0").replace('/', "~1")
}

/// 收集全部叶节点（对象/数组递归；空容器不产生叶）。
fn collect_leaves(value: &Value, prefix: &str, out: &mut Vec<(String, Value)>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                collect_leaves(v, &format!("{prefix}/{}", escape_seg(k)), out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                collect_leaves(v, &format!("{prefix}/{i}"), out);
            }
        }
        _ => out.push((prefix.to_string(), value.clone())),
    }
}

/// 叶值 → 规范化 YAML 片段（去尾换行；序列化失败回退 JSON 文本）。
fn fragment(v: &Value) -> String {
    parser::value_to_yaml(v)
        .map(|s| s.trim_end().to_string())
        .unwrap_or_else(|_| v.to_string())
}

/// 两份文档的 dry-run 报告：叶级 added/removed/changed + unified diff 文本。
pub fn diff_report(before: &Value, after: &Value) -> DiffReport {
    let mut lb = Vec::new();
    let mut la = Vec::new();
    collect_leaves(before, "", &mut lb);
    collect_leaves(after, "", &mut la);
    let mb: std::collections::BTreeMap<&str, &Value> =
        lb.iter().map(|(p, v)| (p.as_str(), v)).collect();
    let ma: std::collections::BTreeMap<&str, &Value> =
        la.iter().map(|(p, v)| (p.as_str(), v)).collect();

    let mut changes = Vec::new();
    let (mut added, mut removed, mut changed) = (0usize, 0usize, 0usize);
    for path in mb
        .keys()
        .chain(ma.keys())
        .copied()
        .collect::<std::collections::BTreeSet<_>>()
    {
        match (mb.get(path), ma.get(path)) {
            (None, Some(av)) => {
                added += 1;
                changes.push(DiffChange {
                    path: path.to_string(),
                    before: None,
                    after: Some(fragment(av)),
                });
            }
            (Some(bv), None) => {
                removed += 1;
                changes.push(DiffChange {
                    path: path.to_string(),
                    before: Some(fragment(bv)),
                    after: None,
                });
            }
            (Some(bv), Some(av)) if bv != av => {
                changed += 1;
                changes.push(DiffChange {
                    path: path.to_string(),
                    before: Some(fragment(bv)),
                    after: Some(fragment(av)),
                });
            }
            _ => {}
        }
    }

    let yaml_before = parser::value_to_yaml(before).unwrap_or_default();
    let yaml_after = parser::value_to_yaml(after).unwrap_or_default();
    DiffReport {
        changes,
        added,
        removed,
        changed,
        text: unified_diff(&yaml_before, &yaml_after),
    }
}

/// 规范化 YAML 文本的 unified diff（LCS 行对齐，上下文 3 行；相同 → 空串）。
pub fn unified_diff(before: &str, after: &str) -> String {
    let a: Vec<&str> = before.lines().collect();
    let b: Vec<&str> = after.lines().collect();
    if a == b {
        return String::new();
    }
    let (n, m) = (a.len(), b.len());
    // LCS DP 表（dp[i][j] = a[i..] 与 b[j..] 的 LCS 长度）
    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i][j + 1].max(dp[i + 1][j])
            };
        }
    }
    // 编辑序列（'=' 同 / '-' 删 / '+' 增）
    let mut edits: Vec<(char, &str)> = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if a[i] == b[j] {
            edits.push(('=', a[i]));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            edits.push(('-', a[i]));
            i += 1;
        } else {
            edits.push(('+', b[j]));
            j += 1;
        }
    }
    while i < n {
        edits.push(('-', a[i]));
        i += 1;
    }
    while j < m {
        edits.push(('+', b[j]));
        j += 1;
    }

    // 变更位 ± 3 行上下文成 hunk（重叠合并）
    const CTX: usize = 3;
    let mut hunks: Vec<(usize, usize)> = Vec::new();
    for (k, (c, _)) in edits.iter().enumerate() {
        if *c == '=' {
            continue;
        }
        let s = k.saturating_sub(CTX);
        let e = (k + CTX).min(edits.len() - 1);
        match hunks.last_mut() {
            Some(last) if s <= last.1 + 1 => last.1 = last.1.max(e),
            _ => hunks.push((s, e)),
        }
    }
    if hunks.is_empty() {
        return String::new();
    }

    let mut out = String::from("--- before\n+++ after\n");
    for (s, e) in hunks {
        let a_start = edits[..s].iter().filter(|(c, _)| *c != '+').count();
        let b_start = edits[..s].iter().filter(|(c, _)| *c != '-').count();
        let a_count = edits[s..=e].iter().filter(|(c, _)| *c != '+').count();
        let b_count = edits[s..=e].iter().filter(|(c, _)| *c != '-').count();
        out.push_str(&format!(
            "@@ -{},{} +{},{} @@\n",
            if a_count == 0 { a_start } else { a_start + 1 },
            a_count,
            if b_count == 0 { b_start } else { b_start + 1 },
            b_count,
        ));
        for (c, line) in &edits[s..=e] {
            // 上下文行用空格前缀（标准 unified diff 形态）
            let ch = if *c == '=' { ' ' } else { *c };
            out.push_str(&format!("{ch}{line}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ctx(pointer: &str) -> FieldCtx<'_> {
        FieldCtx {
            pointer,
            field_type: None,
            options: None,
        }
    }

    /// 测试便捷：只取落盘值。
    fn cv(old: Option<&Value>, new: Value, ctx: &FieldCtx<'_>) -> Option<Value> {
        commit_value(old, new, ctx).value
    }

    #[test]
    fn color_hex_forms() {
        // 0x 前缀串 → 整数（6 位补 alpha）
        assert_eq!(
            cv(
                None,
                json!("0x8F73E2"),
                &ctx("/color_schemes/a/primary_color")
            ),
            Some(json!(0xFF8F_73E2u32))
        );
        // 裸 hex 同口径
        assert_eq!(
            cv(
                None,
                json!("8f73e2"),
                &ctx("/color_schemes/a/primary_color")
            ),
            Some(json!(0xFF8F_73E2u32))
        );
        // 8 位原样
        assert_eq!(
            cv(None, json!("0xFF8F73E2"), &ctx("/x/primary_color")),
            Some(json!(0xFF8F_73E2u32))
        );
        // ≤24 位整数补 alpha
        assert_eq!(
            cv(None, json!(0x8F73E2u32), &ctx("/x/primary_color")),
            Some(json!(0xFF8F_73E2u32))
        );
        // 主题记号非 hex → 保留字符串
        assert_eq!(
            cv(None, json!("primary"), &ctx("/x/key_color")),
            Some(json!("primary"))
        );
        // 非颜色键的 hex 串不转换
        assert_eq!(
            cv(None, json!("0x8F73E2"), &ctx("/metadata/note")),
            Some(json!("0x8F73E2"))
        );
        // dynamic_color（叶含 color 但布尔）原样
        assert_eq!(
            cv(None, json!(true), &ctx("/color_schemes/a/dynamic_color")),
            Some(json!(true))
        );
    }

    #[test]
    fn number_and_bool_convergence() {
        let nctx = FieldCtx {
            pointer: "/style/font_size",
            field_type: Some(FieldType::Number),
            options: None,
        };
        assert_eq!(cv(None, json!("15"), &nctx), Some(json!(15)));
        assert_eq!(cv(None, json!("1.5"), &nctx), Some(json!(1.5)));
        assert_eq!(cv(None, json!("abc"), &nctx), Some(json!("abc")));
        // 当前值数字 + 数字文本 → 数字（无 descriptor 也保持形态）
        assert_eq!(
            cv(Some(&json!(3)), json!("7"), &ctx("/style/dark_mode")),
            Some(json!(7))
        );
        // Select 选项全数字 → 数字落盘
        let sctx = FieldCtx {
            pointer: "/style/dark_mode",
            field_type: Some(FieldType::Select),
            options: Some(&["0".to_string(), "1".to_string(), "2".to_string()]),
        };
        assert_eq!(cv(None, json!("2"), &sctx), Some(json!(2)));
        // 非数字选项 → 字符串
        let tctx = FieldCtx {
            pointer: "/style/display",
            field_type: Some(FieldType::Select),
            options: Some(&["key".to_string(), "bubble".to_string()]),
        };
        assert_eq!(cv(None, json!("key"), &tctx), Some(json!("key")));
        // 布尔收敛
        let bctx = FieldCtx {
            pointer: "/keyboard/qwerty/bubbles",
            field_type: Some(FieldType::Boolean),
            options: None,
        };
        for t in ["true", "1", "yes", "是"] {
            assert_eq!(cv(None, json!(t), &bctx), Some(json!(true)), "{t}");
        }
        assert_eq!(cv(None, json!("no"), &bctx), Some(json!(false)));
        assert_eq!(cv(None, json!(true), &bctx), Some(json!(true)));
    }

    #[test]
    fn platform_scalar_array() {
        let p = "/metadata/platform";
        // 标量保留
        assert_eq!(cv(None, json!("android"), &ctx(p)), Some(json!("android")));
        // 单元素数组 → 标量
        assert_eq!(
            cv(None, json!(["android"]), &ctx(p)),
            Some(json!("android"))
        );
        // 多元素去重保序
        assert_eq!(
            cv(None, json!(["android", "harmonyos", "android"]), &ctx(p)),
            Some(json!(["android", "harmonyos"]))
        );
        // 空数组/空串 → 剪枝
        assert_eq!(cv(Some(&json!("android")), json!([]), &ctx(p)), None);
        assert_eq!(cv(None, json!("  "), &ctx(p)), None);
    }

    #[test]
    fn empty_pruning() {
        assert_eq!(cv(Some(&json!(1)), json!(null), &ctx("/a/b")), None);
        assert_eq!(cv(None, json!(""), &ctx("/a/b")), None);
        assert_eq!(cv(None, json!("  "), &ctx("/a/b")), None);
        assert_eq!(cv(None, json!([]), &ctx("/a/b")), None);
        // 非空保留
        assert_eq!(cv(None, json!(0), &ctx("/a/b")), Some(json!(0)));
    }

    #[test]
    fn parse_commit_value_kinds() {
        assert_eq!(
            parse_commit_value("0x8F73E2", "auto").unwrap(),
            json!(0x8F73E2u32)
        );
        assert_eq!(
            parse_commit_value("[android, harmonyos]", "auto").unwrap(),
            json!(["android", "harmonyos"])
        );
        assert_eq!(parse_commit_value("\"q\"", "auto").unwrap(), json!("q"));
        assert_eq!(parse_commit_value("y", "auto").unwrap(), json!("y")); // strict_booleans
        assert_eq!(parse_commit_value("true", "auto").unwrap(), json!(true));
        assert_eq!(parse_commit_value("a: 1", "yaml").unwrap(), json!({"a": 1}));
        assert_eq!(
            parse_commit_value("{\"a\": 1}", "json").unwrap(),
            json!({"a": 1})
        );
        assert_eq!(parse_commit_value("  ", "auto").unwrap(), json!(null));
        assert!(parse_commit_value("a: [", "yaml").is_err());
    }

    #[test]
    fn diff_report_classifies_leaves() {
        let before = json!({"metadata": {"app_name": "X"}, "style": {"dark_mode": 0}});
        let after =
            json!({"metadata": {"app_name": "Y"}, "style": {"dark_mode": 0, "font_size": 15}});
        let r = diff_report(&before, &after);
        assert_eq!(r.added, 1);
        assert_eq!(r.changed, 1);
        assert_eq!(r.removed, 0);
        let c = r
            .changes
            .iter()
            .find(|c| c.path == "/metadata/app_name")
            .unwrap();
        assert_eq!(c.before, Some(fragment(&json!("X"))));
        assert_eq!(c.after, Some(fragment(&json!("Y"))));
        assert!(r.text.contains("@@"));
        // 相同 → 空 diff
        let same = diff_report(&before, &before);
        assert_eq!(same.text, "");
        assert!(same.changes.is_empty());
    }

    #[test]
    fn unified_diff_context_and_hunks() {
        let before = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n";
        let after = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nX\n";
        let text = unified_diff(before, after);
        assert!(text.contains("-l\n"), "{text}");
        assert!(text.contains("+X\n"), "{text}");
        // 上下文 3 行：保留行 i/j/k 出现，a 不出现
        assert!(text.contains(" i\n"));
        assert!(!text.contains("\na\n"), "{text}");
    }

    #[test]
    fn dynamic_scheme_readonly_warning() {
        let w = commit_value(
            None,
            json!("0x123456"),
            &ctx("/color_schemes/dynamic/primary_color"),
        );
        assert_eq!(w.value, Some(json!(0xFF12_3456u32)));
        assert_eq!(w.warnings.len(), 1);
        // 方案根整体写入同样告警
        let w = commit_value(
            None,
            json!({"primary_color": 1}),
            &ctx("/color_schemes/dynamic"),
        );
        assert!(w.value.is_some());
        assert_eq!(w.warnings.len(), 1);
        // 非 dynamic 方案无告警
        let w = commit_value(
            None,
            json!("0x123456"),
            &ctx("/color_schemes/snow/primary_color"),
        );
        assert!(w.value.is_some());
        assert!(w.warnings.is_empty());
    }
}
