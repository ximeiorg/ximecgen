//! 组件入参（计划 §3.9）：声明式 props，父页面只改 props，不碰纹理/命中细节。

use xime_keyboard_core::interaction::PreviewMode;
use xime_keyboard_core::{DarkMode, DeviceProfile, PreviewBackdrop, ShiftState};

/// 舞台缩放策略（**仅显示层**；不进 `view_changed`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewZoom {
    /// 适应容器（容器查询等比缩放居中）。
    #[default]
    Fit,
    /// 100%（1 纹素 = 1 显示 px；超出滚动）。
    Actual,
}

/// 设备档 → 舞台 dp 尺寸（预览档约定；渲染 scale 由 props.scale 定）。
pub fn device_dims(d: DeviceProfile) -> (f32, f32) {
    match d {
        DeviceProfile::PhonePortrait => (360., 640.),
        DeviceProfile::PhoneLandscape => (640., 360.),
        DeviceProfile::Tablet => (800., 1280.),
        DeviceProfile::FloatingWindow => (420., 320.),
    }
}

/// 舞台取景方式（**仅显示层**：纹理子矩形裁切，不触发重渲染）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewFit {
    /// 整设备框（360×640dp 手机屏：候选区 + 键盘）。
    Device,
    /// 键盘裁切（默认；键区 hit_rect 联合，横舞台下占满宽度）。
    #[default]
    Keyboard,
}

/// `KeyboardPreview` 入参集合。
///
/// 配置侧（`custom` + `target`）变化触发 resolve + 场景重建；视图侧（设备/明暗/
/// section/scale 等）变化只重建场景；其余字段透传给渲染上下文。
#[derive(Debug, Clone)]
pub struct PreviewProps {
    /// `xime.custom.yaml` 文本（空 = 无配置，由宿主决定占位）。
    pub custom: String,
    /// 目标 Xime 版本（`None`/`"latest"` = 跟随最新）。
    pub target: Option<String>,
    // ―― 视图侧 ――
    pub device: DeviceProfile,
    /// 舞台宽（dp）。
    pub width_dp: f32,
    /// 舞台高（dp）。
    pub height_dp: f32,
    /// 设备缩放（dp → px）。
    pub scale: f32,
    pub dark: DarkMode,
    /// 当前键盘 section（qwerty/number/common_symbols/t9/…）。
    pub section: String,
    /// 交互模式。
    pub mode: PreviewMode,
    /// 配色方案名（`color_schemes` 键；`None` = 默认）。
    pub scheme: Option<String>,
    pub is_ascii: bool,
    pub shift: ShiftState,
    /// 候选栏内容（`None` = 场景默认）。
    pub candidates: Option<Vec<String>>,
    /// 字体文件（宿主扫描后传入：工程 `assets/fonts` 或回退目录）。
    /// 渲染环境空库起步，由共享渲染器保证确定性；变化时重置环境重载。
    pub font_files: Vec<std::path::PathBuf>,
    /// 舞台取景（键盘裁切 / 整设备框）。不进 `view_changed`：显示层切换。
    pub fit: PreviewFit,
    /// 舞台缩放（适应 / 100%）。不进 `view_changed`：显示层切换。
    pub zoom: PreviewZoom,
    /// 面板 back 键返回的宿主 section（机器选项；缺省 qwerty）。
    pub home_section: String,
    /// 玻璃态预览模拟 backdrop。
    pub backdrop: PreviewBackdrop,
    /// 工程资源根（图片 `themes/` 等相对路径解析；None = 不加载工程图片）。
    pub asset_root: Option<std::path::PathBuf>,
    /// 资源版本（资源增删改/替换后递增 → 重置 env/缓存并重载字体/图片）。
    pub asset_rev: u64,
}

impl Default for PreviewProps {
    fn default() -> Self {
        Self {
            custom: String::new(),
            target: None,
            device: DeviceProfile::PhonePortrait,
            width_dp: 360.,
            height_dp: 640.,
            scale: 2.,
            dark: DarkMode::FollowSystem,
            section: "qwerty".into(),
            mode: PreviewMode::default(),
            scheme: None,
            is_ascii: false,
            shift: ShiftState::Off,
            candidates: None,
            font_files: Vec::new(),
            fit: PreviewFit::default(),
            zoom: PreviewZoom::default(),
            home_section: "qwerty".into(),
            backdrop: PreviewBackdrop::None,
            asset_root: None,
            asset_rev: 0,
        }
    }
}

impl PreviewProps {
    /// 渲染相关字段是否变化（不含 `custom`/`target`，配置变化总是重建）。
    pub fn view_changed(&self, other: &Self) -> bool {
        self.device != other.device
            || self.width_dp != other.width_dp
            || self.height_dp != other.height_dp
            || self.scale != other.scale
            || self.dark != other.dark
            || self.section != other.section
            || self.mode != other.mode
            || self.scheme != other.scheme
            || self.is_ascii != other.is_ascii
            || self.shift != other.shift
            || self.candidates != other.candidates
            || self.font_files != other.font_files
            || self.home_section != other.home_section
            || self.backdrop != other.backdrop
            || self.asset_root != other.asset_root
            || self.asset_rev != other.asset_rev
    }
}
