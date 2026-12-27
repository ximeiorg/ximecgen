//! YAML 键路径（parity plan §3.1 `--key` 语法）：点分/括号段。
//!
//! 示例：`keyboard.qwerty.keys.q.tap`、`keyboard.rows[0][2]`、`metadata["app.version"]`。
//! JSON Pointer 是精确回退形态（[`segs_to_pointer`] / [`pointer_to_key_path`] 互转）。
//! 写回/删除语义与 `ops` 的 `walk_to_parent` 同族：缺失中间节点按下一段类型创建
//! （Index → 数组补 null；Key → 对象）。

use serde_json::{Map, Value};
use std::fmt;

/// 路径段：对象键或数组下标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySeg {
    Key(String),
    Index(usize),
}

/// 解析/写回错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPathError {
    /// 出错路径（原始字符串）。
    pub path: String,
    /// 人类可读错误。
    pub message: String,
}

impl fmt::Display for KeyPathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

impl std::error::Error for KeyPathError {}

fn err(path: &str, msg: impl Into<String>) -> KeyPathError {
    KeyPathError {
        path: path.into(),
        message: msg.into(),
    }
}

/// 解析键路径。引号段 `["x.y"]` 内含 `.`/`[`/`]`；下标 `[3]` 为 Index。
pub fn parse_key_path(s: &str) -> Result<Vec<KeySeg>, KeyPathError> {
    let mut segs: Vec<KeySeg> = Vec::new();
    let b = s.as_bytes();
    let mut i = 0usize;

    macro_rules! bail {
        ($msg:expr) => {
            return Err(err(s, $msg))
        };
    }

    while i < b.len() {
        match b[i] {
            b'.' => {
                i += 1;
                // 点后允许裸键或 ["q"]
                if i < b.len() && b[i] == b'[' {
                    continue;
                }
                let (seg, next) = read_bare_key(s, b, i)?;
                segs.push(seg);
                i = next;
            }
            b'[' => {
                i += 1;
                if i < b.len() && b[i] == b'"' {
                    // 引号键
                    i += 1;
                    let mut key = String::new();
                    loop {
                        if i >= b.len() {
                            bail!("未闭合引号");
                        }
                        match b[i] {
                            b'\\' => {
                                i += 1;
                                if i >= b.len() {
                                    bail!("未闭合转义");
                                }
                                key.push(b[i] as char);
                                i += 1;
                            }
                            b'"' => {
                                i += 1;
                                break;
                            }
                            c => {
                                key.push(c as char);
                                i += 1;
                            }
                        }
                    }
                    if i >= b.len() || b[i] != b']' {
                        bail!("引号键后缺 `]`");
                    }
                    i += 1;
                    segs.push(KeySeg::Key(key));
                } else {
                    // 下标
                    let start = i;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                    if i == start {
                        bail!("`[` 后需数字或引号");
                    }
                    if i >= b.len() || b[i] != b']' {
                        bail!("下标后缺 `]`");
                    }
                    i += 1;
                    let n: usize = s[start..i - 1]
                        .parse()
                        .map_err(|e: std::num::ParseIntError| err(s, e.to_string()))?;
                    segs.push(KeySeg::Index(n));
                }
            }
            b'"' => {
                // 起始引号键（等价 ["]）
                i += 1;
                let mut key = String::new();
                loop {
                    if i >= b.len() {
                        bail!("未闭合引号");
                    }
                    match b[i] {
                        b'\\' => {
                            i += 1;
                            if i >= b.len() {
                                bail!("未闭合转义");
                            }
                            key.push(b[i] as char);
                            i += 1;
                        }
                        b'"' => {
                            i += 1;
                            break;
                        }
                        c => {
                            key.push(c as char);
                            i += 1;
                        }
                    }
                }
                segs.push(KeySeg::Key(key));
                if i < b.len() && b[i] == b'.' {
                    continue;
                }
            }
            _ => {
                let (seg, next) = read_bare_key(s, b, i)?;
                segs.push(seg);
                i = next;
            }
        }
    }
    if segs.is_empty() {
        bail!("空键路径");
    }
    Ok(segs)
}

/// 读裸键（直到 `.` 或 `[`）；空键报错。
fn read_bare_key(s: &str, b: &[u8], mut i: usize) -> Result<(KeySeg, usize), KeyPathError> {
    let start = i;
    while i < b.len() && b[i] != b'.' && b[i] != b'[' {
        i += 1;
    }
    if i == start {
        return Err(err(s, "空键段"));
    }
    Ok((KeySeg::Key(s[start..i].to_string()), i))
}

/// 读取：缺失/类型不符 → None。
pub fn get_value<'a>(root: &'a Value, segs: &[KeySeg]) -> Option<&'a Value> {
    let mut cur = root;
    for seg in segs {
        cur = match seg {
            KeySeg::Key(k) => cur.get(k)?,
            KeySeg::Index(n) => cur.get(*n)?,
        };
    }
    Some(cur)
}

/// 写值：缺失中间节点按下一段类型创建；数组下标越界补 null。
pub fn set_value(root: &mut Value, segs: &[KeySeg], value: Value) -> Result<(), KeyPathError> {
    if segs.is_empty() {
        return Err(err("", "空键路径"));
    }
    set_recursive(root, segs, 0, value)
}

fn set_recursive(
    node: &mut Value,
    segs: &[KeySeg],
    depth: usize,
    value: Value,
) -> Result<(), KeyPathError> {
    let seg = &segs[depth];
    let last = depth + 1 == segs.len();
    match seg {
        KeySeg::Key(k) => {
            if !node.is_object() && !node.is_null() {
                return Err(err("", format!("期望对象，遇到 {}", node_type(node))));
            }
            if node.is_null() {
                *node = Value::Object(Map::new());
            }
            let m = node.as_object_mut().unwrap();
            if last {
                m.insert(k.clone(), value);
                return Ok(());
            }
            let entry = m
                .entry(k.clone())
                .or_insert_with(|| match &segs[depth + 1] {
                    KeySeg::Index(_) => Value::Array(Vec::new()),
                    KeySeg::Key(_) => Value::Object(Map::new()),
                });
            set_recursive(entry, segs, depth + 1, value)
        }
        KeySeg::Index(n) => {
            if !node.is_array() && !node.is_null() {
                return Err(err("", format!("期望数组，遇到 {}", node_type(node))));
            }
            if node.is_null() {
                *node = Value::Array(Vec::new());
            }
            let arr = node.as_array_mut().unwrap();
            while arr.len() <= *n {
                arr.push(Value::Null);
            }
            if last {
                arr[*n] = value;
                return Ok(());
            }
            let child_is_key = matches!(segs[depth + 1], KeySeg::Key(_));
            if arr[*n].is_null() {
                arr[*n] = if child_is_key {
                    Value::Object(Map::new())
                } else {
                    Value::Array(Vec::new())
                };
            }
            set_recursive(&mut arr[*n], segs, depth + 1, value)
        }
    }
}

/// 删除：数组下标左移删除；对象键移除。父不存在 → 错误。
pub fn remove_value(root: &mut Value, segs: &[KeySeg]) -> Result<(), KeyPathError> {
    if segs.is_empty() {
        return Err(err("", "空键路径"));
    }
    let (head, tail) = segs.split_at(segs.len() - 1);
    let parent = get_value_mut(root, head).ok_or_else(|| err("", "父节点缺失"))?;
    match (&tail[0], parent) {
        (KeySeg::Key(k), Value::Object(m)) => {
            m.remove(k);
            Ok(())
        }
        (KeySeg::Index(n), Value::Array(a)) => {
            if *n >= a.len() {
                return Err(err("", format!("下标 {n} 越界")));
            }
            a.remove(*n);
            Ok(())
        }
        (KeySeg::Key(_), other) => Err(err("", format!("期望对象，遇到 {}", node_type(other)))),
        (KeySeg::Index(_), other) => Err(err("", format!("期望数组，遇到 {}", node_type(other)))),
    }
}

/// 可变借用遍历（仅用于删除定位父节点）。
fn get_value_mut<'a>(root: &'a mut Value, segs: &[KeySeg]) -> Option<&'a mut Value> {
    let mut cur = root;
    for seg in segs {
        cur = match seg {
            KeySeg::Key(k) => cur.get_mut(k)?,
            KeySeg::Index(n) => cur.get_mut(*n)?,
        };
    }
    Some(cur)
}

/// 段 → JSON Pointer（`~0`/`~1` 转义；下标为纯数字段）。
pub fn segs_to_pointer(segs: &[KeySeg]) -> String {
    let mut s = String::new();
    for seg in segs {
        s.push('/');
        match seg {
            KeySeg::Key(k) => {
                for ch in k.chars() {
                    match ch {
                        '~' => s.push_str("~0"),
                        '/' => s.push_str("~1"),
                        _ => s.push(ch),
                    }
                }
            }
            KeySeg::Index(n) => s.push_str(&n.to_string()),
        }
    }
    s
}

/// JSON Pointer → 键路径字符串（含特殊字符的键加引号，便于回显/往返）。
/// 注意：纯数字段在 Pointer 里键/下标同形，回显为下标形态（有损，仅回显用）。
pub fn pointer_to_key_path(ptr: &str) -> String {
    let mut out = String::new();
    for seg in ptr.split('/').skip_while(|s| s.is_empty()) {
        let un = seg.replace("~1", "/").replace("~0", "~");
        let need_quote = un.contains(['.', '[', ']', '"', '/']);
        let first = out.is_empty();
        if !first {
            out.push('.');
        }
        if need_quote {
            // 括号引号形态：解析器在裸键/点后都接受 ["…"]
            out.push_str(&format!("[\"{un}\"]"));
        } else if un.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            out.push_str(&format!("[{un}]"));
        } else {
            out.push_str(&un);
        }
    }
    out
}

fn node_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_simple_and_index() {
        assert_eq!(
            parse_key_path("keyboard.qwerty.keys.q.tap").unwrap(),
            vec![
                KeySeg::Key("keyboard".into()),
                KeySeg::Key("qwerty".into()),
                KeySeg::Key("keys".into()),
                KeySeg::Key("q".into()),
                KeySeg::Key("tap".into()),
            ]
        );
        assert_eq!(
            parse_key_path("keyboard.rows[0][2]").unwrap(),
            vec![
                KeySeg::Key("keyboard".into()),
                KeySeg::Key("rows".into()),
                KeySeg::Index(0),
                KeySeg::Index(2),
            ]
        );
    }

    #[test]
    fn parse_quoted_keys() {
        assert_eq!(
            parse_key_path("metadata[\"app.version\"].name").unwrap(),
            vec![
                KeySeg::Key("metadata".into()),
                KeySeg::Key("app.version".into()),
                KeySeg::Key("name".into()),
            ]
        );
        // 裸键段内含点不可能——点即分隔；引号段保留点
        assert_eq!(
            parse_key_path("a[\"b.c[1]\"]").unwrap(),
            vec![KeySeg::Key("a".into()), KeySeg::Key("b.c[1]".into())]
        );
        // 起始引号
        assert_eq!(
            parse_key_path("\"x\".y").unwrap(),
            vec![KeySeg::Key("x".into()), KeySeg::Key("y".into())]
        );
    }

    #[test]
    fn parse_errors() {
        assert!(parse_key_path("").is_err());
        assert!(parse_key_path("a[").is_err());
        assert!(parse_key_path("a[x]").is_err());
        assert!(parse_key_path("a[\"b]").is_err());
        assert!(parse_key_path("a..b").is_err());
    }

    #[test]
    fn get_set_remove_roundtrip() {
        let mut root = json!({"keyboard": {"rows": [[1, 2], [3, 4]]}});
        let segs = parse_key_path("keyboard.rows[1][0]").unwrap();
        assert_eq!(get_value(&root, &segs), Some(&json!(3)));
        set_value(&mut root, &segs, json!(9)).unwrap();
        assert_eq!(get_value(&root, &segs), Some(&json!(9)));
        // 删行内首元素：左移，rows 仍 2 行
        remove_value(&mut root, &segs).unwrap();
        assert_eq!(root["keyboard"]["rows"][1], json!([4]));
        assert_eq!(root["keyboard"]["rows"].as_array().unwrap().len(), 2);
        // 删整行
        remove_value(&mut root, &parse_key_path("keyboard.rows[0]").unwrap()).unwrap();
        assert_eq!(root["keyboard"]["rows"], json!([[4]]));
    }

    #[test]
    fn set_creates_containers() {
        let mut root = json!({});
        set_value(&mut root, &parse_key_path("a.b[2].c").unwrap(), json!("x")).unwrap();
        assert_eq!(
            get_value(&root, &parse_key_path("a.b[2].c").unwrap()),
            Some(&json!("x"))
        );
        // 下标越界补 null
        set_value(&mut root, &parse_key_path("a.b[4]").unwrap(), json!(0)).unwrap();
        assert_eq!(root["a"]["b"].as_array().unwrap()[3], json!(null));
    }

    #[test]
    fn pointer_roundtrip() {
        let segs = parse_key_path("keyboard.rows[0].keys").unwrap();
        let ptr = segs_to_pointer(&segs);
        assert_eq!(ptr, "/keyboard/rows/0/keys");
        let back = pointer_to_key_path(&ptr);
        assert_eq!(parse_key_path(&back).unwrap(), segs);
        // 含点键
        let ptr2 = segs_to_pointer(&[
            KeySeg::Key("metadata".into()),
            KeySeg::Key("app.version".into()),
        ]);
        assert_eq!(ptr2, "/metadata/app.version");
        let back2 = pointer_to_key_path(&ptr2);
        assert_eq!(
            parse_key_path(&back2).unwrap(),
            parse_key_path("metadata[\"app.version\"]").unwrap()
        );
    }
}
