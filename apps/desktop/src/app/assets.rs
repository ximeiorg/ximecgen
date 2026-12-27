//! 资源与导入：资源替换/删除/打开目录 + .yaml/.xly 导入。

use super::*;

impl Workspace {
    /// 资源替换：选文件 → 覆盖写相对路径（防穿越同删除）。
    pub(super) fn replace_asset(&mut self, rel: &str, cx: &mut Context<Self>) {
        let Some(dir) = self.project.dir.clone() else {
            return;
        };
        if rel.starts_with('/') || rel.split('/').any(|seg| seg == ".." || seg.is_empty()) {
            self.status = "替换失败：非法资源路径".into();
            cx.notify();
            return;
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("选择替换文件".into()),
        });
        let weak = cx.entity().downgrade();
        let rel = rel.to_string();
        gpui_kit::App::spawn(cx, async move |cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let Some(src) = paths.first() else {
                    return;
                };
                cx.update(|cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |this, cx| {
                            match std::fs::copy(src, dir.join(&rel)) {
                                Ok(n) => {
                                    this.asset_rev = this.asset_rev.wrapping_add(1);
                                    this.status =
                                        format!("已替换 {rel}（{}）", format_bytes(n)).into()
                                }
                                Err(e) => {
                                    this.status = format!("替换失败：{e}").into();
                                }
                            }
                            this.sync_preview(cx);
                            cx.notify();
                        });
                    }
                });
            }
        })
        .detach();
    }

    /// 在文件管理器中显示工程目录（macOS `open -R` / 其他 `xdg-open`）。
    pub(super) fn show_in_folder(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.project.dir.clone() else {
            return;
        };
        self.reveal_path(&dir, cx);
    }

    /// 在 Finder/资源管理器中显示任意目录（当前工程 + 最近列表右键共用）。
    pub(super) fn reveal_path(&mut self, dir: &std::path::Path, cx: &mut Context<Self>) {
        let r = if cfg!(target_os = "macos") {
            std::process::Command::new("open")
                .arg("-R")
                .arg(dir)
                .status()
        } else {
            std::process::Command::new("xdg-open").arg(dir).status()
        };
        if !matches!(r, Ok(s) if s.success()) {
            self.status = format!(
                "打开文件夹失败：{}",
                r.map(|s| s.to_string()).unwrap_or_else(|e| e.to_string())
            )
            .into();
            cx.notify();
        }
    }

    /// 资源导入文件对话框（可多选；按扩展名入白名单目录）。
    pub(super) fn import_resource(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("导入资源（音效/字体/图片）".into()),
        });
        let weak = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                for path in paths {
                    cx.update(|cx| {
                        if let Some(this) = weak.upgrade() {
                            this.update(cx, |this, cx| this.add_resource_file(&path, cx));
                        }
                    });
                }
            }
        })
        .detach();
    }

    /// 资源落盘：扩展名 → 白名单目录（sounds/fonts/themes）。
    pub(super) fn add_resource_file(&mut self, src: &std::path::Path, cx: &mut Context<Self>) {
        let Some(dir) = self.project.dir.clone() else {
            self.status = "导入资源：先打开工程目录".into();
            cx.notify();
            return;
        };
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let ext = src
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let sub = match ext.as_str() {
            "ogg" | "wav" | "mp3" | "m4a" | "flac" => "sounds",
            "ttf" | "otf" | "ttc" | "woff" | "woff2" => "fonts",
            "png" | "jpg" | "jpeg" | "webp" => "themes",
            _ => {
                self.status = format!("导入资源：{name} 扩展名未知（音效/字体/图片）").into();
                cx.notify();
                return;
            }
        };
        let dst = dir.join(sub).join(&name);
        let r = (|| -> Result<(), String> {
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::copy(src, &dst).map_err(|e| e.to_string())?;
            Ok(())
        })();
        match r {
            Ok(()) => {
                self.asset_rev = self.asset_rev.wrapping_add(1);
                self.status = format!("已导入资源 {sub}/{name}").into();
            }
            Err(e) => {
                self.status = format!("导入资源失败：{e}").into();
                cx.notify();
                return;
            }
        }
        self.sync_preview(cx);
        cx.notify();
    }

    /// 删除资源（列表来自扫描；相对路径防穿越从严）。
    pub(super) fn remove_asset(&mut self, rel: &str, cx: &mut Context<Self>) {
        let Some(dir) = self.project.dir.clone() else {
            return;
        };
        if rel.starts_with('/') || rel.split('/').any(|s| s == ".." || s.is_empty()) {
            self.status = "删除失败：非法资源路径".into();
            cx.notify();
            return;
        }
        match std::fs::remove_file(dir.join(rel)) {
            Ok(()) => {
                self.asset_rev = self.asset_rev.wrapping_add(1);
                self.status = format!("已删除资源 {rel}").into();
            }
            Err(e) => self.status = format!("删除失败：{e}").into(),
        }
        self.sync_preview(cx);
        cx.notify();
    }

    // ―― 导入 ――

    /// 导入文件对话框（`.yaml` / `.xly`）。
    pub(super) fn import_dialog(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("导入 .yaml / .xly".into()),
        });
        let weak = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(path) = paths.into_iter().next() {
                    cx.update(|cx| {
                        if let Some(this) = weak.upgrade() {
                            this.update(cx, |this, cx| this.import_path(&path, cx));
                        }
                    });
                }
            }
        })
        .detach();
    }

    /// 导入一个文件（菜单/拖放共用）：xly 嗅探分流。
    /// 导入详情报告：校验摘要（刚 revalidate）+ 目标版本兼容 + 资源数。
    pub(super) fn build_import_report(
        &mut self,
        name: &str,
        format: &'static str,
        written: usize,
        skipped: usize,
    ) -> ImportReport {
        let (errors, warnings, hints) = self
            .validation
            .as_ref()
            .map(|v| (v.errors, v.warnings, v.hints))
            .unwrap_or((0, 0, 0));
        let catalog = Catalog::builtin();
        let target = if self.target == "latest" {
            catalog
                .latest_version()
                .map(|v| v.version.clone())
                .unwrap_or_else(|| "latest".into())
        } else {
            self.target.clone()
        };
        let report = compat::compat_report(&self.cfg_value(), &catalog, &target);
        ImportReport {
            name: name.to_string(),
            format,
            target,
            errors,
            warnings,
            hints,
            written,
            skipped,
            unsupported: report
                .unsupported
                .iter()
                .map(|u| format!("{} ≥ {}", u.feature_id, u.introduced_in))
                .collect(),
        }
    }

    /// 导入成功：详情报告 → 结果对话框（原状态栏单行的展开）。
    pub(super) fn show_import_result(
        &mut self,
        name: &str,
        format: &'static str,
        written: usize,
        skipped: usize,
    ) {
        self.import_report = Some(self.build_import_report(name, format, written, skipped));
        self.router.open(Overlay::ImportResult);
    }

    pub(super) fn import_path(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.status = format!("导入失败（读取）：{e}").into();
                cx.notify();
                return;
            }
        };
        if xime_layouts::looks_like_xly(&bytes) || matches!(ext.as_str(), "xly" | "zip") {
            self.import_xly(&name, bytes, cx);
            return;
        }
        // yaml：校验 + 整份替换（导入是定界操作：清栈，导错再导）
        let text = match String::from_utf8(bytes) {
            Ok(t) => t,
            Err(e) => {
                self.status = format!("导入失败：{name} 非 UTF-8（{e}）").into();
                cx.notify();
                return;
            }
        };
        if let Err(e) = parser::yaml_to_value(&text) {
            self.status = format!("导入失败：{name} 解析：{e}").into();
            cx.notify();
            return;
        }
        self.project.custom_text = text;
        self.project.meta.template = None;
        self.project.dirty = true;
        self.undo.clear();
        self.redo.clear();
        // 崩溃恢复：导入是外部覆盖，先写恢复缓冲区
        recovery_write(self.project.dir.as_deref(), &self.project.custom_text);
        self.router.set_page(Page::Workbench);
        self.revalidate();
        self.sync_preview(cx);
        self.schedule_save(cx);
        self.status = format!("已导入 {name}").into();
        self.show_import_result(&name, "yaml", 0, 0);
        cx.notify();
    }

    /// `.xly` 安全解包导入：有工程目录就地落盘；无目录提示选择解包目录。
    pub(super) fn import_xly(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Context<Self>) {
        let contents = match xime_layouts::unpack_xly(&bytes, &xime_layouts::XlyLimits::default()) {
            Ok(c) => c,
            Err(e) => {
                self.status = format!("导入失败：{name}：{e}").into();
                cx.notify();
                return;
            }
        };
        let yaml_text = match contents.yaml {
            Some(y) => match String::from_utf8(y) {
                Ok(t) => t,
                Err(e) => {
                    self.status = format!("导入失败：xime.custom.yaml 非 UTF-8（{e}）").into();
                    cx.notify();
                    return;
                }
            },
            None => {
                self.status = format!("导入失败：{name} 缺根级 xime.custom.yaml").into();
                cx.notify();
                return;
            }
        };
        let assets: Vec<(String, Vec<u8>)> = contents
            .assets
            .into_iter()
            .map(|a| (a.path, a.bytes))
            .collect();
        let skipped = contents.skipped.len();

        match self.project.dir.clone() {
            // 就地导入：资源落盘 + custom 替换
            Some(dir) => {
                let mut written = 0;
                let mut err = None;
                for (rel, data) in &assets {
                    let dst = dir.join(rel);
                    let r = (|| -> Result<(), String> {
                        if let Some(parent) = dst.parent() {
                            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                        }
                        std::fs::write(&dst, data).map_err(|e| e.to_string())
                    })();
                    match r {
                        Ok(()) => written += 1,
                        Err(e) => {
                            err = Some(e);
                            break;
                        }
                    }
                }
                if let Some(e) = err {
                    self.status = format!("导入失败（资源写入）：{e}").into();
                    cx.notify();
                    return;
                }
                self.project.custom_text = yaml_text;
                self.project.meta.template = None;
                self.project.dirty = true;
                // 就地导入含磁盘落盘：文本侧一并清栈定界
                self.undo.clear();
                self.redo.clear();
                recovery_write(self.project.dir.as_deref(), &self.project.custom_text);
                self.status = format!(
                    "已导入 {name}（xly，资源 {written}{}）",
                    if skipped == 0 {
                        String::new()
                    } else {
                        format!("，拒绝 {skipped} 条目")
                    }
                )
                .into();
                self.revalidate();
                self.sync_preview(cx);
                self.schedule_save(cx);
                self.show_import_result(name, "xly", written, skipped);
                cx.notify();
            }
            // 无目录 → 输名建解包目录（新工程）
            None => {
                let name = name.to_string();
                let stem = name
                    .strip_suffix(".xly")
                    .unwrap_or(name.as_str())
                    .to_string();
                self.prompt_new_directory(&stem, cx, move |this, dir, cx| {
                    this.import_xly_into(dir, name, yaml_text, assets, skipped, cx)
                });
            }
        }
    }

    /// `.xly` 解包到新工程目录（写 custom + 资源 + project.toml 后打开）。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn import_xly_into(
        &mut self,
        dir: PathBuf,
        name: String,
        yaml_text: String,
        assets: Vec<(String, Vec<u8>)>,
        skipped: usize,
        cx: &mut Context<Self>,
    ) {
        let r = (|| -> Result<(), String> {
            std::fs::create_dir_all(dir.join(".ximecgen")).map_err(|e| e.to_string())?;
            let meta = ProjectMeta {
                schema_version: "1".into(),
                target: self.target.clone(),
                custom: "xime.custom.yaml".into(),
                created: None,
                template: None,
            };
            let toml_text = toml::to_string_pretty(&meta).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(".ximecgen/project.toml"), toml_text)
                .map_err(|e| e.to_string())?;
            std::fs::write(dir.join("xime.custom.yaml"), &yaml_text).map_err(|e| e.to_string())?;
            for (rel, data) in &assets {
                let dst = dir.join(rel);
                if let Some(parent) = dst.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&dst, data).map_err(|e| e.to_string())?;
            }
            Ok(())
        })();
        match r {
            Ok(()) => {
                self.apply_open(dir, cx);
                self.status = format!(
                    "已导入 {name}（xly → 工程，资源 {}{}）",
                    assets.len(),
                    if skipped == 0 {
                        String::new()
                    } else {
                        format!("，拒绝 {skipped} 条目")
                    }
                )
                .into();
                self.show_import_result(&name, "xly", assets.len(), skipped);
            }
            Err(e) => self.status = format!("导入失败：{e}").into(),
        }
        cx.notify();
    }
}
