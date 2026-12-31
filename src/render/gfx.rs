//! GDI / GDI+ 绘制原语、文本与字形。

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr;
use std::sync::OnceLock;
use winapi::ctypes::c_void;
use winapi::shared::windef::{HDC, HGDIOBJ, RECT, SIZE};
use winapi::um::wingdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, GetGlyphIndicesW, GetGlyphOutlineW,
    GetTextExtentPoint32W, GetTextFaceW, GetTextMetricsW, SelectObject, SetBkMode, SetTextColor,
    TextOutW, SaveDC, RestoreDC, IntersectClipRect, FIXED, GDI_ERROR, GGO_METRICS, GLYPHMETRICS,
    MAT2, TEXTMETRICW,
};
use winapi::um::winuser::{DrawTextW, FillRect, GetDC, ReleaseDC, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER};

// ---------------------------------------------------------------------------
// GDI+ flat API
// ---------------------------------------------------------------------------
#[repr(C)]
pub(crate) struct GpStartupInput {
    pub(crate) version: u32,
    pub(crate) debug_event_callback: *mut c_void,
    pub(crate) suppress_background_thread: i32,
    pub(crate) suppress_external_codecs: i32,
}

#[link(name = "gdiplus")]
extern "system" {
    pub(crate) fn GdiplusStartup(token: *mut usize, input: *const GpStartupInput, output: *mut c_void) -> i32;
    pub(crate) fn GdiplusShutdown(token: usize);
    pub(crate) fn GdipCreateFromHDC(hdc: HDC, g: *mut *mut c_void) -> i32;
    pub(crate) fn GdipDeleteGraphics(g: *mut c_void) -> i32;
    /// 把 GDI+ 的批处理命令立刻落到 DC 上。GDI+ 与 GDI 混用同一个 HDC 时**必须**在
    /// 画 GDI 文字之前调用，否则后画的 `TextOutW` 会被稍后才真正执行的填充覆盖掉。
    pub(crate) fn GdipFlush(g: *mut c_void, options: i32) -> i32;
    pub(crate) fn GdipSetSmoothingMode(g: *mut c_void, mode: i32) -> i32;
    pub(crate) fn GdipSetPixelOffsetMode(g: *mut c_void, mode: i32) -> i32;
    pub(crate) fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
    pub(crate) fn GdipFillRectangle(g: *mut c_void, brush: *mut c_void,
                                    x: f32, y: f32, w: f32, h: f32) -> i32;
pub(crate) fn GdipDeleteBrush(brush: *mut c_void) -> i32;
    pub(crate) fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
    pub(crate) fn GdipSetPenLineJoin(pen: *mut c_void, join: i32) -> i32;
    pub(crate) fn GdipDeletePen(pen: *mut c_void) -> i32;
    pub(crate) fn GdipCreatePath(mode: i32, path: *mut *mut c_void) -> i32;
    pub(crate) fn GdipAddPathArc(path: *mut c_void, x: f32, y: f32, w: f32, h: f32,
                      start: f32, sweep: f32) -> i32;
    pub(crate) fn GdipAddPathLine(path: *mut c_void, x1: f32, y1: f32, x2: f32, y2: f32) -> i32;
    pub(crate) fn GdipClosePathFigure(path: *mut c_void) -> i32;
    pub(crate) fn GdipFillPath(g: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32;
    pub(crate) fn GdipDeletePath(path: *mut c_void) -> i32;
    pub(crate) fn GdipSetClipRect(g: *mut c_void, x: f32, y: f32, w: f32, h: f32, combine: i32) -> i32;
    pub(crate) fn GdipSetClipPath(g: *mut c_void, path: *mut c_void, combine: i32) -> i32;
    pub(crate) fn GdipResetClip(g: *mut c_void) -> i32;
    pub(crate) fn GdipSaveGraphics(g: *mut c_void, state: *mut u32) -> i32;
    pub(crate) fn GdipRestoreGraphics(g: *mut c_void, state: u32) -> i32;
    // procedural texture
    pub(crate) fn GdipDisposeImage(image: *mut c_void) -> i32;
    pub(crate) fn GdipDrawImageRectRect(g: *mut c_void, image: *mut c_void,
                             dx: f32, dy: f32, dw: f32, dh: f32,
                             sx: f32, sy: f32, sw: f32, sh: f32,
                             src_unit: i32, attrs: *mut c_void,
                             callback: *mut c_void, data: *mut c_void) -> i32;
    // Stage 5: alpha text, clipping, flat background
    pub(crate) fn GdipSetInterpolationMode(g: *mut c_void, mode: i32) -> i32;
    pub(crate) fn GdipDrawPath(g: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32;
    /// 世界变换：首页 Hero 封面按设计稿 `transform:rotate(4deg)` 倾斜。
    /// 只影响 GDI+ 图元，不影响 GDI 文字；用完必须 `GdipResetWorldTransform`。
    pub(crate) fn GdipTranslateWorldTransform(g: *mut c_void, dx: f32, dy: f32, order: i32) -> i32;
    pub(crate) fn GdipScaleWorldTransform(g: *mut c_void, sx: f32, sy: f32, order: i32) -> i32;
    pub(crate) fn GdipResetWorldTransform(g: *mut c_void) -> i32;
    pub(crate) fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, format: i32,
                                 scan0: *mut u8, bitmap: *mut *mut c_void) -> i32;
    // 纹理画刷：用「填充」代替「裁剪」来画圆角封面。
    // GDI+ 的 SetClipPath 是硬裁剪，不抗锯齿，圆角永远带齿；
    // 而 FillPath 走 SmoothingMode，填充出来的圆角边缘才是真正平滑的。
    // 带目标矩形的重载 = 把整张图缩放映射到 (x,y,w,h)，缩放质量跟 InterpolationMode 走。
    pub(crate) fn GdipCreateTexture2(image: *mut c_void, wrap: i32,
                                     x: f32, y: f32, w: f32, h: f32,
                                     brush: *mut *mut c_void) -> i32;
    // 线性渐变画刷：Hero 卡、播放键、选中指示统一走它。
    pub(crate) fn GdipCreateLineBrush(
        point1: *const PointF, point2: *const PointF,
        color1: u32, color2: u32, wrap: i32, brush: *mut *mut c_void,
    ) -> i32;
    pub(crate) fn GdipSetLineWrapMode(brush: *mut c_void, wrap: i32) -> i32;
}

#[repr(C)]
pub(crate) struct PointF {
    pub(crate) x: f32,
    pub(crate) y: f32,
}

/// 线性渐变圆角填充：从 `(x,y)` 到 `(x+w, y+h)`，颜色 `from` → `to`。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fill_round_grad(
    g: *mut c_void, x: f32, y: f32, w: f32, h: f32, r: f32,
    from: u32, to: u32,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let p1 = PointF { x, y };
    let p2 = PointF { x: x + w, y: y + h };
    fill_round_linear(g, x, y, w, h, r, p1, p2, from, to);
}

/// `fill_round_grad` / `fill_round_grad_v` 的共同实现：只差渐变端点。
#[allow(clippy::too_many_arguments)]
unsafe fn fill_round_linear(
    g: *mut c_void, x: f32, y: f32, w: f32, h: f32, r: f32,
    p1: PointF, p2: PointF, from: u32, to: u32,
) {
    let mut brush: *mut c_void = ptr::null_mut();
    if GdipCreateLineBrush(&p1, &p2, from, to, 0, &mut brush) != 0 || brush.is_null() {
        return;
    }
    GdipSetLineWrapMode(brush, 0);
    if r <= 0.01 {
        GdipFillRectangle(g, brush, x, y, w, h);
    } else {
        let path = rounded_path(x, y, w, h, r);
        GdipFillPath(g, brush, path);
        GdipDeletePath(path);
    }
    GdipDeleteBrush(brush);
}

pub(crate) unsafe fn rounded_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut c_void {
    let mut p: *mut c_void = ptr::null_mut();
    GdipCreatePath(0, &mut p);
    let rr = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let d = rr * 2.0;
    if d <= 0.0 {
        GdipAddPathLine(p, x, y, x + w, y);
        GdipAddPathLine(p, x + w, y, x + w, y + h);
        GdipAddPathLine(p, x + w, y + h, x, y + h);
    } else {
        GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
    }
    GdipClosePathFigure(p);
    p
}

// ---------------------------------------------------------------------------
// Drawing primitives
// ---------------------------------------------------------------------------

thread_local! {
    /// 当前帧的 GDI+ Graphics（由 paint 入口绑定），供"画文字前先 flush"使用。
    static CUR_G: Cell<*mut c_void> = const { Cell::new(ptr::null_mut()) };
    /// 页面 / 弹层滑入时的全局逻辑坐标偏移（GDI 出口需要手动加，GDI+ 由世界变换处理）。
    static OFF_X: Cell<f32> = const { Cell::new(0.0) };
    static OFF_Y: Cell<f32> = const { Cell::new(0.0) };
}

pub(crate) fn bind_g(g: *mut c_void) { CUR_G.with(|c| c.set(g)); }
pub(crate) fn set_offset(x: f32, y: f32) {
    OFF_X.with(|c| c.set(x));
    OFF_Y.with(|c| c.set(y));
}
fn offset() -> (f32, f32) {
    (OFF_X.with(|c| c.get()), OFF_Y.with(|c| c.get()))
}

/// 淡入蒙版（§2.3.3 统一动效，原型 v2 pageIn / popIn 的 opacity 0→1）。
///
/// GDI+ 里逐个图元加 alpha 很麻烦，这里换了个思路：内容照常画完，
/// 再用**底色**蒙版盖住它，alpha 随动画推进从满不透明降到 0 —— 视觉上就是
/// 新页面 / 弹层从背景里淡入。零额外依赖、一次填充。
pub(crate) unsafe fn fade_overlay(g: *mut c_void, x: f32, y: f32, w: f32, h: f32, p: f32) {
    if p >= 1.0 || w <= 0.0 || h <= 0.0 {
        return;
    }
    // 完整淡入（不透明度 0→1）：起点 alpha=255 = 纯底色，200ms 内平滑显形；
    // 之前只盖 22% 近乎看不见，页面/弹层切换显得生硬。
    let a = ((1.0 - p).clamp(0.0, 1.0) * 255.0) as u8;
    if a == 0 {
        return;
    }
    fill_round(g, x, y, w, h, 0.0, crate::theme::ga(a, crate::theme::th().bg));
}

thread_local! {
    /// GDI+ 实心画刷按颜色缓存。一屏几百个圆角矩形，以前每次都是 Create + Delete
    /// 一支画刷；颜色种类有限（主题色 + 几档叠层 alpha），缓存后稳态零创建。
    /// 进程退出不回收 —— 与字体缓存同一取舍，数量有界。
    static GP_BRUSH: RefCell<HashMap<u32, *mut c_void>> = RefCell::new(HashMap::new());
    /// GDI 实心画刷同理：页面底色、表头带每帧各一次。
    static GDI_BRUSH: RefCell<HashMap<u32, usize>> = RefCell::new(HashMap::new());
    /// (ARGB, 线宽 bits) → Pen；描边每帧几十次，按颜色/线宽复用并有上限。
    static GP_PEN: RefCell<HashMap<(u32, u32), *mut c_void>> = RefCell::new(HashMap::new());

    }

/// 取一支缓存的 GDI+ 实心画刷（**不要 Delete**：它归缓存所有）。
pub(crate) unsafe fn solid_fill(color: u32) -> *mut c_void {
    GP_BRUSH.with(|c| {
        let mut m = c.borrow_mut();
        if let Some(&b) = m.get(&color) { return b; }
        if m.len() >= 256 {
            for (_, old) in m.drain() {
                if !old.is_null() { GdipDeleteBrush(old); }
            }
        }
        let mut b: *mut c_void = ptr::null_mut();
        if GdipCreateSolidFill(color, &mut b) != 0 || b.is_null() { b = ptr::null_mut(); }
        m.insert(color, b);
        b
    })
}

pub(crate) unsafe fn cached_pen(color: u32, width: f32) -> *mut c_void {
    GP_PEN.with(|c| {
        let mut m = c.borrow_mut();
        let key = (color, width.to_bits());
        if let Some(&p) = m.get(&key) { return p; }
        if m.len() >= 64 {
            for (_, old) in m.drain() { GdipDeletePen(old); }
        }
        let mut p: *mut c_void = ptr::null_mut();
        if GdipCreatePen1(color, width, 2, &mut p) != 0 { p = ptr::null_mut(); }
        m.insert(key, p);
        p
    })
}

/// 取一支缓存的 GDI 画刷（**不要 Delete**）。`FillRect` 用完即还，不持有。
pub(crate) unsafe fn gdi_brush(color: u32) -> usize {
    GDI_BRUSH.with(|c| {
        let mut m = c.borrow_mut();
        if m.len() >= 128 {
            for (_, old) in m.drain() {
                if old != 0 { winapi::um::wingdi::DeleteObject(old as *mut c_void); }
            }
        }
        *m.entry(color).or_insert_with(|| CreateSolidBrush(color) as usize)
    })
}

/// 画 GDI 文字之前调用：把排队的 GDI+ 命令刷到 DC 上，避免文字被后执行的填充盖住。
///
/// 只在"文字"这一侧调用（每帧几十次），而不是每个圆角矩形都刷（每帧几百次）：
/// 前者保证层级正确，后者会把 GDI+ 的批处理打散、滚动掉帧。
pub(crate) unsafe fn flush_gp() {
    let g = CUR_G.with(|c| c.get());
    if !g.is_null() { GdipFlush(g, 0); }
}

/// 竖向渐变填充圆角矩形：Hero / 详情 Banner 的压暗层需要"上透明下变黑"，
/// 用 `fill_round_grad` 的对角渐变会左右不平衡。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fill_round_grad_v(
    g: *mut c_void, x: f32, y: f32, w: f32, h: f32, r: f32,
    top: u32, bottom: u32,
) {
    if w <= 0.0 || h <= 0.0 { return; }
    let p1 = PointF { x, y };
    let p2 = PointF { x, y: y + h };
    fill_round_linear(g, x, y, w, h, r, p1, p2, top, bottom);
}

/// 任意 CSS 角度的两端线性渐变（0° 向上、90° 向右、130° 向右下）。
///
/// 原型 v2 的详情 Banner（`linear-gradient(130deg, A, B)`）与封面占位
/// （`linear-gradient(150deg, cover_top, cover_empty)`）都用它。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fill_round_grad_angle(
    g: *mut c_void, x: f32, y: f32, w: f32, h: f32, r: f32,
    deg: f32, from: u32, to: u32,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let rad = deg.to_radians();
    let (dx, dy) = (rad.sin(), -rad.cos());
    let half = (w * dx.abs() + h * dy.abs()) * 0.5;
    let (cx, cy) = (x + w * 0.5, y + h * 0.5);
    let p1 = PointF { x: cx - dx * half, y: cy - dy * half };
    let p2 = PointF { x: cx + dx * half, y: cy + dy * half };
    fill_round_linear(g, x, y, w, h, r, p1, p2, from, to);
}

pub(crate) unsafe fn fill_round(g: *mut c_void, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32) {
    let b = solid_fill(color);
    if b.is_null() { return; }
    if r <= 0.01 {
        GdipFillRectangle(g, b, x, y, w, h);
        return;
    }
    let p = rounded_path(x, y, w, h, r);
    GdipFillPath(g, b, p);
    GdipDeletePath(p);
}

// ---------------------------------------------------------------------------
// System icon font (Segoe Fluent Icons -> Segoe MDL2 Assets fallback)
//
// 唯一图标入口：GDI 字体绘制。字体族必须“选进 DC 再读回真实族名”，
// 因为 CreateFontW 找不到字体时会静默替换成别的字体。
// ---------------------------------------------------------------------------
thread_local! {
    static ICON_FONTS: RefCell<HashMap<i32, usize>> = RefCell::new(HashMap::new());
    /// 字形墨迹框拟合结果：`(码位, 请求像素)` → 实际绘制字号与墨迹中心。
    static ICON_FIT: RefCell<HashMap<(u16, i32), Option<GlyphFit>>> = RefCell::new(HashMap::new());
}

/// 图标字形的视觉尺寸归一结果。
#[derive(Clone, Copy)]
struct GlyphFit {
    /// 真正用于 `CreateFontW` 的像素字号（按墨迹最大边反推）。
    px: i32,
    /// 字符格原点 → 墨迹中心的偏移（设备像素）。
    center_x: f32,
    center_y: f32,
}

unsafe fn face_available(name: &str) -> bool {
    let hdc = GetDC(ptr::null_mut());
    if hdc.is_null() { return false; }
    let face: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let font = CreateFontW(-16, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
    let mut ok = false;
    if !font.is_null() {
        let old = SelectObject(hdc, font as *mut c_void);
        let mut buf = [0u16; 64];
        let n = GetTextFaceW(hdc, buf.len() as i32, buf.as_mut_ptr());
        if n > 0 {
            let got = String::from_utf16_lossy(&buf[..(n as usize - 1).min(buf.len())]);
            ok = got.eq_ignore_ascii_case(name);
        }
        SelectObject(hdc, old);
        DeleteObject(font as HGDIOBJ);
    }
    ReleaseDC(ptr::null_mut(), hdc);
    ok
}

/// Win11 用 Fluent Icons、Win10 用 MDL2 Assets；都没有时返回 None（不画图标）。
fn icon_face() -> Option<&'static str> {
    static FACE: OnceLock<Option<&'static str>> = OnceLock::new();
    *FACE.get_or_init(|| unsafe {
        if face_available("Segoe Fluent Icons") {
            Some("Segoe Fluent Icons")
        } else if face_available("Segoe MDL2 Assets") {
            Some("Segoe MDL2 Assets")
        } else {
            None
        }
    })
}

unsafe fn icon_font(px: i32) -> usize {
    ICON_FONTS.with(|m| {
        let mut m = m.borrow_mut();
        *m.entry(px).or_insert_with(|| {
            let Some(face) = icon_face() else { return 0 };
            let w: Vec<u16> = face.encode_utf16().chain(std::iter::once(0)).collect();
            // 图标字形用灰度抗锯齿（AA）：透明背景 + ClearType 在小字号下边缘会出现彩边/锯齿
            CreateFontW(-px, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, w.as_ptr()) as usize
        })
    })
}

/// 当前字体是否包含该码位（PUA 码位缺失时会画成豆腐块，必须查）。
unsafe fn glyph_available(hdc: HDC, font: usize, ch: u16) -> bool {
    let old = SelectObject(hdc, font as *mut c_void);
    let wide = [ch];
    let mut idx: u16 = 0;
    // GGI_MARK_NONEXISTING_GLYPHS = 0x0001，缺失字形返回 0xFFFF
    let ok = GetGlyphIndicesW(hdc, wide.as_ptr(), 1, &mut idx, 0x0001) != 0xFFFF_FFFF
        && idx != 0xFFFF;
    SelectObject(hdc, old);
    ok
}

fn argb_to_colorref(color: u32) -> u32 {
    ((color & 0xFF) << 16) | (color & 0xFF00) | ((color >> 16) & 0xFF)
}

/// 图标墨迹相对字符格左上角的偏移与尺寸（设备像素）。
///
/// GDI 的 `TextOutW` 以字符格左上角为原点，而字形墨迹在格内并不居中
/// （如上一首/下一首、暂停等），所以宽度要用 `GetGlyphOutlineW` 的真实黑框，
/// 纵向位置用 `ascent - gmptGlyphOrigin.y` 还原（`gmptGlyphOrigin.y` 以基线为原点）。
unsafe fn glyph_ink(hdc: HDC, font: usize, ch: u16) -> Option<(f32, f32, f32, f32)> {
    let old = SelectObject(hdc, font as *mut c_void);
    let mut tm: TEXTMETRICW = std::mem::zeroed();
    let has_tm = GetTextMetricsW(hdc, &mut tm) != 0;
    let mat = MAT2 {
        eM11: FIXED { fract: 0, value: 1 },
        eM12: FIXED { fract: 0, value: 0 },
        eM21: FIXED { fract: 0, value: 0 },
        eM22: FIXED { fract: 0, value: 1 },
    };
    let mut gm: GLYPHMETRICS = std::mem::zeroed();
    let got = GetGlyphOutlineW(hdc, ch as u32, GGO_METRICS, &mut gm, 0, ptr::null_mut(), &mat);
    SelectObject(hdc, old);
    if !has_tm || got == GDI_ERROR || gm.gmBlackBoxX == 0 || gm.gmBlackBoxY == 0 {
        return None;
    }
    let ink_x = gm.gmptGlyphOrigin.x as f32;
    let ink_y = tm.tmAscent as f32 - gm.gmptGlyphOrigin.y as f32;
    Some((ink_x, ink_y, gm.gmBlackBoxX as f32, gm.gmBlackBoxY as f32))
}

/// 图标墨迹目标占比：同一个 `size` 下所有字形的最长可见边都约为 `size` 的 75%。
/// 这个比例接近设计稿 24×24 线性图标里图形占 16–18 格的观感。
const ICON_INK_RATIO: f32 = 0.75;

/// 反推字号的安全区间：防止异常墨迹框（如极小字形）算出 0 或离谱的大字号。
const ICON_PX_MIN: i32 = 8;
const ICON_PX_MAX: i32 = 256;

/// 量墨迹用的参考字号：足够大，整数像素的量化误差可以忽略。
const ICON_REF_PX: i32 = 64;

/// 纯计算：在参考字号 `ref_px` 下量到墨迹最长边 `max_dim`，
/// 要让它缩放到 `want_px * ICON_INK_RATIO`，应使用的字体像素。
fn fit_font_px(want_px: i32, ref_px: i32, max_dim: f32) -> i32 {
    let want_ink = want_px as f32 * ICON_INK_RATIO;
    ((ref_px as f32 * want_ink / max_dim).round()).clamp(ICON_PX_MIN as f32, ICON_PX_MAX as f32) as i32
}

/// 量一次字形（并缓存）：返回真实字号与墨迹中心偏移。
unsafe fn glyph_fit(hdc: HDC, ch: u16, want_px: i32) -> Option<GlyphFit> {
    ICON_FIT.with(|cell| {
        if let Some(v) = cell.borrow().get(&(ch, want_px)).copied() {
            return v;
        }
        let fit = measure_glyph_fit(hdc, ch, want_px);
        cell.borrow_mut().insert((ch, want_px), fit);
        fit
    })
}

unsafe fn measure_glyph_fit(hdc: HDC, ch: u16, want_px: i32) -> Option<GlyphFit> {
    let reference = icon_font(ICON_REF_PX);
    if reference == 0 || !glyph_available(hdc, reference, ch) {
        return None;
    }
    let (_, _, w, h) = glyph_ink(hdc, reference, ch)?;
    let px = fit_font_px(want_px, ICON_REF_PX, w.max(h));
    let font = icon_font(px);
    if font == 0 {
        return None;
    }
    let (ink_x, ink_y, ink_w, ink_h) = glyph_ink(hdc, font, ch)?;
    Some(GlyphFit { px, center_x: ink_x + ink_w * 0.5, center_y: ink_y + ink_h * 0.5 })
}

/// 用图标字体画一个码位。`color` 是 GDI+ ARGB，alpha 会被忽略。
///
/// 所有图标都按墨迹框归一到 `size * ICON_INK_RATIO` 并以墨迹中心对齐，
/// 因此同一 `size` 下暂停、播放、上一首、最小化等字形的视觉大小一致。
unsafe fn draw_icon_font(hdc: HDC, ch: u16, cx: f32, cy: f32, size: f32, color: u32) -> bool {
    if icon_face().is_none() { return false; }
    let sc = crate::platform::ui_scale();
    let (ox, oy) = offset();
    let want_px = (size * sc).round().max(8.0) as i32;
    let Some(fit) = glyph_fit(hdc, ch, want_px) else { return false; };
    let font = icon_font(fit.px);
    if font == 0 { return false; }
    flush_gp();
    let old = SelectObject(hdc, font as *mut c_void);
    SetTextColor(hdc, argb_to_colorref(color));
    SetBkMode(hdc, 1);
    let wide = [ch];
    TextOutW(hdc,
             ((cx + ox) * sc - fit.center_x).round() as i32,
             ((cy + oy) * sc - fit.center_y).round() as i32,
             wide.as_ptr(), 1);
    SelectObject(hdc, old);
    true
}

/// 唯一图标入口：系统图标字体绘制。
/// 传入 GDI+ Graphics 与 `ui::icons::Icon`；缺主码位时试 fallback，仍缺则不画。
pub(crate) unsafe fn draw_icon(_g: *mut c_void, hdc: HDC, icon: crate::ui::icons::Icon,
                               cx: f32, cy: f32, size: f32, color: u32) {
    if hdc.is_null() { return; }
    let primary = icon.glyph();
    if draw_icon_font(hdc, primary, cx, cy, size, color) { return; }
    if let Some(alt) = icon.fallback() {
        draw_icon_font(hdc, alt, cx, cy, size, color);
    }
}

thread_local! {
    static FONTS: RefCell<HashMap<(i32, i32), usize>> = RefCell::new(HashMap::new());
}

pub(crate) unsafe fn font_for(size: i32, weight: i32) -> usize {
    FONTS.with(|m| {
        let mut m = m.borrow_mut();
        *m.entry((size, weight)).or_insert_with(|| {
            // 默认 UI 字体：微软雅黑（Microsoft YaHei），CLEARTYPE_QUALITY (5) 在小字号下更锐。
            // 字号按 DPI 缩放：逻辑字号 * UI_SCALE 后创建真实像素字体，高分屏不发糊。
            let face: Vec<u16> = "Microsoft YaHei\0".encode_utf16().collect();
            let px = ((size as f32) * crate::platform::ui_scale()).round().max(1.0) as i32;
            CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) as usize
        })
    })
}

thread_local! {
    /// 数字等宽字体（时间码 / 时长）：避免比例数字在播放时横向跳动。
    static NUM_FONTS: RefCell<HashMap<(i32, i32), usize>> = RefCell::new(HashMap::new());
}

unsafe fn num_font(size: i32, weight: i32) -> usize {
    NUM_FONTS.with(|m| {
        let mut m = m.borrow_mut();
        *m.entry((size, weight)).or_insert_with(|| {
            let face: Vec<u16> = "Consolas\0".encode_utf16().collect();
            let px = ((size as f32) * crate::platform::ui_scale()).round().max(1.0) as i32;
            CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) as usize
        })
    })
}

unsafe fn num_draw(hdc: HDC, text: &str, x_left: f32, cy: f32, color: u32, size: i32, weight: i32) {
    if text.is_empty() { return; }
    let font = num_font(size, weight);
    if font == 0 { return; }
    flush_gp();
    let old = SelectObject(hdc, font as *mut c_void);
    SetTextColor(hdc, color);
    SetBkMode(hdc, 1);
    let wide: Vec<u16> = text.encode_utf16().collect();
    let sc = crate::platform::ui_scale();
    let (ox, oy) = offset();
    let pad = size as f32 * 1.5;
    let mut r = RECT {
        left: ((x_left + ox) * sc).round() as i32,
        top: (((cy + oy) - pad) * sc).round() as i32,
        right: ((x_left + ox + 2000.0) * sc) as i32,
        bottom: (((cy + oy) + pad) * sc).round() as i32,
    };
    DrawTextW(hdc, wide.as_ptr(), wide.len() as i32, &mut r,
              DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    SelectObject(hdc, old);
}

/// 等宽数字右对齐（时长列、右侧时间码）。
pub(crate) unsafe fn label_num_right(hdc: HDC, text: &str, x_right: f32, cy: f32,
                                     color: u32, size: i32, weight: i32) {
    if text.is_empty() { return; }
    let font = num_font(size, weight);
    if font == 0 { return; }
    let old = SelectObject(hdc, font as *mut c_void);
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut sz: SIZE = std::mem::zeroed();
    GetTextExtentPoint32W(hdc, wide.as_ptr(), wide.len() as i32, &mut sz);
    SelectObject(hdc, old);
    let w = sz.cx as f32 / crate::platform::ui_scale();
    num_draw(hdc, text, x_right - w, cy, color, size, weight);
}

/// 等宽数字居中（进度条两侧时间码）。
pub(crate) unsafe fn label_num_center(hdc: HDC, text: &str, cx: f32, cy: f32,
                                      color: u32, size: i32, weight: i32) {
    if text.is_empty() { return; }
    let font = num_font(size, weight);
    if font == 0 { return; }
    let old = SelectObject(hdc, font as *mut c_void);
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut sz: SIZE = std::mem::zeroed();
    GetTextExtentPoint32W(hdc, wide.as_ptr(), wide.len() as i32, &mut sz);
    SelectObject(hdc, old);
    let w = sz.cx as f32 / crate::platform::ui_scale();
    num_draw(hdc, text, cx - w * 0.5, cy, color, size, weight);
}

pub(crate) unsafe fn text(hdc: HDC, s: &str, x: i32, y: i32, color: u32, size: i32, weight: i32) {
    // 空串直接返回：`Vec<u16>` 为空时 `as_ptr()` 是悬垂指针（0x2），
    // 而 GDI 的 `TextOutW` / `DrawTextW` 即便 cch=0 也会去碰这个指针 →
    // 进程在 USER32 里 0xC000041D 崩掉。曲目 artist 为空时正好会走到这里。
    if s.is_empty() { return; }
    let font = font_for(size, weight);
    if font == 0 { return; }
    flush_gp();   // GDI+ 的命令必须先落盘，否则文字会被填充盖住
    let old = SelectObject(hdc, font as *mut c_void);
    SetTextColor(hdc, color);
    SetBkMode(hdc, 1);
    let sc = crate::platform::ui_scale();
    let (ox, oy) = offset();
    with_wide(s, |wide| {
        TextOutW(hdc, ((x as f32 + ox) * sc).round() as i32,
                 ((y as f32 + oy) * sc).round() as i32,
                 wide.as_ptr(), wide.len() as i32);
    });
    SelectObject(hdc, old);
}

pub(crate) unsafe fn text_w(hdc: HDC, s: &str, size: i32, weight: i32) -> i32 {
    // 同 `text`：空串的 `as_ptr()` 是悬垂指针，`GetTextExtentPoint32W` 会解引用到它
    if s.is_empty() { return 0; }
    let font = font_for(size, weight);
    if font == 0 { return 0; }
    let old = SelectObject(hdc, font as *mut c_void);
    let mut sz: SIZE = std::mem::zeroed();
    with_wide(s, |wide| {
        GetTextExtentPoint32W(hdc, wide.as_ptr(), wide.len() as i32, &mut sz);
    });
    SelectObject(hdc, old);
    // 布局/命中全部用逻辑像素：把物理字宽换算回逻辑宽度
    (sz.cx as f32 / crate::platform::ui_scale()).round() as i32
}

/// 不需要调用方持有 HDC 的文字宽度测量。
///
/// 命中路径（`ui::hit_test`）拿不到绘制 DC，但按钮宽度按设计稿是"文字实测宽度
/// + 内边距"——如果命中用估算、绘制用实测，两者会错开几像素，点按钮边角就点空。
///
/// 这里借用一次屏幕 DC 走同一个 `text_w`（含 `MEASURE` 缓存），两头都拿到同一个数。
fn measure_cached(s: &str, size: i32, weight: i32) -> Option<i32> {
    MEASURE.with(|c| c.borrow().get(&(fnv(s), size, weight)).copied())
}

pub(crate) fn measure_w(s: &str, size: i32, weight: i32) -> f32 {
    // 命中缓存时不应再 GetDC/ReleaseDC：按钮命中每次移动都会问几次常量宽度。
    if let Some(w) = measure_cached(s, size, weight) { return w as f32; }
    unsafe {
        let hdc = GetDC(ptr::null_mut());
        if hdc.is_null() { return 0.0; }
        let w = text_w_cached(hdc, s, size, weight) as f32;
        ReleaseDC(ptr::null_mut(), hdc);
        w
    }
}

/// 在 `cy` 为**视觉中心**的水平带上画一行文字。
///
/// 这里不再自己算基线。`TextOutW` 的 y 是字符单元格顶（默认 `TA_TOP`），不是基线；
/// 之前按"基线 = cy + 0.36·字号 / cy + 度量偏移"回推，整条链路都建立在一个错误前提上，
/// 结果就是字永远差几像素、怎么调都不齐。
/// 正确做法是交给 GDI：给一个以 `cy` 为中心的矩形，`DT_VCENTER | DT_SINGLELINE`
/// 会按字体真实的 tmHeight/tmAscent 把整行居中，与字号、字重、中英文混排都无关。
pub(crate) unsafe fn text_center_y(hdc: HDC, s: &str, x: f32, cy: f32,
                                   color: u32, size: i32, weight: i32) {
    // 同道文字：空串传给 `DrawTextW` 会崩在 USER32 里
    if s.is_empty() { return; }
    let font = font_for(size, weight);
    if font == 0 { return; }
    flush_gp();
    let old = SelectObject(hdc, font as *mut c_void);
    SetTextColor(hdc, color);
    SetBkMode(hdc, 1);
    // 矩形高度取 3×字号：一定大于 tmHeight，DT_VCENTER 才有富余把它居中
    let sc = crate::platform::ui_scale();
    let (ox, oy) = offset();
    let pad = size as f32 * 1.5;
    let mut r = RECT {
        left: ((x + ox) * sc).round() as i32,
        top: (((cy + oy) - pad) * sc).round() as i32,
        right: ((x + ox + 2000.0) * sc) as i32,
        bottom: (((cy + oy) + pad) * sc).round() as i32,
    };
    with_wide(s, |wide| {
        DrawTextW(hdc, wide.as_ptr(), wide.len() as i32, &mut r,
                  DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    });
    SelectObject(hdc, old);
}

/// 右对齐 + 垂直居中，用于列表的时长/计数列
pub(crate) unsafe fn text_right_center_y(hdc: HDC, s: &str, x_right: f32, cy: f32,
                                         color: u32, size: i32, weight: i32) {
    let w = text_w(hdc, s, size, weight) as f32;
    text_center_y(hdc, s, x_right - w, cy, color, size, weight);
}

thread_local! {
    /// 文本量测缓存。`GetTextExtentPoint32W` 每次都要 `SelectObject` 切字体再走一遍
    /// GDI 度量；一屏十几行 × 三四列，滚动时每帧几百次，且同一串文字逐帧重复。
    /// 键用 64 位 FNV（不值得为缓存分配 String），值是该字号下的像素宽。
    static MEASURE: RefCell<HashMap<(u64, i32, i32), i32>> = RefCell::new(HashMap::new());
    /// 省略结果缓存：同一行同一宽度每帧都要重跑一遍二分，直接记住截断后的串。
    static ELLIPSIS: RefCell<HashMap<(u64, i32, i32, i32), String>> = RefCell::new(HashMap::new());
}

/// 短文本用栈上 UTF-16，避免每行每个标签都向堆申请一次；超长文本才回退 Vec。
unsafe fn with_wide<R>(s: &str, f: impl FnOnce(&[u16]) -> R) -> R {
    let mut buf = [0u16; 128];
    let mut n = 0usize;
    for u in s.encode_utf16() {
        if n >= buf.len() {
            let v: Vec<u16> = s.encode_utf16().collect();
            return f(&v);
        }
        buf[n] = u;
        n += 1;
    }
    f(&buf[..n])
}

/// FNV-1a：给"文本 → 宽度"缓存做键，避免为了查表而 `to_string()`。
fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub(crate) unsafe fn text_w_cached(hdc: HDC, s: &str, size: i32, weight: i32) -> i32 {
    let key = (fnv(s), size, weight);
    if let Some(w) = MEASURE.with(|c| c.borrow().get(&key).copied()) { return w; }
    let w = text_w(hdc, s, size, weight);
    MEASURE.with(|c| {
        let mut m = c.borrow_mut();
        // 换曲库后旧键永远命中不到；整体清空比维护 LRU 便宜，且只在越线那一帧发生
        if m.len() >= 8192 { m.clear(); }
        m.insert(key, w);
    });
    w
}

/// 一行文字的统一出口：**截断 + 垂直居中**一次做完。
///
/// 全项目原本有 38 处手写「`ellipsize(...)` 再 `text_center_y(...)`」三步曲，
/// 每处还要自己算可用宽度。改一次字号要改 38 个地方，宽度算漏就是压到相邻列。
/// 新代码一律走这里；已有调用点按文件逐步迁移。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn label(hdc: HDC, text: &str, x: f32, cy: f32,
                           max_w: f32, color: u32, size: i32, weight: i32) {
    if text.is_empty() { return; }
    let max = max_w.max(8.0) as i32;
    // 绝大多数标签本来就放得下：不构造截断字符串，直接绘制原文。
    if text_w_cached(hdc, text, size, weight) <= max {
        text_center_y(hdc, text, x, cy, color, size, weight);
        return;
    }
    let s = ellipsize(hdc, text, size, weight, max);
    text_center_y(hdc, &s, x, cy, color, size, weight);
}

/// 右对齐版（时长、计数、右列信息）。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn label_right(hdc: HDC, text: &str, x_right: f32, cy: f32,
                                 max_w: f32, color: u32, size: i32, weight: i32) {
    if text.is_empty() { return; }
    let max = max_w.max(8.0) as i32;
    if text_w_cached(hdc, text, size, weight) <= max {
        text_right_center_y(hdc, text, x_right, cy, color, size, weight);
        return;
    }
    let s = ellipsize(hdc, text, size, weight, max);
    text_right_center_y(hdc, &s, x_right, cy, color, size, weight);
}

/// 带关键词高亮的左对齐标签：匹配到的片段用 `mark_color`，其余沿用 `color`。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn label_mark(
    hdc: HDC, text: &str, x: f32, cy: f32, max_w: f32,
    color: u32, mark_color: u32, size: i32, weight: i32, terms: &[String],
) {
    if text.is_empty() { return; }
    let max = max_w.max(8.0) as i32;
    if text_w_cached(hdc, text, size, weight) <= max {
        label_mark_inner(hdc, text, x, cy, color, mark_color, size, weight, terms);
        return;
    }
    let shown = ellipsize(hdc, text, size, weight, max);
    label_mark_inner(hdc, &shown, x, cy, color, mark_color, size, weight, terms);
}

#[allow(clippy::too_many_arguments)]
unsafe fn label_mark_inner(
    hdc: HDC, shown: &str, x: f32, cy: f32,
    color: u32, mark_color: u32, size: i32, weight: i32, terms: &[String],
) {
    let folded;
    let hay = if shown.chars().any(|c| c.is_uppercase() && !c.is_ascii()) {
        folded = shown.to_lowercase();
        // 非 ASCII 大小写折叠后字节长度可能变化，退回普通文字避免错位。
        if folded.len() != shown.len() || terms.is_empty() {
            text_center_y(hdc, shown, x, cy, color, size, weight);
            return;
        }
        folded.as_str()
    } else {
        if terms.is_empty() {
            text_center_y(hdc, shown, x, cy, color, size, weight);
            return;
        }
        shown
    };
    let mut stack = [false; 256];
    let mut heap: Vec<bool> = Vec::new();
    let marks: &mut [bool] = if shown.len() <= stack.len() {
        &mut stack[..shown.len()]
    } else {
        heap.resize(shown.len(), false);
        &mut heap[..]
    };
    for term in terms {
        let t = term.trim();
        if t.is_empty() { continue; }
        let mut from = 0usize;
        while from < hay.len() {
            let Some(pos) = find_ascii_ci(hay, t, from) else { break };
            let start = from + pos;
            let end = start + t.len();
            if end <= marks.len() {
                for m in marks.iter_mut().skip(start).take(end - start) { *m = true; }
            }
            from = end.max(start + 1);
        }
    }
    let mut cur = 0usize;
    let mut cx = x;
    while cur < shown.len() {
        if !shown.is_char_boundary(cur) { break; }
        let marked = marks[cur];
        let mut end = cur;
        for (i, ch) in shown[cur..].char_indices() {
            let idx = cur + i;
            if marks[idx] != marked { end = idx; break; }
            end = idx + ch.len_utf8();
        }
        if end <= cur { break; }
        let seg = &shown[cur..end];
        let col = if marked { mark_color } else { color };
        text_center_y(hdc, seg, cx, cy, col, size, weight);
        cx += text_w(hdc, seg, size, weight) as f32;
        cur = end;
    }
}

/// 不分配新串的大小写不敏感查找：ASCII 字母折叠，其余 UTF-8 字节精确匹配。
fn find_ascii_ci(hay: &str, needle: &str, from: usize) -> Option<usize> {
    let h = hay.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || from >= h.len() || n.len() > h.len() - from { return None; }
    let last = h.len() - n.len();
    for start in from..=last {
        if !hay.is_char_boundary(start) { continue; }
        if h[start..start + n.len()].iter().zip(n)
            .all(|(a, b)| a.eq_ignore_ascii_case(b)) {
            return Some(start - from);
        }
    }
    None
}

/// 顶部对齐版（`text` 的语义是"文字顶边 y"，用于多行块、卡片标题、列表副标题）。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn label_top(hdc: HDC, txt: &str, x: f32, y_top: f32,
                               max_w: f32, color: u32, size: i32, weight: i32) {
    if txt.is_empty() { return; }
    let max = max_w.max(8.0) as i32;
    if text_w_cached(hdc, txt, size, weight) <= max {
        text(hdc, txt, x as i32, y_top as i32, color, size, weight);
        return;
    }
    let s = ellipsize(hdc, txt, size, weight, max);
    text(hdc, &s, x as i32, y_top as i32, color, size, weight);
}

pub(crate) unsafe fn ellipsize(hdc: HDC, s: &str, size: i32, weight: i32, max_w: i32) -> String {
    let key = (fnv(s), max_w, size, weight);
    if let Some(v) = ELLIPSIS.with(|c| c.borrow().get(&key).cloned()) { return v; }
    // 放得下的文本不进省略缓存，调用方应直接画原文，避免复制整串。
    if text_w_cached(hdc, s, size, weight) <= max_w {
        return s.to_string();
    }
    let out = {
        let chars: Vec<char> = s.chars().collect();
        let (mut lo, mut hi) = (0usize, chars.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let mut cand: String = chars[..mid].iter().collect();
            cand.push('…');
            if text_w_cached(hdc, &cand, size, weight) <= max_w { lo = mid } else { hi = mid - 1 }
        }
        let mut o: String = chars[..lo].iter().collect();
        o.push('…');
        o
    };
    ELLIPSIS.with(|c| {
        let mut m = c.borrow_mut();
        if m.len() >= 2048 { m.clear(); }
        m.insert(key, out.clone());
    });
    out
}

// ---------------------------------------------------------------------------
// Cover cache: decoded on a worker thread, rounded + masked there, disposed the
// moment a card leaves the viewport.
// ---------------------------------------------------------------------------
/// 封面源图边长：256px 单瓦片（沉浸页封面逻辑尺寸最高 240，150% DPI 下也不至于必糊）。
/// 缓存上限 18 张 → 最坏约 4.7MB，仍在内存预算内。
pub(crate) const COVER_PX: i32 = 256;


// ---------------------------------------------------------------------------
// Primitives
// ---------------------------------------------------------------------------
/// Cover art with rounded corners: GDI+ has no rounded blit, so clip to a path.
///
/// The clip is saved and restored around the blit. Calling `GdipResetClip` here
/// (as this used to) also threw away the *caller's* viewport rect, so every card
/// after the first one drew outside the list: covers scrolled over the header
/// and off the top of the window.
/// 画封面。`src` 是源图边长（160 或 72），尺寸在 `draw_cover` 里定。
///
/// **圆角必须用「填充」而不是「裁剪」**：GDI+ 的 `SetClipPath` 是硬裁剪，
/// 不受 `SmoothingMode` 影响，所以以前靠裁剪画出来的圆角永远带台阶。
/// 现在把源图做成纹理画刷、缩放铺满目标矩形，再用 `FillPath` 填圆角路径，
/// 边缘走抗锯齿，160→40 这种大幅缩小时也不会出现锯齿。
unsafe fn blit_cover(g: *mut c_void, img: *mut c_void, src: i32,
                     x: f32, y: f32, size: f32, radius: f32) {
    // 落点对齐整像素：滚动时 y 是小数，半像素落点会让整张图发虚、边缘发毛
    let x = x.round();
    let y = y.round();
    let p = rounded_path(x, y, size, size, radius);
    if p.is_null() { return; }
    GdipSetInterpolationMode(g, 7);   // HighQualityBicubic
    GdipSetSmoothingMode(g, 4);       // AntiAlias：FillPath 的圆角靠它变平滑
    GdipSetPixelOffsetMode(g, 4);     // Half：让 160→40 这种缩放不偏半像素
    let mut brush: *mut c_void = ptr::null_mut();
    // WrapModeClamp(4)：抗锯齿边缘采样不越界，避免把对边像素卷到圆角上产生脏边/锯齿
    if GdipCreateTexture2(img, 4, x, y, size, size, &mut brush) == 0 && !brush.is_null() {
        GdipFillPath(g, brush, p);
        GdipDeleteBrush(brush);
    } else {
        // 极老系统上取不到纹理画刷时退回裁剪路径（会带齿，但不会不显示）
        let mut saved: u32 = 0;
        let ok = GdipSaveGraphics(g, &mut saved) == 0;
        GdipSetClipPath(g, p, 1);
        GdipDrawImageRectRect(g, img, x, y, size, size, 0.0, 0.0,
            src as f32, src as f32, 2,
            ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
        if ok { GdipRestoreGraphics(g, saved); } else { GdipResetClip(g); }
    }
    GdipDeletePath(p);
    // 恢复帧级像素偏移模式，避免影响后续圆角/1px 线条的清晰度
    GdipSetPixelOffsetMode(g, 2);
}

/// 容器遮罩环：沿封面轮廓向外/内各压约 1px，用所在表面的实色把缩放/圆角
/// 留下的锯齿与半透明毛边完整盖住。颜色带 alpha 时用作克制描边（沉浸页）。
pub(crate) unsafe fn mask_cover_ring(g: *mut c_void, x: f32, y: f32, size: f32,
                                     radius: f32, color: u32) {
    if size <= 2.0 { return; }
    GdipSetSmoothingMode(g, 4);
    GdipSetPixelOffsetMode(g, 4);
    // 小封面（≤40px 行封面 / 头像）环宽收到 1.5px，减少对图像边缘的侵蚀
    let width = if size <= 40.0 { 1.5 } else { 2.0 };
    let pen = cached_pen(color, width);
    if !pen.is_null() {
        // 圆角连接：直角/弧段衔接处不会因 miter 拉出小尖点
        GdipSetPenLineJoin(pen, 2);
        let p = rounded_path(x, y, size, size, radius);
        if !p.is_null() {
            GdipDrawPath(g, pen, p);
            GdipDeletePath(p);
        }
    }
    GdipSetPixelOffsetMode(g, 2);
}

/// 画封面并在边缘盖一圈遮罩环（`ring` = 所在表面的实色；0 = 不盖）。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn draw_cover_on(g: *mut c_void, img: *mut c_void, px: i32,
                                   x: f32, y: f32, size: f32, radius: f32, ring: u32) {
    blit_cover(g, img, px, x, y, size, radius);
    if ring != 0 {
        mask_cover_ring(g, x.round(), y.round(), size, radius, ring);
    }
}

/// Solid fill straight through GDI: no brush lifetime to manage.
pub(crate) unsafe fn fill_rect_gdi(dc: HDC, x: i32, y: i32, w: i32, h: i32, color: u32) {
    let sc = crate::platform::ui_scale();
    let (ox, oy) = offset();
    fill_rect_gdi_raw(dc,
        ((x as f32 + ox) * sc).round() as i32,
        ((y as f32 + oy) * sc).round() as i32,
        (w as f32 * sc).round() as i32,
        (h as f32 * sc).round() as i32,
        color);
}

/// 不经过 DPI 换算的 GDI 填充：只给自建的小离屏表面（沉浸页模糊底）用。
pub(crate) unsafe fn fill_rect_gdi_raw(dc: HDC, x: i32, y: i32, w: i32, h: i32, color: u32) {
    let brush = gdi_brush(color);
    if brush == 0 { return; }
    let r = RECT { left: x, top: y, right: x + w, bottom: y + h };
    FillRect(dc, &r, brush as *mut _);
}

/// GDI 侧视口裁剪。GDI+ 的 clip 管不到 `TextOutW`，滚动时行文字会漏到表头上；
/// 必须另设一个 DC 区域。返回值交给 `clip_pop` 恢复（`RestoreDC` 连裁剪带回来）。
pub(crate) unsafe fn clip_push(dc: HDC, x: i32, y: i32, w: i32, h: i32) -> i32 {
    let saved = SaveDC(dc);
    let sc = crate::platform::ui_scale();
    let (ox, oy) = offset();
    IntersectClipRect(dc,
        ((x as f32 + ox) * sc).floor() as i32,
        ((y as f32 + oy) * sc).floor() as i32,
        ((x + w) as f32 * sc + ox * sc).ceil() as i32,
        ((y + h) as f32 * sc + oy * sc).ceil() as i32);
    saved
}

pub(crate) unsafe fn clip_pop(dc: HDC, saved: i32) {
    if saved != 0 {
        RestoreDC(dc, saved);
    }
}

/// GDI + GDI+ **双份**裁剪：所有滚动容器都必须用这一对。
/// 只裁 DC 挡不住 GDI+ 的填充（高亮块、徽章、封面），只裁 GDI+ 挡不住 `TextOutW`，
/// 少了任意一半，行内容就会爬过表头 / 越出面板底部。
pub(crate) unsafe fn clip_begin(g: *mut c_void, dc: HDC,
                                x: f32, y: f32, w: f32, h: f32) -> (i32, u32) {
    let dc_state = clip_push(dc, x.round() as i32, y.round() as i32,
                             w.round() as i32, h.round() as i32);
    let mut gs: u32 = 0;
    if GdipSaveGraphics(g, &mut gs) == 0 {
        GdipSetClipRect(g, x, y, w, h, 1);
    } else {
        gs = 0;
    }
    (dc_state, gs)
}

pub(crate) unsafe fn clip_end(g: *mut c_void, dc: HDC, st: (i32, u32)) {
    let (dc_state, gs) = st;
    if gs != 0 { GdipRestoreGraphics(g, gs); }
    clip_pop(dc, dc_state);
}

#[cfg(test)]
mod tests {
    use super::{find_ascii_ci, fnv};

    #[test]
    fn case_insensitive_search_preserves_utf8_offsets() {
        let hay = "稻香 Hello 世界";
        assert_eq!(find_ascii_ci(hay, "hello", 0), Some(hay.find("Hello").unwrap()));
        assert_eq!(find_ascii_ci(hay, "世界", 0), Some(hay.find("世界").unwrap()));
        assert_eq!(find_ascii_ci(hay, "HELLO", "稻香 ".len()), Some(0));
        assert_eq!(find_ascii_ci(hay, "x", 0), None);
        assert_ne!(fnv("a"), fnv("b"));
    }

    #[test]
    fn icon_ink_fit_scales_every_glyph_to_the_same_visible_edge() {
        // 同一 size 下，不论字形在参考字号里的墨迹多大（方、扁、细长），
        // 缩放后的最大可见边都应落到 size * ICON_INK_RATIO 附近（误差来自字号取整）。
        for size in [12, 14, 16, 17, 21, 28] {
            let target = size as f32 * super::ICON_INK_RATIO;
            for max_dim in [64.0f32, 56.0, 48.0, 40.0, 32.0, 24.0] {
                let fit = super::fit_font_px(size, super::ICON_REF_PX, max_dim);
                let visible = fit as f32 * max_dim / super::ICON_REF_PX as f32;
                let tolerance = max_dim / super::ICON_REF_PX as f32 * 0.5 + 0.01;
                assert!(
                    (visible - target).abs() <= tolerance,
                    "size={size} max_dim={max_dim} fit={fit} visible={visible} target={target}"
                );
            }
        }
    }
}
