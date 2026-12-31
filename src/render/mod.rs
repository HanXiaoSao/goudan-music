//! 整帧与分区合成：后备缓冲、脏矩形调度。
pub(crate) mod cover;
pub(crate) mod elevate;
pub(crate) mod gfx;
use std::ptr;
use std::sync::atomic::Ordering;
use winapi::ctypes::c_void;
use winapi::shared::windef::{HDC, HGDIOBJ, HBITMAP, HWND, RECT};
use winapi::um::wingdi::{CreateDIBSection, CreateCompatibleDC, DeleteDC, DeleteObject, SelectObject, BITMAPINFO, BI_RGB, DIB_RGB_COLORS};
use winapi::um::winuser::GetClientRect;
use crate::audio::Audio;
use crate::render::gfx::{
    clip_pop, clip_push, fill_rect_gdi,
    GdipRestoreGraphics, GdipSaveGraphics, GdipScaleWorldTransform, GdipSetClipRect,
    GdipSetPixelOffsetMode, GdipSetSmoothingMode, GdipTranslateWorldTransform,
};
use crate::layout::{Layout, TITLE_H};
use crate::state::State;
use crate::theme::c_bg;
use crate::ui::content::draw_main;
use crate::ui::immersive::{ImmBg, draw_immersive};
use crate::ui::player_bar::{draw_bar_chrome, draw_vol_live};
use crate::ui::sidebar::draw_sidebar;
use crate::ui::top_bar::draw_titlebar;

/// 窗口外框描边：设计稿 `.app{border:1px solid var(--line-2)}` 的内描边。
///
/// 圆角跟随窗口真实轮廓：Win11 用 DWM 系统圆角（8px），Win10 直角。
/// 画在最顶层，压住内容边缘 1px；最大化时系统去掉圆角与阴影，这里也不画。
unsafe fn draw_window_border(g: *mut c_void, l: &Layout) {
    let hwnd = crate::l_hwnd();
    if !hwnd.is_null() && winapi::um::winuser::IsZoomed(hwnd) != 0 {
        return;
    }
    let outer = crate::platform::frame_corner_radius();
    let radius = (outer - 0.5).max(0.0);
    crate::ui::widgets::stroke_round(g, 0.0, 0.0, l.w, l.h, radius, crate::theme::g_line2());
}

/// 背景填充的统一出口：有取色渐变就铺渐变，没有就退回纯色。
///
/// 增量重绘（`paint_panels`）**必须**走这里 —— 直接用纯色会在渐变背景上
/// 盖出一个个方块，那是最容易露馅的低级错误。
unsafe fn bg_fill(bb: HDC, x: i32, y: i32, w: i32, h: i32) {
    // 扁平化：整窗只有一个底色。不再按封面取色做渐变——
    // 那是"画中画"观感的另一半来源，也让表头/侧栏的局部重绘永远对不齐。
    fill_rect_gdi(bb, x, y, w, h, c_bg());
}

// ---------------------------------------------------------------------------
// Front buffer
// ---------------------------------------------------------------------------
pub(crate) struct BackBuffer {
    pub(crate) dc: HDC,
    pub(crate) bmp: HBITMAP,
    pub(crate) old: HGDIOBJ,
    pub(crate) w: i32,
    pub(crate) h: i32,
    /// 与后备 DC 同生命周期的 GDI+ 包装，避免每次 WM_PAINT 创建/销毁。
    pub(crate) g: *mut c_void,
}

impl Default for BackBuffer {
    fn default() -> Self {
        Self { dc: ptr::null_mut(), bmp: ptr::null_mut(), old: ptr::null_mut(), w: 0, h: 0,
               g: ptr::null_mut() }
    }
}

impl BackBuffer {
    pub(crate) unsafe fn release(&mut self) {
        if !self.g.is_null() {
            crate::render::gfx::GdipDeleteGraphics(self.g);
            self.g = ptr::null_mut();
        }
        if !self.dc.is_null() {
            if !self.old.is_null() { SelectObject(self.dc, self.old); }
            if !self.bmp.is_null() { DeleteObject(self.bmp as HGDIOBJ); }
            DeleteDC(self.dc);
        }
        *self = Self::default();
    }
    /// `true` means the surface was recreated and everything must be repainted.
    pub(crate) unsafe fn ensure(&mut self, ref_dc: HDC, w: i32, h: i32) -> bool {
        if !self.dc.is_null() && self.w == w && self.h == h { return false; }
        self.release();
        if w <= 0 || h <= 0 { return false; }
        let dc = CreateCompatibleDC(ref_dc);
        if dc.is_null() { return false; }
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of_val(&bmi.bmiHeader) as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut c_void = ptr::null_mut();
        let bmp = CreateDIBSection(ref_dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() { DeleteDC(dc); return false; }
        ptr::write_bytes(bits as *mut u8, 0xFF, (w as usize) * (h as usize) * 4);
        let old = SelectObject(dc, bmp as HGDIOBJ);
        let mut g: *mut c_void = ptr::null_mut();
        if crate::render::gfx::GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
            SelectObject(dc, old);
            DeleteObject(bmp as HGDIOBJ);
            DeleteDC(dc);
            return false;
        }
        *self = Self { dc, bmp, old, w, h, g };
        true
    }
}

// ---------------------------------------------------------------------------
// Frame composition
// ---------------------------------------------------------------------------
/// 右键菜单 / 歌单选择弹层的进入动效：6px 位移同时作用于 GDI+ 世界变换与 GDI 文字偏移，
/// 避免文字与底框错位；同时按 pop 进度盖一层底色蒙版做 opacity 淡入。
unsafe fn draw_ctx_pop(g: *mut c_void, hdc: HDC, s: &State, l: &Layout, now: u64) {
    let Some((_, mx, my)) = s.ctx else { return };
    let p = crate::anim::progress(s.anim_pop_at, now, crate::anim::D_POP);
    let dy = (1.0 - p) * 6.0;
    let n = crate::ui::ctx::items(s).len();
    let seps = if crate::ui::ctx::sep_after(s).is_some() { 1 } else { 0 };
    let m = l.ctx_rect(mx, my, n, seps);
    let (w, h) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
    let mut st: u32 = 0;
    let saved = dy > 0.01 && GdipSaveGraphics(g, &mut st) == 0;
    if dy > 0.01 {
        GdipTranslateWorldTransform(g, 0.0, dy, 0);
        crate::render::gfx::set_offset(0.0, dy);
    }
    crate::ui::ctx::draw(g, hdc, s, l);
    crate::render::gfx::fade_overlay(g, m.left as f32, m.top as f32, w, h, p);
    if dy > 0.01 {
        crate::render::gfx::set_offset(0.0, 0.0);
        if saved { GdipRestoreGraphics(g, st); }
    }
}

pub(crate) unsafe fn paint_all(g: *mut c_void, hdc: HDC, bb: HDC, s: &mut State, a: &Audio,
                    l: &Layout, imm: &mut ImmBg) {
    let sc = crate::platform::ui_scale();
    if (sc - 1.0).abs() > 0.001 && sc > 0.0 {
        GdipScaleWorldTransform(g, sc, sc, 0);
    }
    GdipSetSmoothingMode(g, 4);
    GdipSetPixelOffsetMode(g, 2);
    crate::render::gfx::bind_g(g);
    crate::ui::widgets::set_hover_mix(s.hover_mix());
    s.playing = a.shared.playing.load(Ordering::Relaxed);
    bg_fill(bb, 0, 0, l.w as i32, l.h as i32);
    if s.immersive {
        draw_immersive(g, hdc, bb, s, a, l, imm);
        // 进入沉浸页：整窗 200ms 淡入（原型 `.imm.show{animation:pageIn}`）
        let page_p = crate::anim::progress(s.anim_page_at, crate::anim::now_ms(),
                                           crate::anim::D_PAGE);
        crate::render::gfx::fade_overlay(g, 0.0, 0.0, l.w, l.h, page_p);
        crate::ui::confirm::draw(g, hdc, s, l);
        crate::ui::tip::draw_toast(g, hdc, s, l);
        draw_window_border(g, l);
        return;
    }
    let now = crate::anim::now_ms();
    let page_p = crate::anim::progress(s.anim_page_at, now, crate::anim::D_PAGE);
    let is_settings = s.view == crate::state::View::Settings;
    if is_settings {
        // 设置页整窗覆盖：切分页只让右侧内容区淡入，侧栏导航保持静止——
        // 以前整窗做 10px 上滑，侧栏跟着上下跳，每点一个分页都抖一下。
        draw_main(g, hdc, s, l);
        let side_w = l.settings_side_w();
        crate::render::gfx::fade_overlay(g, side_w, 0.0, (l.w - side_w).max(0.0), l.h, page_p);
    } else {
        let page_dy = (1.0 - page_p) * 10.0;
        draw_titlebar(g, hdc, s, l);
        draw_sidebar(g, hdc, s, l);
        // 页面切换 / 进出搜索态：内容区轻微上滑 + 淡入
        if page_dy > 0.01 {
            let mut st: u32 = 0;
            let saved = GdipSaveGraphics(g, &mut st) == 0;
            GdipTranslateWorldTransform(g, 0.0, page_dy, 0);
            crate::render::gfx::set_offset(0.0, page_dy);
            draw_main(g, hdc, s, l);
            crate::render::gfx::set_offset(0.0, 0.0);
            if saved { GdipRestoreGraphics(g, st); }
        } else {
            draw_main(g, hdc, s, l);
        }
    }
    // 页面过渡：普通页只盖内容区，标题条与底栏不参与；设置页只盖右侧内容区
    // （上面已画）。进入搜索态 / 切换设置分页也复用这段过渡。
    if !is_settings {
        crate::render::gfx::fade_overlay(g, l.main_x, l.main_y, l.main_w, l.main_h, page_p);
    }
    // 底栏直接绘制：省下 ~0.7MB 的缓存位图。底栏本来就是低频重绘，
    // 每帧多 200 个图元（2–3ms）换来一整块内存，划算。
    if s.view != crate::state::View::Settings {
        draw_bar_chrome(g, hdc, s, a, l);
    }
    // 音量浮层画在底栏之上、弹层之下（浮层会越过 bar_panel 顶边，不能裁在面板里）
    if s.view != crate::state::View::Settings {
        draw_vol_live(g, s, a, l);
    }
    let pop_p = crate::anim::progress(s.anim_pop_at, now, crate::anim::D_POP);
    if s.queue_open && pop_p < 1.0 {
        // 队列弹窗（弹层 200ms 上移 6px + 淡入）
        let dy = (1.0 - pop_p) * 6.0;
        let mut st: u32 = 0;
        let saved = GdipSaveGraphics(g, &mut st) == 0;
        GdipTranslateWorldTransform(g, 0.0, dy, 0);
        crate::render::gfx::set_offset(0.0, dy);
        crate::ui::queue::draw(g, hdc, s, l);
        crate::render::gfx::set_offset(0.0, 0.0);
        if saved { GdipRestoreGraphics(g, st); }
    } else {
        crate::ui::queue::draw(g, hdc, s, l);
    }
    // 队列弹窗淡入（§2.3.3）：画完之后再盖底色蒙版；只在弹窗开着时盖
    if s.queue_open {
        let r = l.queue_rect();
        crate::render::gfx::fade_overlay(g, r.left as f32, r.top as f32,
                                         (r.right - r.left) as f32,
                                         (r.bottom - r.top) as f32, pop_p);
    }
    // 右键菜单是最顶层：压过播放队列弹窗
    draw_ctx_pop(g, hdc, s, l, now);
    // 关闭确认框是模态覆盖层，压在所有东西之上
    crate::ui::confirm::draw(g, hdc, s, l);
    // 悬浮提示是最顶层：图标键说明 / 进度拖拽时间都由它统一出
    crate::ui::tip::draw(g, hdc, s, l);
    crate::ui::tip::draw_toast(g, hdc, s, l);
    draw_window_border(g, l);
}

/// 面板级重绘裁剪：GDI 侧管 `fill_rect_gdi`，GDI+ 侧管 `elevate` / 圆角。
/// 两层都裁到面板矩形，防止阴影画到面板之外、与邻居面板的旧像素逐帧叠加。
unsafe fn clip_panel(g: *mut c_void, dc: HDC, r: RECT) -> (i32, u32, bool) {
    let saved = clip_push(dc, r.left, r.top, r.right - r.left, r.bottom - r.top);
    let mut gs: u32 = 0;
    let ok = GdipSaveGraphics(g, &mut gs) == 0;
    GdipSetClipRect(g, r.left as f32, r.top as f32,
                    (r.right - r.left) as f32, (r.bottom - r.top) as f32, 1);
    (saved, gs, ok)
}

unsafe fn unclip_panel(g: *mut c_void, dc: HDC, st: (i32, u32, bool)) {
    let (saved, gs, ok) = st;
    if ok { GdipRestoreGraphics(g, gs); }
    clip_pop(dc, saved);
}

// 绘制协调器天然要拿整帧上下文；拆参数只会把调用点变长
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn paint_panels(g: *mut c_void, hdc: HDC, bb: HDC, s: &mut State, a: &Audio,
                       l: &Layout, imm: &mut ImmBg, dirty: &RECT) -> RECT {
    let sc = crate::platform::ui_scale();
    if (sc - 1.0).abs() > 0.001 && sc > 0.0 {
        GdipScaleWorldTransform(g, sc, sc, 0);
    }
    GdipSetSmoothingMode(g, 4);
    GdipSetPixelOffsetMode(g, 2);
    crate::render::gfx::bind_g(g);
    crate::ui::widgets::set_hover_mix(s.hover_mix());
    s.playing = a.shared.playing.load(Ordering::Relaxed);

    let mut acc = RECT { left: i32::MAX, top: i32::MAX, right: i32::MIN, bottom: i32::MIN };
    let overlap = |r: RECT| -> Option<RECT> {
        let c = RECT {
            left: r.left.max(dirty.left), top: r.top.max(dirty.top),
            right: r.right.min(dirty.right), bottom: r.bottom.min(dirty.bottom),
        };
        (c.right > c.left && c.bottom > c.top).then_some(c)
    };
    let grow = |c: RECT, acc: &mut RECT| {
        acc.left = acc.left.min(c.left);
        acc.top = acc.top.min(c.top);
        acc.right = acc.right.max(c.right);
        acc.bottom = acc.bottom.max(c.bottom);
    };

    if s.immersive {
        // 整页绘制算法不变，但 GDI/GDI+ 都裁到真实脏区，回拷也只拷脏区。
        let st = clip_panel(g, bb, *dirty);
        bg_fill(bb, 0, 0, l.w as i32, l.h as i32);
        draw_immersive(g, hdc, bb, s, a, l, imm);
        crate::ui::tip::draw_toast(g, hdc, s, l);
        draw_window_border(g, l);
        unclip_panel(g, bb, st);
        return *dirty;
    }
    if s.view == crate::state::View::Settings {
        let st = clip_panel(g, bb, *dirty);
        bg_fill(bb, 0, 0, l.w as i32, l.h as i32);
        draw_main(g, hdc, s, l);
        crate::ui::tip::draw_toast(g, hdc, s, l);
        draw_window_border(g, l);
        unclip_panel(g, bb, st);
        return *dirty;
    }

    let tp = l.title_panel();
    if let Some(c) = overlap(tp) {
        grow(c, &mut acc);
        let st = clip_panel(g, bb, c);
        bg_fill(bb, 0, 0, l.w as i32, TITLE_H as i32);
        draw_titlebar(g, hdc, s, l);
        unclip_panel(g, bb, st);
    }
    let side = l.side_panel();
    if let Some(c) = overlap(side) {
        grow(c, &mut acc);
        let st = clip_panel(g, bb, c);
        bg_fill(bb, side.left, side.top, side.right - side.left, side.bottom - side.top);
        draw_sidebar(g, hdc, s, l);
        unclip_panel(g, bb, st);
    }
    let main = l.main_panel();
    if let Some(c) = overlap(main) {
        grow(c, &mut acc);
        let st = clip_panel(g, bb, c);
        bg_fill(bb, main.left, main.top, main.right - main.left, main.bottom - main.top);
        draw_main(g, hdc, s, l);
        unclip_panel(g, bb, st);
    }
    let bar = l.bar_panel();
    if let Some(c) = overlap(bar) {
        grow(c, &mut acc);
        let st = clip_panel(g, bb, c);
        // 必须先铺底色：以前直接叠画，进度线越叠越黑、标题被反复描边，
        // 悬浮时看着就是"字一会儿粗一会儿细 + 底栏在闪"。
        bg_fill(bb, bar.left, bar.top, bar.right - bar.left, bar.bottom - bar.top);
        draw_bar_chrome(g, hdc, s, a, l);
        unclip_panel(g, bb, st);
        // 音量浮层越过 bar_panel 顶边，必须在裁剪之外补画
        draw_vol_live(g, s, a, l);
    }
    // 弹窗跨多个面板，打开时上层统一走整帧重绘；这里只兜底增量路径
    if s.queue_open {
        crate::ui::queue::draw(g, hdc, s, l);
    }
    // 弹层各自按**自己的开关**补画：右键菜单开着时任何一次局部重绘都要补画，
    // 否则它会被擦掉、下一帧再画回来（肉眼就是闪）。
    if s.ctx.is_some() {
        draw_ctx_pop(g, hdc, s, l, crate::anim::now_ms());
    }
    // 悬浮提示跨面板（图标键在底栏、卡片在其上方），放在所有面板之后画
    crate::ui::tip::draw(g, hdc, s, l);
    crate::ui::tip::draw_toast(g, hdc, s, l);
    draw_window_border(g, l);
    acc
}

pub(crate) fn client_size(h: HWND) -> (u32, u32) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(h, &mut r) };
    ((r.right-r.left).max(0) as u32, (r.bottom-r.top).max(0) as u32)
}

/// 逻辑客户区尺寸（物理尺寸 / UI_SCALE）：所有 `Layout` / 命中都用它。
pub(crate) fn logical_size(h: HWND) -> (u32, u32) {
    let (w, h) = client_size(h);
    let sc = crate::platform::ui_scale();
    (((w as f32) / sc).round().max(1.0) as u32,
     ((h as f32) / sc).round().max(1.0) as u32)
}

/// 物理坐标 → 逻辑坐标（输入事件里鼠标点换算用）。
pub(crate) fn logical_xy(x: i32, y: i32) -> (f32, f32) {
    let sc = crate::platform::ui_scale();
    (x as f32 / sc, y as f32 / sc)
}

/// 按逻辑坐标失效矩形：内部乘以 UI_SCALE 落到物理像素；`null` 仍是整窗。
pub(crate) unsafe fn invalidate_logical(hwnd: HWND, rect: *const RECT, erase: i32) {
    if rect.is_null() {
        winapi::um::winuser::InvalidateRect(hwnd, ptr::null(), erase);
        return;
    }
    let sc = crate::platform::ui_scale();
    let r = *rect;
    let pr = RECT {
        left: (r.left as f32 * sc).floor() as i32,
        top: (r.top as f32 * sc).floor() as i32,
        right: (r.right as f32 * sc).ceil() as i32,
        bottom: (r.bottom as f32 * sc).ceil() as i32,
    };
    winapi::um::winuser::InvalidateRect(hwnd, &pr, erase);
}
