//! 预览纹理元素：自带布局尺寸的 `RenderImage` 显示。
//!
//! GPUI 的 `Img` 元素在 `ImageSource::Render` 路径下对显式 `w/h` 的解析不可靠
//! （高度被容器拉满；阶段 4.2a 实测）。此元素把布局尺寸完全自控：
//! `request_layout` 给确定尺寸，`paint` 直接 `paint_image` 铺满自身盒子
//! （调用方保证盒子宽高比与纹理一致，即无畸变）。

use std::sync::{Arc, Mutex};

use gpui_kit::{
    px, App, Bounds, Corners, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, Point, RenderImage, Style, Window,
};

/// 预览纹理元素。
pub struct PreviewImage {
    id: ElementId,
    data: Arc<RenderImage>,
    width: Pixels,
    height: Pixels,
    /// 纹理子矩形裁切（px 纹素；`None` = 整图）。
    src: Option<(u32, u32, u32, u32)>,
    /// paint 时回写元素窗口原点（宿主导屏鼠标 → 纹理坐标用）。
    origin_out: Option<Arc<Mutex<Option<Point<Pixels>>>>>,
    /// 绘制圆角（纹理四角遮罩；画板风格）。
    corners: Corners<Pixels>,
}

impl PreviewImage {
    pub fn new(
        id: impl Into<ElementId>,
        data: Arc<RenderImage>,
        width: Pixels,
        height: Pixels,
    ) -> Self {
        Self {
            id: id.into(),
            data,
            width,
            height,
            src: None,
            origin_out: None,
            corners: Corners::all(px(0.)),
        }
    }

    /// 只显示纹理的 `(x, y, w, h)` 子矩形（舞台键盘取景）。
    pub fn src(mut self, rect: (u32, u32, u32, u32)) -> Self {
        self.src = Some(rect);
        self
    }

    /// paint 时把元素窗口原点写入共享单元（交互坐标换算）。
    pub fn origin_out(mut self, cell: Arc<Mutex<Option<Point<Pixels>>>>) -> Self {
        self.origin_out = Some(cell);
        self
    }

    /// 四角圆角（px）。
    pub fn rounded(mut self, radius: Pixels) -> Self {
        self.corners = Corners::all(radius);
        self
    }

    /// 有裁切框才应用（`Option` 透传）。
    pub fn maybe_src(mut self, rect: Option<(u32, u32, u32, u32)>) -> Self {
        if let Some(r) = rect {
            self.src = Some(r);
        }
        self
    }
}

impl Element for PreviewImage {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = self.width.into();
        style.size.height = self.height.into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        _cx: &mut App,
    ) {
        if let Some(cell) = &self.origin_out {
            if let Ok(mut g) = cell.lock() {
                *g = Some(bounds.origin);
            }
        }
        // 盒子与目标区域同比例（调用方 fit）。子矩形裁切：`paint_image` 的
        // image_bounds 是「整图的虚拟摆放」——把 src 子矩形放大映射到 bounds，
        // 引擎按比率取子块（sub_tile）。
        let image_bounds = match self.src {
            Some((sx, sy, sw, sh)) if sw > 0 && sh > 0 => {
                let kx = f32::from(bounds.size.width) / sw as f32;
                let ky = f32::from(bounds.size.height) / sh as f32;
                let tex = self.data.size(0);
                gpui_kit::Bounds::new(
                    gpui_kit::point(
                        bounds.origin.x - px(sx as f32 * kx),
                        bounds.origin.y - px(sy as f32 * ky),
                    ),
                    gpui_kit::size(px(tex.width.0 as f32 * kx), px(tex.height.0 as f32 * ky)),
                )
            }
            _ => bounds,
        };
        if window
            .paint_image(
                bounds,
                image_bounds,
                self.corners,
                self.data.clone(),
                0,
                false,
            )
            .is_err()
        {
            // 纹理上传失败：跳过本帧（下帧重试）
        }
    }
}
