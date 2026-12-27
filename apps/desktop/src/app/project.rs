//! 工程生命周期：打开/新建/另存/撤销确认流 + 重命名/复制/删除 + 恢复缓冲 + 模板套用 + 预览窗口。

use super::*;

impl Workspace {
    /// 原生目录选择对话框（NSOpenPanel：选已有目录），选中后回实体执行回调。
    pub(super) fn prompt_directory(
        &mut self,
        prompt: &str,
        cx: &mut Context<Self>,
        on_dir: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        let weak = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(dir) = paths.into_iter().next() {
                    cx.update(|cx| {
                        if let Some(this) = weak.upgrade() {
                            this.update(cx, |this, cx| on_dir(this, dir, cx));
                        }
                    });
                }
            }
        })
        .detach();
    }

    /// 重命名工程：新目录名对话框（基目录 = 当前父目录，可换父）→ 目录搬移
    /// （共享 `xime_workspace::session::rename`，与 CLI `project rename` 同源）。
    pub(super) fn rename_project(&mut self, cx: &mut Context<Self>) {
        let Some(old) = self.project.dir.clone() else {
            return;
        };
        let name = self.project.name();
        self.prompt_new_directory(&name, cx, move |this, new, cx| {
            // prompt_new_directory 已 create_dir_all：session 侧接受空目录
            match xime_workspace::session::rename(&old, &new) {
                Ok(new) => {
                    this.project.dir = Some(new.clone());
                    this.tree_selected = None;
                    // 最近列表同步：旧路径移除、新路径记录
                    recent_remove(&old);
                    recent_record(&new, &this.target, this.project.meta.template.as_deref());
                    this.recents = recent_load();
                    let n = new
                        .file_name()
                        .map(|f| f.to_string_lossy().to_string())
                        .unwrap_or_default();
                    this.status = format!("已重命名 → {n}").into();
                }
                Err(e) => this.status = format!("重命名失败：{}", e.message()).into(),
            }
            this.sync_preview(cx);
            cx.notify();
        });
    }

    /// 复制工程：新目录名对话框 → 共享 `session::duplicate`（跳过 `.DS_Store`
    /// 与 history）→ 打开副本。
    pub(super) fn duplicate_project(&mut self, cx: &mut Context<Self>) {
        let Some(old) = self.project.dir.clone() else {
            return;
        };
        let name = self.project.name();
        self.prompt_new_directory(&format!("{name} 副本"), cx, move |this, new, cx| {
            match xime_workspace::session::duplicate(&old, &new) {
                Ok(()) => this.apply_open(new, cx),
                Err(e) => {
                    this.status = format!("复制失败：{}", e.message()).into();
                    this.sync_preview(cx);
                    cx.notify();
                }
            }
        });
    }

    /// 删除当前工程：目录 + 最近列表（共享 `session::delete`）；当前工程被删
    /// → 回内存态（dir = None，缓冲区保留，⌘S 可另存到新目录）。
    pub(super) fn delete_project(&mut self, dir: &std::path::Path, cx: &mut Context<Self>) {
        let n = dir
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_default();
        match xime_workspace::session::delete(dir) {
            Ok(()) => {
                self.remove_recent_dir(dir);
                if self.project.dir.as_deref() == Some(dir) {
                    self.project.dir = None;
                    self.tree_open.clear();
                    self.tree_selected = None;
                }
                self.status = format!("已删除工程 {n}").into();
            }
            Err(e) => self.status = format!("删除失败：{}", e.message()).into(),
        }
        cx.notify();
    }

    /// 恢复未保存缓冲区：文本回编辑器 + 脏 + 清 recovery.json。
    pub(super) fn restore_recovery(&mut self, cx: &mut Context<Self>) {
        if let Some((dir, text)) = self.recovery.take() {
            recovery_remove(dir.as_deref());
            // 恢复工程目录元数据（若目录仍存在），否则作为内存缓冲区
            if let Some(d) = dir.as_ref() {
                if let Ok(mut p) = load_project(d) {
                    p.custom_text = text.clone();
                    p.dirty = true;
                    self.target = if p.meta.target.is_empty() {
                        "latest".into()
                    } else {
                        p.meta.target.clone()
                    };
                    self.project = p;
                } else {
                    self.project.custom_text = text;
                    self.project.dirty = true;
                }
            } else {
                self.project.custom_text = text;
                self.project.dirty = true;
            }
            self.router.close(OverlayKind::Recovery);
            self.router.set_page(Page::Workbench);
            self.status = "已恢复未保存缓冲区（记得保存）".into();
            self.revalidate();
            self.sync_preview(cx);
            self.schedule_save(cx);
            cx.notify();
        }
    }

    /// 丢弃恢复缓冲区。
    pub(super) fn discard_recovery(&mut self, cx: &mut Context<Self>) {
        if let Some((dir, _)) = self.recovery.take() {
            recovery_remove(dir.as_deref());
            self.router.close(OverlayKind::Recovery);
            self.status = "已丢弃恢复缓冲区".into();
            cx.notify();
        }
    }

    pub(super) fn save_as_dialog(&mut self, cx: &mut Context<Self>) {
        self.prompt_directory("选择保存目录", cx, |this, dir, cx| {
            this.apply_save_as(dir, cx)
        });
    }

    /// 另存为本地模板：输入对话框（需工程已落盘）。
    pub(super) fn template_saveas_dialog(&mut self, cx: &mut Context<Self>) {
        if self.project.dir.is_none() {
            self.status = "另存为模板需工程已落盘（先「另存为…」选目录）".into();
            cx.notify();
            return;
        }
        self.router.open(Overlay::TemplateSaveAs);
        cx.notify();
    }

    /// 重置为模板：须有模板来源记录；必确认（重置本身就丢弃编辑）。
    pub(super) fn template_reset_request(&mut self, cx: &mut Context<Self>) {
        if self.project.dir.is_none() || self.project.meta.template.is_none() {
            self.status = "非模板派生工程（无 project.toml.template 记录）".into();
            cx.notify();
            return;
        }
        self.ask_confirm(PendingAction::TemplateReset);
        cx.notify();
    }

    /// 执行重置（确认卡「重置」路径）：模板原样落盘 → `apply_open` 重读。
    pub(super) fn run_template_reset(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.project.dir.clone() else {
            cx.notify();
            return;
        };
        match xime_workspace::templates::reset_from_template(&dir) {
            Ok(r) => {
                self.apply_open(dir, cx);
                self.status = format!("已重置为模板 {}（资源 {}）", r.template, r.assets).into();
            }
            Err(e) => {
                self.status = format!("重置失败：{}", e.message()).into();
                cx.notify();
            }
        }
    }

    /// 对话框「另存」：读三输入 → 本地 store（与 CLI `template save-as` 同源）。
    pub(super) fn run_template_saveas(&mut self, cx: &mut Context<Self>) {
        let id = self.tpl_saveas_id.read(cx).value().trim().to_string();
        if id.is_empty() {
            self.status = "请输入模板 id".into();
            cx.notify();
            return;
        }
        let Some(dir) = self.project.dir.clone() else {
            cx.notify();
            return;
        };
        let title = self.tpl_saveas_title.read(cx).value().trim().to_string();
        let desc = self.tpl_saveas_desc.read(cx).value().trim().to_string();
        self.router.close(OverlayKind::TemplateSaveAs);
        match xime_workspace::templates::save_as_template(
            &dir,
            &id,
            (!title.is_empty()).then_some(title.as_str()),
            (!desc.is_empty()).then_some(desc.as_str()),
        ) {
            Ok(r) => {
                self.status = format!(
                    "已另存为本地模板 {}（资源 {}）→ {}",
                    r.id,
                    r.assets,
                    r.store.display()
                )
                .into()
            }
            Err(e) => self.status = format!("另存为模板失败：{}", e.message()).into(),
        }
        cx.notify();
    }

    /// 另存为本地模板对话框：id / 标题 / 描述 + 取消/另存。
    pub(super) fn render_template_saveas(
        &self,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
        let cancel = {
            let w = weak.clone();
            Button::new("tpl-saveas-cancel")
                .label("取消")
                .small()
                .ghost()
                .on_click(move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| {
                            t.router.close(OverlayKind::TemplateSaveAs);
                            cx.notify();
                        });
                    }
                })
        };
        let save = {
            let w = weak.clone();
            Button::new("tpl-saveas-ok")
                .label("另存")
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| t.run_template_saveas(cx));
                    }
                })
        };
        let input = |id: &'static str, state: &Entity<InputState>| {
            div().flex_1().child(
                Input::new(state)
                    .id(gpui_kit::ElementId::from(id))
                    .cleanable(true),
            )
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .child(
                div()
                    .w(px(420.))
                    .flex()
                    .flex_col()
                    .gap(rems(0.5))
                    .p(rems(1.25))
                    .rounded_xl()
                    .shadow_lg()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .child(dialog_header(colors, "另存为本地模板", ""))
                    .child(input("tpl-saveas-id", &self.tpl_saveas_id))
                    .child(input("tpl-saveas-title", &self.tpl_saveas_title))
                    .child(input("tpl-saveas-desc", &self.tpl_saveas_desc))
                    .child(
                        div()
                            .pt(rems(0.5))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(rems(0.5))
                            .child(cancel)
                            .child(save),
                    ),
            )
    }

    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        if self.project.dir.is_none() {
            self.status = "尚未命名（点「另存为…」选择目录）".into();
        } else {
            match save_project(&self.project) {
                Ok(()) => {
                    self.project.dirty = false;
                    recovery_remove(self.project.dir.as_deref());
                    self.status = "已保存".into();
                }
                Err(e) => self.status = format!("保存失败：{e}").into(),
            }
        }
        cx.notify();
    }

    /// 模板套用入口（卡片/详情共用）：脏 → 未保存确认卡。
    pub(super) fn request_template(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.project.dirty {
            self.ask_confirm(PendingAction::Template(id.to_string()));
            cx.notify();
            return;
        }
        self.apply_template(id, cx);
    }

    /// 套用模板（统一落成目录工程）：写 project.toml + custom + 资源 → 打开。
    pub(super) fn apply_template(&mut self, id: &str, cx: &mut Context<Self>) {
        let lib = builtin_library();
        let Some(t) = lib.get(id) else {
            return;
        };
        let Some(text) = lib.config_text(t) else {
            return;
        };
        let id = id.to_string();
        let text = text.to_string();
        // 默认目录名 = 模板 id（用户可改；带资源数提示写进状态栏）
        let dir_name = id.clone();
        self.prompt_new_directory(&dir_name, cx, move |this, dir, cx| {
            this.use_template_into(&id, &text, dir, cx)
        });
    }

    /// 模板落成工程：project.toml + custom + 资源落盘 → 打开。
    pub(super) fn use_template_into(
        &mut self,
        id: &str,
        text: &str,
        dir: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let lib = builtin_library();
        let r = (|| -> Result<usize, String> {
            let Some(t) = lib.get(id) else {
                return Err(format!("模板不存在：{id}"));
            };
            std::fs::create_dir_all(dir.join(".ximecgen")).map_err(|e| e.to_string())?;
            let meta = ProjectMeta {
                schema_version: "1".into(),
                target: self.target.clone(),
                custom: "xime.custom.yaml".into(),
                created: None,
                template: Some(id.to_string()),
            };
            let toml_text = toml::to_string_pretty(&meta).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(".ximecgen/project.toml"), toml_text)
                .map_err(|e| e.to_string())?;
            std::fs::write(dir.join("xime.custom.yaml"), text).map_err(|e| e.to_string())?;
            let mut written = 0;
            for rel in &t.assets {
                let Some(bytes) = lib.file_bytes(rel) else {
                    continue;
                };
                let dst = dir.join(rel);
                if let Some(parent) = dst.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&dst, bytes).map_err(|e| e.to_string())?;
                written += 1;
            }
            Ok(written)
        })();
        match r {
            Ok(written) => {
                self.stage_device = match self.settings.default_device.as_str() {
                    "phone-landscape" => DeviceProfile::PhoneLandscape,
                    "tablet" => DeviceProfile::Tablet,
                    _ => DeviceProfile::PhonePortrait,
                };
                self.apply_open(dir, cx);
                self.status = format!("已用模板 {id} 建工程（资源 {written} 个落盘）").into();
            }
            Err(e) => self.status = format!("模板建工程失败：{e}").into(),
        }
        cx.notify();
    }

    /// 独立预览窗口（打开/复用；props 随 sync_preview 同步）。
    pub(super) fn open_preview_window(&mut self, cx: &mut Context<Self>) {
        if self
            .preview_win
            .as_ref()
            .and_then(|w| w.upgrade())
            .is_some()
        {
            self.status = "独立预览窗口已打开".into();
            cx.notify();
            return;
        }
        let custom = self.effective_custom();
        let props = self.preview_props(custom);
        let task = cx.open_window(gpui_kit::WindowOptions::default(), move |_window, cx| {
            cx.new(|cx| PreviewWindowRoot::new(props.clone(), cx))
        });
        // open_window 回 Task：完成后进弱句柄（窗口关闭自然失效）
        let weak_ws = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| {
            let r = task.await;
            cx.update(|cx| {
                if let Some(ws) = weak_ws.upgrade() {
                    ws.update(cx, |t, cx| {
                        match r {
                            Ok(h) => {
                                t.preview_win = h.entity(cx).ok().map(|e| e.downgrade());
                                t.status = "独立预览窗口已打开（随工作台同步）".into();
                            }
                            Err(e) => t.status = format!("预览窗口失败：{e}").into(),
                        }
                        cx.notify();
                    });
                }
            });
        })
        .detach();
        self.status = "独立预览窗口…".into();
        cx.notify();
    }
}
