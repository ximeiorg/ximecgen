//! `device scan/push/pair` 集成测试（M5 + 扫码配对）：mock Xime 无线导入
//! HTTP 服务（`GET /config` 指纹 + `POST /upload` multipart 回执），覆盖
//! 发现/推送/dry-run/不可达/来源缺失 + 二维码解码配对路径。
//!
//! mock 从 5000 起取第一个空闲端口（测试并行时各占各的），
//! `--host 127.0.0.1` 扫描回环命中。

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
        .args(args)
        .output()
        .expect("spawn")
}

fn env_of(out: &Output) -> Value {
    serde_json::from_slice::<Value>(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "JSON 解析失败: {e}\n{}",
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

fn json_of(out: &Output) -> Value {
    env_of(out)["data"].clone()
}

fn tmp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ximecgen-device-test-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// mock 上传记录（path + multipart 正文）。
type Uplog = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// mock Xime 无线导入：`/config` 指纹 + `/upload` 回执 + 请求记录。
struct MockXime {
    address: String,
    uploads: Uplog,
    config_hits: Arc<Mutex<usize>>,
}

impl MockXime {
    fn uploads(&self) -> Vec<(String, Vec<u8>)> {
        self.uploads
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
    fn config_hits(&self) -> usize {
        *self.config_hits.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// 启动 mock：5000 起第一个空闲端口；accept 线程 + 每连接一线程。
fn start_mock() -> MockXime {
    let uploads = Arc::new(Mutex::new(Vec::new()));
    let config_hits = Arc::new(Mutex::new(0usize));
    let mut listener = None;
    let mut port = 0u16;
    for p in 5000u16..=5099 {
        match std::net::TcpListener::bind(("127.0.0.1", p)) {
            Ok(l) => {
                listener = Some(l);
                port = p;
                break;
            }
            Err(_) => continue,
        }
    }
    let listener = listener.expect("5000–5099 无空闲端口");
    let u = uploads.clone();
    let c = config_hits.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let u = u.clone();
            let c = c.clone();
            std::thread::spawn(move || serve(stream, &u, &c));
        }
    });
    MockXime {
        address: format!("http://127.0.0.1:{port}"),
        uploads,
        config_hits,
    }
}

/// 单请求处理：读头 + Content-Length 正文 → 路由响应。
fn serve(
    mut stream: std::net::TcpStream,
    uploads: &Mutex<Vec<(String, Vec<u8>)>>,
    config_hits: &Mutex<usize>,
) {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
    let mut reader = BufReader::new(&mut stream);
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut content_length = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).unwrap_or(0) == 0 {
            break;
        }
        if h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body).ok();
    }
    let (status, reason, resp): (u16, &str, Vec<u8>) = match (method.as_str(), path.as_str()) {
        ("GET", "/config") => {
            *config_hits.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            (200, "OK", br#"{"mode":"any"}"#.to_vec())
        }
        ("POST", "/upload") => {
            uploads
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((path, body));
            (
                200,
                "OK",
                r#"{"success":true,"kind":"LAYOUT_PACKAGE","message":"导入成功"}"#
                    .as_bytes()
                    .to_vec(),
            )
        }
        _ => (404, "Not Found", Vec::new()),
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        resp.len()
    );
    let _ = stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(&resp))
        .and_then(|_| stream.flush());
}

/// 工程：init + 一个音效资源（xly 载荷带 manifest）。
fn project_with_asset(name: &str) -> std::path::PathBuf {
    let dir = tmp_dir(name);
    let out = run(&["project", "init", dir.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "project init: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::create_dir_all(dir.join("sounds")).unwrap();
    std::fs::write(dir.join("sounds/a.ogg"), b"OggS").unwrap();
    dir
}

/// 扫描：回环命中 mock（address/mode/指纹）。
#[test]
fn device_scan_finds_mock() {
    let mock = start_mock();
    let out = run(&[
        "--json",
        "device",
        "scan",
        "--host",
        "127.0.0.1",
        "--timeout",
        "500",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    let devices = data["devices"].as_array().unwrap();
    let hit = devices
        .iter()
        .find(|d| d["address"].as_str() == Some(mock.address.as_str()))
        .unwrap_or_else(|| panic!("应发现 {}: {devices:?}", mock.address));
    assert_eq!(
        hit["id"],
        format!("127.0.0.1:{}", mock.address.rsplit(':').next().unwrap())
    );
    assert_eq!(hit["mode"], "any");
    assert_eq!(hit["transport"], "lanhttp");
    assert_eq!(data["scan"]["hosts"], serde_json::json!(["127.0.0.1"]));
}

/// 推送工程（缺省 .xly）：预检 + multipart 上传 + 回执解析。
#[test]
fn device_push_project() {
    let mock = start_mock();
    let dir = project_with_asset("push-proj");
    let out = run(&[
        "--json",
        "device",
        "push",
        dir.to_str().unwrap(),
        "--address",
        &mock.address,
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["format"], "xly");
    assert_eq!(data["dryRun"], false);
    assert_eq!(data["assets"], 1, "{data}");
    assert!(data["bytes"].as_u64().unwrap() > 0);
    assert_eq!(data["precheck"]["mode"], "any");
    assert_eq!(data["receipt"]["ok"], true);
    assert_eq!(data["receipt"]["kind"], "LAYOUT_PACKAGE");
    assert_eq!(data["receipt"]["detail"], "导入成功");

    // mock 侧：/config 预检一次 + /upload 一次（multipart 含文件名）
    assert!(mock.config_hits() >= 1, "预检应打 /config");
    let uploads = mock.uploads();
    assert_eq!(uploads.len(), 1, "{uploads:?}");
    let body = String::from_utf8_lossy(&uploads[0].1).to_string();
    assert!(
        body.contains("push-proj.xly"),
        "multipart 应含文件名: {}",
        &body[..body.len().min(200)]
    );
    // 资源在 .xly（zip/deflate）内非明文；验 multipart 表单结构即可
    assert!(
        body.contains("multipart/form-data") || body.contains("filename="),
        "multipart 表单结构"
    );
    assert_eq!(uploads[0].0, "/upload");
}

/// 推送单 yaml 文件（--format yaml）：YamlFile 载荷。
#[test]
fn device_push_yaml_file() {
    let mock = start_mock();
    let src = tmp_dir("push-file");
    std::fs::write(
        src.join("xime.custom.yaml"),
        "patch:\n  ascii_composer:\n    good_old_keys: true\n",
    )
    .unwrap();
    let out = run(&[
        "--json",
        "device",
        "push",
        src.join("xime.custom.yaml").to_str().unwrap(),
        "--address",
        &mock.address,
        "--format",
        "yaml",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["format"], "yaml");
    assert_eq!(data["file"], "xime.custom.yaml");
    assert_eq!(data["assets"], 0);
    assert_eq!(data["receipt"]["ok"], true);
    let uploads = mock.uploads();
    assert_eq!(uploads.len(), 1);
    let body = String::from_utf8_lossy(&uploads[0].1).to_string();
    assert!(body.contains("xime.custom.yaml"), "multipart 含文件名");
    assert!(body.contains("good_old_keys"), "multipart 含配置内容");
}

/// dry-run：预检 + 载荷构建校验，不产生 /upload。
#[test]
fn device_push_dry_run() {
    let mock = start_mock();
    let dir = project_with_asset("push-dry");
    let out = run(&[
        "--json",
        "device",
        "push",
        dir.to_str().unwrap(),
        "--address",
        &mock.address,
        "--dry-run",
    ]);
    assert!(out.status.success());
    let data = json_of(&out);
    assert_eq!(data["dryRun"], true);
    assert_eq!(data["precheck"]["mode"], "any");
    assert_eq!(data["assets"], 1);
    assert!(mock.uploads().is_empty(), "dry-run 不应上传");
    assert!(mock.config_hits() >= 1);

    // 不可达地址 + dry-run：预检仅告警（载荷仍校验），exit 0
    let out = run(&[
        "--json",
        "device",
        "push",
        dir.to_str().unwrap(),
        "--address",
        "http://10.255.255.1:5000",
        "--dry-run",
    ]);
    assert!(
        out.status.success(),
        "dry-run 预检不可达不致命: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["precheck"]["ok"], false);
    assert!(data["bytes"].as_u64().unwrap() > 0);
}

/// 失败路径：不可达（实推 → device-unreachable/exit 1）、来源缺失
/// （device-not-found/exit 3）、未知格式（usage）。
#[test]
fn device_push_failures() {
    let dir = project_with_asset("push-fail");

    // 不可达：实推 → device-unreachable
    let out = run(&[
        "--json",
        "device",
        "push",
        dir.to_str().unwrap(),
        "--address",
        "http://10.255.255.1:5000",
    ]);
    assert_eq!(out.status.code(), Some(1), "{}", json_of(&out));
    let env = env_of(&out);
    assert_eq!(env["ok"], false);
    assert_eq!(env["error"]["code"], "device-unreachable", "{env}");
    assert!(env["error"]["hint"].as_str().unwrap().contains("无线导入"));

    // 来源缺失：非工程目录 → device-not-found/exit 3
    let empty = tmp_dir("push-empty");
    let out = run(&[
        "--json",
        "device",
        "push",
        empty.to_str().unwrap(),
        "--address",
        "http://127.0.0.1:5000",
    ]);
    assert_eq!(out.status.code(), Some(3));
    let env = env_of(&out);
    assert_eq!(env["error"]["code"], "device-not-found", "{env}");

    // 未知格式 → usage
    let out = run(&[
        "device",
        "push",
        dir.to_str().unwrap(),
        "--address",
        "http://127.0.0.1:5000",
        "--format",
        "bogus",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("xly / yaml"));
}

// ── 扫码配对（device pair / push --qr）──

/// 文本 → 二维码灰度 PNG 字节（4 模块静区 + 8× 放大）。
fn qr_png(text: &str) -> Vec<u8> {
    let code = qrcode::QrCode::new(text).unwrap();
    let n = code.width();
    let (scale, quiet) = (8usize, 4usize);
    let size = (n + quiet * 2) * scale;
    let mut px = vec![255u8; size * size];
    for y in 0..n {
        for x in 0..n {
            if matches!(code[(x, y)], qrcode::Color::Dark) {
                for dy in 0..scale {
                    for dx in 0..scale {
                        px[((y + quiet) * scale + dy) * size + (x + quiet) * scale + dx] = 0;
                    }
                }
            }
        }
    }
    let img =
        image::ImageBuffer::<image::Luma<u8>, _>::from_raw(size as u32, size as u32, px).unwrap();
    let mut out = Vec::new();
    image::DynamicImage::ImageLuma8(img)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

/// pair：二维码解码 → 地址 + 指纹预检回执。
#[test]
fn device_pair_qr() {
    let mock = start_mock();
    let dir = tmp_dir("pair-ok");
    let img_path = dir.join("qr.png");
    std::fs::write(&img_path, qr_png(&mock.address)).unwrap();
    let out = run(&["--json", "device", "pair", img_path.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["address"], mock.address.as_str(), "{data}");
    assert_eq!(data["precheck"]["mode"], "any");
    assert_eq!(data["precheck"]["ok"], true);
    assert!(data["warning"].is_null(), "{data}");
    assert!(mock.config_hits() >= 1, "预检应打 /config");
    assert!(mock.uploads().is_empty(), "pair 不推送");
}

/// pair：解码成功但地址不可达 → 仍 exit 0（回执记录），warning 提示。
#[test]
fn device_pair_unreachable() {
    let dir = tmp_dir("pair-dead");
    let img_path = dir.join("qr.png");
    std::fs::write(&img_path, qr_png("http://10.255.255.1:5000")).unwrap();
    let out = run(&["--json", "device", "pair", img_path.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "不可达不致命: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["address"], "http://10.255.255.1:5000");
    assert_eq!(data["precheck"]["ok"], false);
    assert!(data["warning"].as_str().unwrap().contains("不可达"));
}

/// push --qr：二维码解码出地址一步推送（与 --address 等价路径）。
#[test]
fn device_push_qr() {
    let mock = start_mock();
    let dir = project_with_asset("push-qr");
    let img_path = dir.join("qr.png");
    std::fs::write(&img_path, qr_png(&mock.address)).unwrap();
    let out = run(&[
        "--json",
        "device",
        "push",
        dir.to_str().unwrap(),
        "--qr",
        img_path.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["address"], mock.address.as_str());
    assert_eq!(data["receipt"]["ok"], true);
    assert_eq!(data["receipt"]["kind"], "LAYOUT_PACKAGE");
}

/// 失败路径：--qr 与 --address 互斥 / 都缺 → usage；坏图 → qr。
#[test]
fn device_pair_failures() {
    let mock = start_mock();
    let dir = tmp_dir("pair-fail");

    // 互斥：--qr + --address 同给
    let img_path = dir.join("qr.png");
    std::fs::write(&img_path, qr_png(&mock.address)).unwrap();
    let out = run(&[
        "device",
        "push",
        dir.to_str().unwrap(),
        "--qr",
        img_path.to_str().unwrap(),
        "--address",
        &mock.address,
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("二选一"));

    // 都缺
    let out = run(&["device", "push", dir.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("缺少设备地址"));

    // 坏图（非图像字节）→ qr
    let junk = dir.join("junk.png");
    std::fs::write(&junk, b"not a png at all").unwrap();
    let out = run(&["--json", "device", "pair", junk.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let env = env_of(&out);
    assert_eq!(env["error"]["code"], "qr", "{env}");
    assert!(env["error"]["hint"].as_str().unwrap().contains("无线导入"));

    // 图像合法但无二维码 → qr（NoQr）
    let blank = dir.join("blank.png");
    let img = image::ImageBuffer::<image::Luma<u8>, _>::from_pixel(64, 64, image::Luma([255u8]));
    let mut png = Vec::new();
    image::DynamicImage::ImageLuma8(img)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    std::fs::write(&blank, &png).unwrap();
    let out = run(&["--json", "device", "pair", blank.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(env_of(&out)["error"]["code"], "qr");
}
