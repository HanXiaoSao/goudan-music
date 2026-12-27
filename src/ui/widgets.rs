//! 共用控件库：按钮、标题、卡片、开关、分段控件、进度轨的唯一实现。
//!
//! 所有页面（首页 / 歌手 / 专辑 / 详情 / 队列 / 设置 / 沉浸）都从这里取控件，
//! 避免同一控件在不同页面各画一套导致的视觉漂移。几何由调用方给矩形。
use std::cell::Cell;
use winapi::ctypes::c_void;
use winapi::shared::windef::HDC;

use crate::render::gfx::{
    draw_icon, fill_round, fill_round_grad, fill_round_grad_v, label,
    rounded_path, text_center_y, text_w, GdipDeletePath, GdipDrawPath,
};
use crate::theme::scale::*;
use crate::theme::{
    c_text, c_text2, g_accent, g_accent2, g_accent_fill, g_card_bottom,
    g_card_top, g_ctrl_line, g_line, g_mute, g_on_accent, g_panel2, g_text, g_text2, ga, th,
};
use crate::ui::icons::Icon;

thread_local! {
    /// 悬停淡入进度（0..1）：由绘制入口按 `State::hover_mix` 写入，控件按它缩放悬停叠层 alpha。
    static HOVER_MIX: Cell<f32> = const { Cell::new(1.0) };
}

pub(crate) fn set_hover_mix(v: f32) {
    HOVER_MIX.with(|c| c.set(v.clamp(0.0, 1.0)));
}
pub(crate) fn hover_mix() -> f32 {
    HOVER_MIX.with(|c| c.get())
}
/// 悬停叠层：按全局 hover 淡入进度缩放 alpha。所有面板的 hover 底色都应走这里，
/// 避免有的控件淡入、有的控件瞬间跳变，手感不统一。
pub(crate) fn hover_fill(hot: bool) -> u32 {
    if hot { fade_a(th().hover_a, hover_mix()) } else { 0 }
}
/// 按压叠层：按下用 active，否则按 hover 淡入。
pub(crate) fn press_fill(hot: bool, press: bool) -> u32 {
    if press { th().active_a } else { hover_fill(hot) }
}
fn fade_a(color: u32, k: f32) -> u32 {
    let a = (((color >> 24) & 0xFF) as f32 * k.clamp(0.0, 1.0)) as u32;
    (color & 0x00FF_FFFF) | (a << 24)
}

/// 按钮类型：主操作（渐变实心）/ 次要（面板底）/ 幽灵（描边）/ 图标（仅热区）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ButtonKind {
    Primary,
    Secondary,
    Icon,
    /// 图片 / 渐变底上的白色实心按钮（首页 Hero、详情 Banner）
    Light,
    /// 图片 / 渐变底上的半透明按钮
    Ghost,
}

/// 一次决定按钮文字与图标的语义色，避免两个 match 表日后漂移。
fn button_fg(kind: ButtonKind, hot: bool) -> (u32, u32) {
    match kind {
        ButtonKind::Primary => (crate::theme::c_on_accent(), g_on_accent()),
        ButtonKind::Light => (crate::theme::rgb((0x1B, 0x12, 0x30)),
                              ga(255, (0x1B, 0x12, 0x30))),
        ButtonKind::Ghost => (crate::theme::rgb((255, 255, 255)),
                              ga(255, (255, 255, 255))),
        _ => if hot { (c_text(), g_text()) } else { (crate::theme::c_text2(), g_text2()) },
    }
}

/// 统一按钮：绘制与命中共用同一个矩形，调用方按 id 判定命中。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn button(
    g: *mut c_void, hdc: HDC, r: winapi::shared::windef::RECT,
    kind: ButtonKind, label_text: &str, icon: Option<Icon>,
    hot: bool, press: bool,
) {
    button_ex(g, hdc, r, kind, label_text, icon, hot, press, true);
}

/// 带禁用态的按钮：`enabled = false` 时扁平弱化、无悬停/按压反馈。
/// 旧 `button` 只是 `enabled = true` 的薄封装，调用点不必一次性全改。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn button_ex(
    g: *mut c_void, hdc: HDC, r: winapi::shared::windef::RECT,
    kind: ButtonKind, label_text: &str, icon: Option<Icon>,
    hot: bool, press: bool, enabled: bool,
) {
    let x = r.left as f32;
    let y = r.top as f32;
    let w = (r.right - r.left) as f32;
    let h = (r.bottom - r.top) as f32;
    let radius = h * 0.5;

    if !enabled {
        // 禁用态：保持轮廓但不抢注意力，不响应悬停 / 按压
        match kind {
            ButtonKind::Light => {
                fill_round(g, x, y, w, h, radius, ga(30, (255, 255, 255)));
            }
            ButtonKind::Ghost => {
                fill_round(g, x, y, w, h, radius, ga(8, (255, 255, 255)));
                stroke_round(g, x, y, w, h, radius, ga(26, (255, 255, 255)));
            }
            ButtonKind::Primary => {
                fill_round(g, x, y, w, h, radius, g_panel2());
            }
            ButtonKind::Secondary => {
                stroke_round(g, x, y, w, h, radius, g_line());
            }
            ButtonKind::Icon => {}
        }
        let mid = crate::theme::grad_mid(th().accent, th().accent2);
        let (fg_text, fg_icon) = match kind {
            ButtonKind::Light | ButtonKind::Ghost => (
                crate::theme::c_on_grad_soft_of(mid, 0.55),
                crate::theme::g_on_grad_soft_of(mid, 0.55),
            ),
            _ => (crate::theme::c_mute(), g_mute()),
        };
        button_content(g, hdc, x, y, w, h, label_text, icon, fg_text, fg_icon);
        return;
    }

    match kind {
        ButtonKind::Primary => {
            // 悬停走 hover_mix 淡入（不透明度和端点都平滑过渡），不再瞬间跳变
            let k = hover_mix();
            let a = (if press { 224.0 } else if hot { 240.0 + 15.0 * k } else { 240.0 }) as u8;
            fill_round_grad(g, x, y, w, h, radius,
                            ga(a, th().accent_fill), ga(a, th().accent_fill2));
            if press {
                fill_round(g, x, y, w, h, radius, ga(28, (0, 0, 0)));
            }
        }
        ButtonKind::Secondary => {
            fill_round(g, x, y, w, h, radius, g_panel2());
            let ov = press_fill(hot, press);
            if ov != 0 { fill_round(g, x, y, w, h, radius, ov); }
            stroke_round(g, x, y, w, h, radius, g_line());
        }
        ButtonKind::Icon => {
            let fill = press_fill(hot, press);
            if fill != 0 {
                fill_round(g, x, y, w, h, R_MD, fill);
            }
        }
        ButtonKind::Light => {
            let a = if press { 220 } else if hot { (244.0 + 11.0 * hover_mix()) as u8 } else { 244 };
            fill_round(g, x, y, w, h, radius, ga(a, (255, 255, 255)));
        }
        ButtonKind::Ghost => {
            let k = hover_mix();
            let a = if press { 72 } else if hot { (38.0 + 20.0 * k) as u8 } else { 38 };
            fill_round(g, x, y, w, h, radius, ga(a, (255, 255, 255)));
            let sa = if press { 92 } else if hot { (58.0 + 34.0 * k) as u8 } else { 58 };
            stroke_round(g, x, y, w, h, radius, ga(sa, (255, 255, 255)));
        }
    }

    let (fg_text, fg_icon) = button_fg(kind, hot && enabled);
    button_content(g, hdc, x, y, w, h, label_text, icon, fg_text, fg_icon);
}

/// 按钮内容（图标 + 文字）的唯一排版：图标 14、gap 6，整组按实测文字宽度居中。
#[allow(clippy::too_many_arguments)]
unsafe fn button_content(
    g: *mut c_void, hdc: HDC, x: f32, y: f32, w: f32, h: f32,
    label_text: &str, icon: Option<Icon>, fg_text: u32, fg_icon: u32,
) {
    let cy = y + h * 0.5;
    match (label_text.is_empty(), icon) {
        (false, Some(ic)) => {
            // 总宽与图标/文字位置都来自 layout 的同一组常量，宽度测量不再错位
            let gap = crate::layout::BTN_ICON_GAP;
            let ic_sz = crate::layout::BTN_ICON;
            let tw = text_w(hdc, label_text, F_SM, W_SEMI) as f32;
            let total = tw + gap;
            let start = x + (w - total) * 0.5;
            draw_icon(g, hdc, ic, start + ic_sz * 0.5, cy, ic_sz, fg_icon);
            text_center_y(hdc, label_text, start + gap, cy, fg_text, F_SM, W_SEMI);
        }
        (false, None) => {
            let tw = text_w(hdc, label_text, F_SM, W_SEMI) as f32;
            text_center_y(hdc, label_text, x + (w - tw) * 0.5, cy, fg_text, F_SM, W_SEMI);
        }
        (true, Some(ic)) => {
            draw_icon(g, hdc, ic, x + w * 0.5, cy, 16.0, fg_icon);
        }
        (true, None) => {}
    }
}

/// 页内小标题：左侧强调色短竖条 + 标题，给页面一个更明确的层级锚点。
pub(crate) unsafe fn subhead(g: *mut c_void, hdc: HDC, x: f32, cy: f32, title: &str, width: f32) {
    fill_round(g, x, cy - 7.5, 3.0, 15.0, 1.5, g_accent());
    label(hdc, title, x + 12.0, cy, (width - 12.0) * 0.6, c_text(), F_XL, W_BOLD);
}

/// 页标题 + 紧随其后的计数（设计稿 `.hello` / `.view-title` 的 `span`：
/// 14/400、`margin-left:10px`）。
///
/// 以前每个页面各自硬编码 `x + 92` / `x + 110` / `x + 70`，标题字数一变
/// 就和计数粘在一起或隔开一大段。这里按**实测标题宽 + 10** 定位，一次修好所有页。
pub(crate) unsafe fn title_with_meta(
    hdc: HDC, x: f32, cy: f32, title: &str, meta: &str, max_w: f32,
) {
    label(hdc, title, x, cy, max_w, c_text(), F_4XL, W_BOLD);
    if meta.is_empty() { return; }
    let tw = crate::render::gfx::text_w(hdc, title, F_4XL, W_BOLD) as f32;
    label(hdc, meta, x + tw + 10.0, cy, (max_w - tw - 10.0).max(40.0),
          c_text2(), F_LG, W_REG);
}

/// 卡片底：上亮下暗的柔和渐变 + 1px 描边，统一所有卡片/面板的外观。
pub(crate) unsafe fn card(
    g: *mut c_void, x: f32, y: f32, w: f32, h: f32, radius: f32,
) {
    fill_round_grad_v(g, x, y, w, h, radius, g_card_top(), g_card_bottom());
    stroke_round(g, x, y, w, h, radius, g_line());
}

/// 圆角描边（1px）。
/// 任意线宽圆角描边；1px 版本走 `stroke_round`。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn stroke_round_w(
    g: *mut c_void, x: f32, y: f32, w: f32, h: f32, radius: f32, color: u32, width: f32,
) {
    let pen = crate::render::gfx::cached_pen(color, width);
    if !pen.is_null() {
        let inset = width * 0.5;
        let p = rounded_path(x + inset, y + inset, w - width, h - width, radius);
        GdipDrawPath(g, pen, p);
        GdipDeletePath(p);
    }
}

pub(crate) unsafe fn stroke_round(
    g: *mut c_void, x: f32, y: f32, w: f32, h: f32, radius: f32, color: u32,
) {
    stroke_round_w(g, x, y, w, h, radius, color, 1.0);
}

/// 开关：`on` 时 accent 底 + 右侧圆点；带悬停 / 按压反馈。
/// 整行可点时由调用方传入该行的 hover / press。
pub(crate) unsafe fn switch_ex(g: *mut c_void, x: f32, y: f32, on: bool, hot: bool, press: bool) {
    let w = 40.0;
    let h = 22.0;
    // 设计稿 `.switch{background:var(--line-2)}`，开启时 `background:var(--accent)`；
    // 轨道用 `ctrl_line` / 大色块填充，保证边界清晰
    fill_round(g, x, y, w, h, h * 0.5, if on { g_accent_fill() } else { g_ctrl_line() });
    let ov = press_fill(hot, press);
    if ov != 0 {
        fill_round(g, x, y, w, h, h * 0.5, ov);
    }
    let cx = if on { x + w - 11.0 } else { x + 11.0 };
    // 按压时圆点略放大，给一点即时触感；极细描边让白点在亮色轨道上也有轮廓
    let r = if press { 8.5 } else { 8.0 };
    fill_round(g, cx - r, y + h * 0.5 - r, r * 2.0, r * 2.0, r, ga(255, (255, 255, 255)));
    stroke_round(g, cx - r, y + h * 0.5 - r, r * 2.0, r * 2.0, r, ga(36, (0, 0, 0)));
}

/// 分段控件：按给定的按钮矩形绘制互斥选项，保证绘制与命中完全同源。
pub(crate) unsafe fn segmented_group(
    g: *mut c_void, hdc: HDC, rects: &[winapi::shared::windef::RECT],
    items: &[&str], active: usize,
) {
    if rects.is_empty() || rects.len() != items.len() {
        return;
    }
    let first = rects[0];
    let last = rects[rects.len() - 1];
    let (x, y) = (first.left as f32 - 4.0, first.top as f32 - 4.0);
    let w = (last.right - first.left) as f32 + 8.0;
    let h = (first.bottom - first.top) as f32 + 8.0;
    fill_round(g, x, y, w, h, R_MD, g_panel2());
    stroke_round(g, x, y, w, h, R_MD, g_ctrl_line());
    for (i, item) in items.iter().enumerate() {
        let r = rects[i];
        let (rx, ry) = (r.left as f32, r.top as f32);
        let (rw, rh) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        if i == active {
            fill_round(g, rx, ry, rw, rh, R_SM, g_accent_fill());
        }
        let (col, wt) = if i == active {
            (crate::theme::c_on_accent(), W_SEMI)
        } else {
            (crate::theme::c_text2(), W_REG)
        };
        let tw = text_w(hdc, item, F_XS, wt) as f32;
        text_center_y(hdc, item, rx + (rw - tw) * 0.5, ry + rh * 0.5, col, F_XS, wt);
    }
}

/// 进度轨：3px 轨道 + 已播填充，`f` 为 0..1。
pub(crate) unsafe fn progress_track(g: *mut c_void, x: f32, y: f32, w: f32, h: f32, f: f32) {
    let f = f.clamp(0.0, 1.0);
    let r = h * 0.5;
    fill_round(g, x, y, w, h, r, ga(30, th().t1));
    if f > 0.0 {
        let fw = (w * f).max(h);
        fill_round_grad(g, x, y, fw, h, r, g_accent(), g_accent2());
    }
}

/// 行悬停/选中底：统一列表行（歌曲 / 歌手 / 专辑 / 队列）。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn row_bg(
    g: *mut c_void, x: f32, y: f32, w: f32, h: f32,
    hover: bool, picked: bool, held: bool,
) {
    let fill = if held || picked { th().active_a }
               else if hover { fade_a(th().hover_a, hover_mix()) } else { return };
    if (fill >> 24) == 0 { return; }
    fill_round(g, x, y, w, h, R_MD, fill);
}

/// 当前播放指示：左侧 3px 竖条（设计稿 `width:3px;height:20px;border-radius:2px`）。
pub(crate) unsafe fn playing_bar(g: *mut c_void, x: f32, cy: f32) {
    fill_round(g, x, cy - 10.0, 3.0, 20.0, 2.0, g_accent());
}

/// 当前播放的三根均衡器竖条：列表与队列共用（替代不统一的系统 Wave 字形）。
/// 保持静态：跳动需要播放期间以 8–10Hz 重绘整块列表面板，与 §10.17 前台播放 CPU 预算冲突，
/// 按 P3-26 的取舍保留静态显示。
pub(crate) unsafe fn eq_bars(g: *mut c_void, cx: f32, cy: f32, color: u32) {
    let base = cy + 6.0;
    for (dx, h) in [(-4.0f32, 6.0f32), (0.0, 12.0), (4.0, 8.0)] {
        fill_round(g, cx + dx - 1.0, base - h, 2.0, h, 1.0, color);
    }
}

/// 页内工具按钮（网格 / 列表切换、队列页操作）：胶囊 + 图标 + 文字。
/// `on` = 当前选中（accent 柔和底 + accent 文字）；`hot` = 悬停。
pub(crate) unsafe fn tool_button(
    g: *mut c_void, hdc: HDC, r: winapi::shared::windef::RECT,
    text: &str, icon: Option<Icon>, on: bool, hot: bool,
) {
    tool_button_ex(g, hdc, r, text, icon, on, hot, false, true);
}

/// 带禁用态与按压态的工具胶囊。禁用时文字/图标弱化为 t3，仍保留轮廓。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn tool_button_ex(
    g: *mut c_void, hdc: HDC, r: winapi::shared::windef::RECT,
    text: &str, icon: Option<Icon>, on: bool, hot: bool, press: bool, enabled: bool,
) {
    let x = r.left as f32;
    let y = r.top as f32;
    let w = (r.right - r.left) as f32;
    let h = (r.bottom - r.top) as f32;
    let hot = hot && enabled;
    let press = press && enabled;
    let bg = if on && enabled {
        th().accent_soft
    } else if press {
        th().active_a
    } else if hot {
        fade_a(th().hover_a, hover_mix())
    } else {
        0
    };
    if bg != 0 {
        fill_round(g, x, y, w, h, h * 0.5, bg);
    }
    // 设计稿 `.tool-btn{border:1px solid var(--line-2)}`：选中态背景 accent-soft 且无描边
    if !on {
        stroke_round(g, x, y, w, h, h * 0.5, if enabled { g_ctrl_line() } else { g_line() });
    }
    let fg_text = if !enabled { crate::theme::c_mute() }
                  else if on { crate::theme::c_accent_text() }
                  else if hot { c_text() } else { c_text2() };
    let fg_icon = if !enabled { g_mute() }
                  else if on { crate::theme::g_accent_text() }
                  else if hot { g_text() } else { g_text2() };
    let fs = F_XS;
    let tw = text_w(hdc, text, fs, if on { W_SEMI } else { W_REG }) as f32;
    let iw = if icon.is_some() { 14.0 + 6.0 } else { 0.0 };
    let start = x + (w - tw - iw) * 0.5;
    if let Some(ic) = icon {
        draw_icon(g, hdc, ic, start + 7.0, y + h * 0.5, 14.0, fg_icon);
    }
    text_center_y(hdc, text, start + iw, y + h * 0.5, fg_text, fs,
                  if on { W_SEMI } else { W_REG });
}

/// 只读分段：展示当前生效值，不可点、无悬停/按压反馈。
/// 与可点的 `segmented_group` 区分：激活项用柔和底 + 强调色文字，而不是实心色块。
pub(crate) unsafe fn segmented_readonly(
    g: *mut c_void, hdc: HDC, rects: &[winapi::shared::windef::RECT],
    items: &[&str], active: usize,
) {
    if rects.is_empty() || rects.len() != items.len() {
        return;
    }
    let first = rects[0];
    let last = rects[rects.len() - 1];
    let (x, y) = (first.left as f32 - 4.0, first.top as f32 - 4.0);
    let w = (last.right - first.left) as f32 + 8.0;
    let h = (first.bottom - first.top) as f32 + 8.0;
    fill_round(g, x, y, w, h, R_MD, g_panel2());
    stroke_round(g, x, y, w, h, R_MD, g_ctrl_line());
    for (i, item) in items.iter().enumerate() {
        let r = rects[i];
        let (rx, ry) = (r.left as f32, r.top as f32);
        let (rw, rh) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        let (col, wt) = if i == active {
            fill_round(g, rx, ry, rw, rh, R_SM, th().accent_soft);
            (crate::theme::c_accent_text(), W_SEMI)
        } else {
            (crate::theme::c_mute(), W_REG)
        };
        let tw = text_w(hdc, item, F_XS, wt) as f32;
        text_center_y(hdc, item, rx + (rw - tw) * 0.5, ry + rh * 0.5, col, F_XS, wt);
    }
}

/// 播放时钟的栈上文本：逐行绘制不再为 `分:秒` 申请一次堆内存。
pub(crate) struct ClockBuf {
    buf: [u8; 24],
    len: usize,
}

impl std::ops::Deref for ClockBuf {
    type Target = str;
    fn deref(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl std::fmt::Display for ClockBuf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self)
    }
}

/// 播放时钟：`分:秒`，超过一小时继续累加分钟（与播放器常见行为一致）。
pub(crate) fn fmt_clock(secs: u64) -> ClockBuf {
    let mut buf = [0u8; 24];
    let len = {
        use std::io::Write;
        let mut w = &mut buf[..];
        let _ = write!(&mut w, "{}:{:02}", secs / 60, secs % 60);
        24 - w.len()
    };
    ClockBuf { buf, len }
}

/// 概览时长的三种展示口径，调用处只选语义，不各自决定补零与单位。
#[derive(Clone, Copy)]
pub(crate) enum SpanStyle {
    /// 首页：「58 分钟」「1 小时 07 分」
    Home,
    /// 歌单：含秒「1 小时 2 分 3 秒」
    Detailed,
    /// 设置统计：分钟级「1 小时 2 分」
    Compact,
}

pub(crate) fn fmt_span(secs: u32, style: SpanStyle) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        match style {
            SpanStyle::Home => format!("{h} 小时 {m:02} 分"),
            SpanStyle::Detailed => format!("{h} 小时 {m} 分 {s} 秒"),
            SpanStyle::Compact => format!("{h} 小时 {m} 分"),
        }
    } else if m > 0 {
        match style {
            SpanStyle::Home => format!("{m} 分钟"),
            SpanStyle::Detailed => format!("{m} 分 {s} 秒"),
            SpanStyle::Compact => format!("{m} 分"),
        }
    } else {
        format!("{s} 秒")
    }
}

/// 封面唯一回退链：有图按遮罩环绘制，无图统一灰色背景（不再按索引取彩色渐变）。
/// `ring` 由调用处按所在表面与行状态计算，保证圆角边缘不露底色。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn cover_or_gradient(
    g: *mut c_void, s: &crate::state::State, ti: usize, _grad_idx: usize,
    x: f32, y: f32, size: f32, radius: f32, ring: u32,
) {
    if let Some(c) = s.track_cover(ti) {
        c.paint_on(g, x, y, size, radius, ring);
    } else {
        fill_round(g, x, y, size, size, radius, crate::theme::g_cover_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_and_span_formats_are_stable() {
        assert_eq!(&*fmt_clock(0), "0:00");
        assert_eq!(&*fmt_clock(3599), "59:59");
        assert_eq!(&*fmt_clock(3725), "62:05");
        assert_eq!(fmt_span(42, SpanStyle::Home), "42 秒");
        assert_eq!(fmt_span(3600 + 7 * 60, SpanStyle::Home), "1 小时 07 分");
        assert_eq!(fmt_span(3725, SpanStyle::Detailed), "1 小时 2 分 5 秒");
        assert_eq!(fmt_span(3725, SpanStyle::Compact), "1 小时 2 分");
    }
}
