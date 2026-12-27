# apps/desktop（阶段 4；骨架已挂 workspace）

GPUI Kit 1.1.0 桌面应用（macOS / Windows / Linux；统一 GPUI Web 视阶段 0.5 spike 结论）。

- 三栏工作台：模板库 / 我的工程 / 资源 + 预览舞台（`xime-keyboard-gpui::KeyboardPreview`）+ 检查器（常规 / 配色 / 外观 / 布局手势 / 版本校验 / 原始 YAML）。
- macOS 外壳：`TitleBar`（原生交通灯 + 文档标题）+ 原生菜单栏（文件/视图动作）+ Segmented 页签 + sidebar 底色。
- 工程模型：`xime.custom.yaml` + 资源目录 + `.ximecgen/project.toml`（元数据不进导出）。
- 平台能力统一走 `PlatformServices` 接口（文件/存储/剪贴板/通知/字体/下载），为统一 GPUI Web 预留。

设计详见 `docs/refactor-plan.md` §3.4 / §3.10，任务见 `docs/TODO.md` 阶段 4。

## 现状（4.2a 静态渲染 + macOS 外壳）

- `src/main.rs`：窗口（`TitleBar::window_options()`：透明系统 titlebar + 交通灯定位 +
  应用接管拖拽）+ `Workspace` 根实体。
- `src/app.rs`：`h_resizable` 三栏（拖宽/折叠/记忆）+ `TitleBar`（文档标题/未保存 ●、
  版本 Select、左右栏折叠开关）+ 原生菜单栏接线（`register_menu_actions`）+ 左栏模板列表
  （Segmented 页签 + 卡片套用）+ 预览舞台（固定选择模式：点按选键定位配置）+ 检查器
  （Segmented 页签，常规内容）+ 状态栏。
- `src/menu.rs`：9 个单元动作（`Action` derive）+ 文件/视图菜单 + `bind_keys` 快捷键
  （上下文 "Workspace"）。
- `src/state.rs`：工程模型（`load_project` / `save_project`）、页签与模板卡片数据、
  `ValidationSummary`。
- `src/ui.rs`：设计令牌——品牌渐变/徽标（135° 0x7828C8→0x006FEE）、语义色
  （ok 0x17C964 / warn 0xF5A524 / err 0xE04F4F）、`kbd_chip` 键帽、`dialog_header`、
  `scrim_opacity`（0.45）、`form_section_title` 强调条分区头；桌面各渲染面共用。
- `src/app/formui.rs`：表单渲染内核——描述符驱动的字段行（Text/Number/Boolean/
  Select/Color/Pointer…）、`cfg_display()`（基座 ∪ custom 深合并仅供显示，写回走
  custom 覆盖语义）、自绘无级调色盘 `color_widget`（色块触发器 + Popover + 饱和/
  明度 2D 面 + hue 条 + featured 常用色；`ColorPickerState` 只作值容器）、
  动态配色方案只读渲染。

GPUI Kit API 要点（踩坑记录）：

- 根导出 `gpui_kit::*`：`div`/`px`/`rems`/`ParentElement`/`Render` 等；`Context` 需显式导入。
- 主题：`gpui_kit::component::theme::Theme::global(cx).colors`（`ThemeColor` 字段为 `Hsla`，可直接拷贝）；
  sidebar 系有 `sidebar`/`sidebar_accent`/`sidebar_border`/`sidebar_foreground`，titlebar 有
  `title_bar`/`title_bar_border`。
- 样式方法：`gpui_kit::base::StyledExt`（`font_semibold`/`text_sm` 等）+ gpui `Styled`；
  `when` 需要 `gpui_kit::prelude::FluentBuilder`。
- 滚动：裸 `Div` 无 `overflow_y_scroll`（在 `Stateful<E>` 上）；用
  `gpui_kit::component::scroll::ScrollableElement::overflow_y_scrollbar()`。
- 可拖宽分栏：`gpui_kit::base::h_resizable(id)` + `resizable_panel()`（`.visible()` 折叠、
  `.size()`/`.fixed()`/`.size_range()`）；**Group 高度是内容驱动（auto）**——不显式 `.size(h)`
  会撑爆子级约束（预览 fit 失效），用外层 `container_query` 取确定高度传入；
  宽度随窗口 keyed state 自动记忆。
- 点击：`Div` 用 `InteractiveElement::on_mouse_down(MouseButton::Left, |_, _, cx: &mut App|)`；
  `Button::new(id).label(..).on_click(|_, _, cx: &mut App|)`（回调是 App，经 weak 实体回视图）；
  图标按钮 `.ghost().icon(Icon::new(IconName::PanelLeft))`（无 label 自动 icon-only）。
- Segmented 页签：`component::tab::{Tab, TabBar}`，`TabBar::new(id).segmented()
  .selected_index(n).child(Tab::new().label(..).on_click(..))`（每 Tab 闭包回调，无事件流）。
- TitleBar：`component::TitleBar`（顶层再导出）——`TitleBar::new().child(leading).child(trailing)`；
  窗口选项以 `TitleBar::window_options()` 为基（`appears_transparent` + 交通灯 (9,9) +
  `app_owns_titlebar_drag`）；macOS 交通灯是系统的，左侧自动留 80px；自带拖窗/双击 zoom。
- 菜单栏：`cx.set_menus([Menu::new(..).items([MenuItem::action(..)])])` + `cx.bind_keys`
  （`KeyBinding::new("cmd-n", action, Some("Workspace"))` 提供等位与触发）。动作 =
  `#[derive(gpui_kit::Action)]` 单元结构体（`Result` 是 gpui 再导出的 anyhow::Result）。
  点击分发：菜单 → `App::dispatch_action` → 焦点节点冒泡 → `AppContext::on_action`
  全局监听收 `Fn(&A, &mut App)`。注意 `Context<T>`（ViewContext）**固有** `on_action`
  （元素级，paint 期注册）会遮蔽 App 级——`let app: &mut App = cx;` 显式取
  （`Context` Deref → App）。根实体上下文名 = 类型名 "Workspace"。
- 下拉：`component::select::{Select, SelectState, SelectEvent}`，delegate 直接用
  `Vec<String>`；`cx.subscribe(&state, ...)` 收 `SelectEvent::Confirm(Option<String>)`。
- 异步回主线程：`Context::spawn` 是 `AsyncFnOnce(Weak, &mut AsyncApp)` RPITIT 形态，
  闭包参数推不出来；用 `gpui_kit::App::spawn(cx, async move |cx| {...}).detach()`
  异步闭包（`AsyncApp::update` 回 App）。文件对话框：`cx.prompt_for_paths(PathPromptOptions)`
  → `oneshot::Receiver<Result<Option<Vec<PathBuf>>>>`（注意双层 Result：Canceled + picker）。
- 快捷键派发：keymap 从**聚焦节点**起派——无聚焦输入时 ⌘Q 等不进上下文；根视图
  `cx.focus_handle()`（无参）+ render `.track_focus(&focus)` + 启动 `window.focus` 解决。
- 窗口关闭拦截：`window.on_window_should_close(cx, |_, cx| -> bool)`（false = 不关）；
  确认卡片「不保存退出」需 `force_quit` 标志放行（`cx.quit()` 也会走平台关闭）。
- 菜单栏「退出」由平台自动带 ⌘Q 键位等价（`MenuItem` 无需 os_action）；嵌套
  `on_mouse_down` 阻止冒泡用 `cx.stop_propagation()`（App 方法，不是事件方法）。
- 合成点击测试（无 bundle 的 `cargo run` 进程 `NSRunningApplication.activate` 抬不起
  窗口）：`osascript -e 'tell application "System Events" to set frontmost of process
  "ximecgen-desktop" to true'` + `CGEvent(mouseEventSource:mouseType:mouseCursorPosition:
  mouseButton:)`（Swift 里 mouse init 的标签是 `mouseType`，非 `mouseEventType`）。

## 启动屏与模板卡片

- 模板库是**应用入口**（`Screen::Start`）：卡片网格 + 最近工程 + 打开工程；点模板
  → 套用 custom → 进工作台。左栏只留「我的工程 / 资源」。
- 预览图：内嵌快照（`include_dir!`）`file_bytes` → `image` 解码 → **竖屏截图裁底部
  键区**（整屏截图上部是状态栏；按卡片 252:140 纵横比裁底）→ `RenderImage` →
  `PreviewImage` 显示（无 position 锚点问题，源头裁好）。

## 预览显示（`xime-keyboard-gpui`）踩坑

- GPUI `Img` 在 `ImageSource::Render` 路径**不遵守显式 `w/h`**（盒高被容器拉满，
  绝对定位/flex 均无效）；自绘 `PreviewImage` 元素：`request_layout` 给确定尺寸 +
  `paint` 直接 `window.paint_image` 铺满（`Corners::all(px(0.))`）。子矩形取景：
  `paint_image` 的 `image_bounds` 是「整图的虚拟摆放」，按比率取子块。
- 键盘舞台高度是**核心布局约定**（layout-geometry §键盘高度）：`build_scene`
  行布局只摊 `min(剩余高, 35%/25% 屏高)`——曾因摊满屏导致键帽 32×158dp 的
  「严重变形」；舞台「设备框/键盘」裁切是显示层（`PreviewFit`），不重渲染。
- `RenderEnv::default()` 是**空字体库**（渲染确定性设计）——宿主必须显式加载
  （`PreviewProps::font_files`；工程 `assets/fonts`，无工程回退仓库根，dev 路径
  `CARGO_MANIFEST_DIR/../..`）；字体集合变化时组件重置 env 重载。
- 容器查询 fit：`container_query` 闭包要求 `'static`——元素先在闭包外构建、克隆
  `Arc<RenderImage>` 进闭包。

## 导入/导出与撤销（4.1d）

- 撤销栈语义：`mutate_custom` 只归**编辑器改字/模板套用**；导入/打开/新建是
  **定界操作**（整份替换，xly 还落盘资源）——直接赋值 + `undo/redo.clear()`。
- 异步对话框回调（`prompt_directory`）要求 `'static` → 参数放宽成 `FnOnce` +
  闭包 move 捕获（`&str` 参数在回调里失效）。
- 拖放：`div::on_drop::<FileDropEvent>`（paint 期注册；`FileDropEvent` 由
  `gpui_kit` 再导出；`Entered` 存路径、`Submit` 消费——`ExternalPaths` 是
  `SmallVec` 新type，`.0` 取内层）。
- 菜单项键位等价由 keymap 绑定自动派生显示（编辑菜单 ⌘Z/⇧⌘Z）；
  `MenuItem::action` 无需 os_action。
- 合成按键 E2E 的坑：**raise 是抢用户焦点**——`frontmost` 被终端抢回多半是
  用户在正常用机；`winid` 按窗口名取首个匹配，NSOpenPanel 打开时会抓到面板
  窗口而非主窗口（截图内容对不上时序）。

## 模板套用与资源（4.1d 追加）

- 点模板 = **建目录工程**（统一，不论有无资源）：对话框 → custom + 资源落盘
  （`Template.assets` 是快照相对路径 `Vec<String>`，
  `builtin_library().file_bytes(rel)` 取字节）→ `apply_open`。0 资源模板走
  内存套用 = 孤儿未保存态，迟早还要 ⌘S 选目录，不如一开始就选。
- **目录对话框两型**：建目录（新建工程/模板/xly 解包）用 `prompt_for_new_path`
  （NSSavePanel：**输入目录名** + 选父目录，应用 `create_dir_all`；默认名 =
  模板 id / 文件名 stem / `new-project`；基目录 = 当前工程父目录 > HOME）；
  选已有目录（打开工程/另存目标）用 `prompt_for_paths`（NSOpenPanel）。
- `apply_open` 必设 `screen = Workbench`（否则启动屏「打开工程…」切不过去；
  此前 Workbench 唯一构造点在旧 use_template 里——dead_code 告警暴露的）。
- 资源页签直接渲染期同步扫（`xime_layouts::check_resources(root, custom)`，
  目录小；custom 解析失败退化纯扫描）。删除相对路径防穿越从严校验。
- `RecentEntry` schema：`{version, entries:[{dir,name,target}]}`（不是裸数组）。

## 舞台交互接线（4.2b 追加）

- **鼠标坐标**：`MouseDownEvent::position` 是**窗口坐标**（不是元素局部）。
  解法 = `PreviewImage::origin_out(Arc<Mutex<Option<Point<Pixels>>>>)`——
  `paint` 每帧回写元素 bounds.origin，鼠标处理器 `pos - origin` 得图像局部，
  再经 裁切框/crop 偏移/fit 比例/设备 scale 反推 dp 喂状态机。
- **指针捕获**：gpui-fast 有 `window.capture_pointer(HitboxId)` 但 `HitboxId`
  只在内部 GroupHitboxes 机制里流转（拿不到自己 div 的）。替代 = **捕获层**：
  `pressing` 期间盖一层全舞台透明 `absolute inset-0` div 接 move/up——
  滑出图像不丢事件；up 丢失由 Tick 任务 5s 自愈兜底。
- **长按 Tick**：后台任务 16ms `executor.timer` 循环（`BackgroundExecutor`
  Clone + timer），std mpsc 发送、前台 `App::spawn` 任务 **try_recv 轮询**
  （std 阻塞 recv 会卡执行器）；`stop: Arc<AtomicBool>` 抬起即停。
- **overlay 合成**：`render_overlay`（透明底、场景同尺寸）独立位图叠在基础帧
  上——交互只重栅格化 overlay 图元不重绘整场景；Active 高亮（选中键/Shift）
  core 只报 key_states，高亮图元由组件 `overlay_nodes()` 合成（单测覆盖）。
- 方法陷阱：`on_mouse_move` **不收 button 参数**（`on_mouse_down/up` 收）；
  `overflow_x_scrollbar()` 返回 `Scrollable<Div>` 非 Div（x/y 链式会断，
  嵌套包）；`InteractiveElement` trait 要在 scope 才有 `on_mouse_down`；
  `RenderImage::new` 吃 `Vec<Frame>`（`RgbaImage` 要 `Frame::new` 包一层）。
- 机器接线三 API（core 新增）：`pressing()`（Tick 门控）、`set_state()`
  （场景重建承接输出/Shift/选中——`InteractionMachine::new` 是全新状态）、
  `take_commands()`（宿主消费后清零；`handle` 返回值不动）。
- **commands → 视图联动别自改 props**：`consume_frame` 里先改 `self.props.section`
  再 `set_props(同样的 props)` → `view_changed` 对比自己永远 false，重建不触发
  （面板切换后场景不动）。要收集进「新 props」再 set_props。
- **overlay 位图必须同裁切框**：overlay 是整张场景尺寸的透明位图，叠层不挂
  `.src(crop)` 会被压进键盘裁切盒——按压高亮错位到别的键上。
- `Modifiers` 的 Cmd 键字段叫 **`platform`**（不是 `command`——那是构造 Associated
  fn）；div 手势回调里 `cx` 是 `&mut App`，升级实体走 `weak.upgrade().update(cx, …)`
  （`cx.update` 是 private）。
- **role/aria 要 `Stateful<Div>`**：`StatefulInteractiveElement` 只对带 `.id()` 的
  div 实现——无 id 的 Div 没有 `.role()/.aria_label()`。
- `cx.open_window` 回 **`Task<Result<WindowHandle>>`**（不是即时 Result）——
  `App::spawn` 里 await 完成后进弱句柄。

## 检查器表单/编辑器批（4.3）踩坑

- **表单引擎**（`form.rs`）：descriptor → 渲染 → Enter/失焦提交（`InputEvent::Blur`
  有发）；输入框懒建 + `window.subscribe` 的 **`Subscription` 必须持有**（drop 即
  退订）；非聚焦时才 `set_value` 同步显示（聚焦打断输入）。
- `overflow_y_scrollbar()` 返回 **`Scrollable<Div>`**（老坑）——要 Div 返回值就
  把滚动放进 `.child(div()...overflow_y_scrollbar()...)`。
- **代码编辑器**：`EditorState::new(window, cx).language("yaml")`（syntect 内建
  yaml 高亮 + 行号）；`TextareaState` 是普通多行（无语言）。订阅 Change 提交 +
  1.5s 会话合并撤销项；外部改动（表单/撤销）清会话标记。
- `on_mouse_down` 闭包里没 Window：格式化/清空这类要 `set_value` 的动作走
  `*_pending` 标志，render 有 Window 时消费（同 `palette_focus_pending`）。
- `EditorState`/`InputState` 的 `set_value` 签名带 `window`——`new()` 里的
  subscribe 闭包拿不到（非 'static），清空输入框做不了就不做（保留旧值）。
- 表单提交空输入 = 删 pointer（回退基座默认）；写回统一
  `apply_set`（自动建对象/数组容器）→ `value_to_yaml` → `mutate_custom`。
- 校验预览门控：`effective_custom()` 解析失败喂上次有效文本——预览错误不再
  吞画面，错误明细在校验页签看。
- `ValidationSummary` 加 `issues/notes` 明细后 derive Copy 失效（两处
  `match self.validation` 改 `&self.validation`）。
- rows 三形态（数组行/对象行 `{keys,align,width}`/标量行）统一
  `row_keys_mut` 升级容器；合并键组 = 嵌套数组元素，chip 显示为拼接 id。
- **app.rs 模块化**（拆出 `src/app/` 子模块）：子模块是 `Workspace` 的分区
  `impl`——Rust 隐私是「定义模块 + 后代」，**子模块直接可见父模块私有字段**
  （不必改 pub）；反向（父/兄弟调子模块方法）要 **`pub(super)`**（private fn
  在子模块里对外不可见）。每文件 `use super::*;` 吃父模块的 use 绑定。
- **页面路由**（`app/router.rs`）：底页 `Page::{Start, Workbench}` + 覆盖层
  栈 `Vec<Overlay>`（Confirm/TemplateDetail(i)/Palette/Settings/Export/
  Matrix/Recovery/About/Shortcuts）。替掉原先的 `screen` + 7 个并列布尔：
  `open_overlay` 同类置顶不重复、`close_overlay` 按类别移除、Esc 调
  `router.escape()` 弹栈顶（Confirm/Recovery 不可随手 Esc）、render 按栈序
  叠放（打开顺序即 z 序）。`pending`/`recovery` 数据仍在字段，栈只管开着哪些页。
- SetPanel/ascii/Shift 联动 = 机器 commands → 组件改 props → `set_props`
  触发场景重建 → `apply` 重建机器（`set_state` 承接）——命令副作用与场景
  重建经帧 diff 单飞收敛，不闪（旧帧保留到新产品回来）。

## 运行

```bash
cargo run -p ximecgen-desktop
```

macOS 上 `.cargo/config.toml` 配置了 `scripts/cargo-runner-macos.sh`：`cargo run` 会先把
二进制封装成 `Xime Config Generator.app`（复制 `packaging/icons/ximecgen.icns` 与
Info.plist）再执行，Dock/⌘Tab 才能显示新应用图标；`xcg` 与测试二进制直接透传执行。

## 审查修正批（2026-12）

- **校验器真相源**：`validator.rs` re-export `gesture.rs` 的 `GESTURE_ACTIONS/COMMAND_VALUES/SWITCH_ROUTE_VALUES`
  （原先 validator 自己维护一份过期列表：合法动作/命令会被报「未知…该手势将只显示不执行」）；
  验证合法字段白名单改为按段遍历非全局对象段（含自定义段 / `*_tablet` / 面板）。
- **描述符占位**：`get_field_descriptors()` 里 `{id}/{section}/{key}/{name}` 段匹配用
  `parser::descriptor_for_path`；GUI 表单只渲染 `{id}`（配色方案替换），其余占位由
  布局/动作分区自绘（`render_form_sections` 跳过含 `{` 的非 `{id}` 路径）。
- **GUI 键盘背景块原先写错路径**（`keyboard/background/type/color/colors/image`，
  `keyboard.background` 实际只有 alpha/alpha_dark/blur_radius/corner_radius）——
  改为 descriptors 渲染 `keyboard.background`；`BackgroundConfig` 块改挂到方案
  `color_schemes.<id>/{keyboard_background,key_background,candidate_bar_background}`。
- 布局分区补：段 `type/schemas/button_layout/side_symbols`、面板/T9 侧列
  `layout.left/right`（chips + ＋添加 → 新键输入 Enter 追加）、断内 keys chips
  （面板/T9 键不在 rows 里也可选）、`keyboard.actions` 预设管理块、手势槽加
  `use`/`composition`。
- 预览：`keyboard.background.blur_radius` 接入背景节点（box_blur 不再是死代码）；
  玻璃判定 `key.alpha < 100 || key.alpha_dark < 100`；桌面 `preview_props` 给
  `candidates` 静态示例（候选栏此前不渲染）。
- CLI：`CliError` 可带 `data: Option<Box<Value>>`（失败信封保留结构化明细，
  Box 控 Err 体积过 clippy）；`doc validate` 失败带 errors/warnings。

## 审查修正批（2026-12 第二批）

- **预览调度**：`set_props` 改 16ms 防抖/帧合并（`render_gen` 代际，只让最后一次触发
  `request_render`）；`build_render` 带 `RenderCache`（层哈希命中复用；字体变更
  `invalidate`）；`KeyboardPreview::render_now()` 给独立窗口初始加载（此前
  `new()` 后无 props 变化则永不渲染）。
- **overlay 合成修正**：`request_overlay` 之前只拿 `overlay_nodes()` 判空、实际渲染
  `frame.overlays` → Active 选中高亮从未画出。新增 `render_overlay_nodes(scene, nodes, env)`
  渲染组件合成节点；按压缩放动画（`AnimSpec.scale`）按进度缩放 press overlay 矩形。
- `ImageCache` 有界 LRU（`IMAGE_CACHE_LIMIT=24`）。
- 桌面 4.1 补齐：工程树头右键菜单（`ContextMenuExt` + `PopupMenu`/`PopupMenuItem`）、
  设置「默认设备」、命令面板设备/明暗/输出区命令、标题栏目标版本 ⓘ tooltip（`Button::tooltip`）。
- CLI：`project format/save`、`tools completions bash|zsh|fish`、`bundle <dir> --out <dir|.xly>`；
  `doc validate` 带 `resources`/`compat`；`template show` 带 `requiredFeatures`。
