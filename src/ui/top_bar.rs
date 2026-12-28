//! 顶栏：返回 / 前进 / 搜索框 / 主题 / 设置 / 窗口三键（设计稿布局）。
use winapi::ctypes::c_void;
use winapi::shared::windef::{HDC, HWND};
use winapi::um::winuser::{GetFocus, IsZoomed};

use crate::layout::{rect_hit, Layout};
use crate::render::gfx::{draw_icon, fill_round};
use crate::state::State;
use crate::theme::scale::*;
use crate::theme::{
    close_fill, g_line, g_line2, g_mute,
    g_text, g_text2, ga, search_bg, th,
};
use crate::ui::icons::Icon;
use crate::ui::ids;
use crate::ui::Hit;

// 顶栏 7 键：0 返回 / 1 前进 / 2 主题 / 3 设置 / 4 最小化 / 5 最大化 / 6 关闭
fn topbar_btn_id(i: usize) -> u8 {
    match i {
        0 => ids::NAV_BACK,
        1 => ids::NAV_FORWARD,
        2 => ids::THEME,
        3 => ids::SETTINGS_BTN,
        4 => ids::WIN_MIN,
        5 => ids::WIN_MAX,
        _ => ids::WIN_CLOSE,
    }
}

pub(crate) unsafe fn draw_titlebar(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    // 主区顶栏底 + 底线
    fill_round(g, l.main_x, 0.0, l.main_w, crate::layout::TOPBAR_H, 0.0,
               ga(255, th().bg));
    fill_round(g, l.main_x, crate::layout::TOPBAR_H - 1.0, l.main_w, 1.0, 0.0, g_line());

    let cy = crate::layout::TOPBAR_H * 0.5;

    // 搜索框
    let sb = l.search_box();
    let (sx, sy) = (sb.left as f32, sb.top as f32);
    let (sw, sh) = ((sb.right - sb.left) as f32, (sb.bottom - sb.top) as f32);
    let editing = crate::EDIT_HWND != 0 && GetFocus() == crate::EDIT_HWND as HWND;
    let spress = s.pressed_btn == ids::SEARCH_FIELD || crate::EDIT_PRESSED;
    fill_round(g, sx, sy, sw, sh, sh * 0.5, ga(255, search_bg()));
    // 原型 v2 `.search{border:1px solid line-2}`，聚焦 `border-color:accent` + 3px accent-soft 光晕
    crate::ui::widgets::stroke_round_w(g, sx, sy, sw, sh, sh * 0.5,
                                      if editing || spress { crate::theme::g_accent() } else { g_line2() }, 1.0);
    if editing {
        crate::ui::widgets::stroke_round_w(g, sx - 3.0, sy - 3.0, sw + 6.0, sh + 6.0,
                                          (sh + 6.0) * 0.5, th().accent_soft, 3.0);
    }
    // `.search{padding:0 12px 0 14px;gap:9px}`：15px 放大镜中心 = 14 + 7.5。
    draw_icon(g, hdc, Icon::Search, sx + 21.5, cy, 15.0, g_mute());
    // 有输入时在搜索框右端显示清空按钮（20×20 圆形，×11）
    if !s.search_input.is_empty() || !s.search_query.is_empty() {
        let cb = l.search_clear_btn();
        let hot = s.hover_btn == ids::SEARCH_CLEAR;
        if hot {
            fill_round(g, cb.left as f32, cb.top as f32,
                       (cb.right - cb.left) as f32, (cb.bottom - cb.top) as f32,
                       10.0, crate::ui::widgets::press_fill(true, false));
        }
        draw_icon(g, hdc, Icon::Close, (cb.left + cb.right) as f32 * 0.5,
                  (cb.top + cb.bottom) as f32 * 0.5, 11.0,
                  if hot { g_text() } else { g_mute() });
    }
    // 占位由 EDIT 自己画（`search_edit::paint_placeholder`）。canvas 画的会被
    // 子窗口整块盖掉，这里不再重复绘制，否则会拼出两层字。

    // 右侧 7 键
    {
        // 设置与窗口三键之间的分隔线
        let a = l.topbar_btn(3);
        let b = l.topbar_btn(4);
        let sx = ((a.right + b.left) as f32) * 0.5;
        fill_round(g, sx - 0.5, cy - 9.0, 1.0, 18.0, 0.0, g_line2());
    }
    for i in 0..7 {
        let b = l.topbar_btn(i);
        let id = topbar_btn_id(i);
        // 返回 / 前进在空历史时禁用：不画实心圆、不响应悬停
        let enabled = match i {
            0 => !s.hist_back.is_empty(),
            1 => !s.hist_fwd.is_empty(),
            _ => true,
        };
        let hot = enabled && s.hover_btn == id;
        let press = enabled && s.pressed_btn == id;
        let (bx, by) = (b.left as f32, b.top as f32);
        let (bw, bh) = ((b.right - b.left) as f32, (b.bottom - b.top) as f32);
        let close = i == 6;
        // 禁用态（空历史返回/前进）：整键 35% 不透明（原型 `.round:disabled{opacity:.35}`）
        let bg = th().bg;
        let dim = |c: (u8, u8, u8)| crate::theme::blend(c, bg, 0.65);
        if i < 2 {
            // 返回 / 前进：`panel` 底 + 1px `line-2` 描边圆形按钮
            fill_round(g, bx, by, bw, bh, bw * 0.5,
                       crate::theme::ga(255, if enabled { th().panel } else { dim(th().panel) }));
            if enabled {
                let fill = crate::ui::widgets::press_fill(hot, press);
                if fill != 0 { fill_round(g, bx, by, bw, bh, bw * 0.5, fill); }
            }
            crate::ui::widgets::stroke_round(g, bx, by, bw, bh, bw * 0.5,
                if !enabled { crate::ui::widgets::fade_a(th().line2_a, 0.35) }
                else if hot || press { crate::theme::g_ctrl_line() } else { g_line2() });
        } else if close {
            let fill = close_fill(hot, press);
            if fill != 0 { fill_round(g, bx, by, bw, bh, R_MD, fill); }
        } else {
            let fill = crate::ui::widgets::press_fill(hot, press);
            if fill != 0 { fill_round(g, bx, by, bw, bh, R_MD, fill); }
        }
        let col = if close && (hot || press) { ga(255, (255, 255, 255)) }
                  else if i < 2 {
                      if !enabled { crate::theme::ga(255, dim(th().t2)) }
                      else if hot || press { g_text() } else { g_text2() }
                  }
                  else if hot || press { g_text() } else { g_mute() };
        let (ic, sz) = match i {
            0 => (Icon::ChevronLeft, 14.0),
            1 => (Icon::ChevronRight, 14.0),
            2 => (if crate::theme::is_dark() { Icon::Moon } else { Icon::Sun }, 16.0),
            3 => (Icon::Gear, 16.0),
            4 => (Icon::Minimize, 16.0),
            5 => (if IsZoomed(crate::l_hwnd()) != 0 { Icon::Restore } else { Icon::Maximize }, 16.0),
            _ => (Icon::Close, 16.0),
        };
        draw_icon(g, hdc, ic, bx + bw * 0.5, by + bh * 0.5, sz, col);
    }
}

pub(crate) fn hit(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) -> bool {
    if y >= crate::layout::TOPBAR_H || x < l.main_x {
        return false;
    }
    for i in 0..7 {
        if rect_hit(&l.topbar_btn(i), x, y) {
            h.btn = topbar_btn_id(i);
            return true;
        }
    }
    if (!s.search_input.is_empty() || !s.search_query.is_empty())
        && rect_hit(&l.search_clear_btn(), x, y) {
        h.btn = ids::SEARCH_CLEAR;
        return true;
    }
    if rect_hit(&l.search_box(), x, y) {
        h.btn = ids::SEARCH_FIELD;
        return true;
    }
    // 顶栏空白 = 拖动窗口
    h.btn = ids::CAPTION;
    true
}
