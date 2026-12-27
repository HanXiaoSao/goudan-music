//! 关闭确认对话框（自绘，模态覆盖层）与歌单删除确认框。
//!
//! 用自绘而不是 `TaskDialog`：项目没有 comctl32 v6 manifest，TaskDialog 在
//! 部分机器上根本导不出来；而且自绘能保证配色、圆角、字体与主界面完全一致。
//!
//! 结果落在 `Config::close_action`：0 = 每次询问 / 1 = 最小化到托盘 / 2 = 直接退出。
use winapi::ctypes::c_void;
use winapi::shared::windef::{HDC, RECT};

use crate::layout::{rect_hit, Layout};
use crate::render::elevate::{elevate, Level};
use crate::render::gfx::{fill_round, text, text_center_y, text_w, GdipDrawLine};
use crate::state::State;
use crate::theme::scale::*;
use crate::theme::{
    argb, c_mute, c_on_accent, c_text, c_text2, g_accent_text, g_panel, hov, th,
};
use crate::ui::widgets;
use crate::ui::Hit;

/// 三个可点区域
pub(crate) const BTN_TRAY: u8 = crate::ui::ids::CONFIRM_TRAY;
pub(crate) const BTN_QUIT: u8 = crate::ui::ids::CONFIRM_QUIT;
pub(crate) const BTN_REMEMBER: u8 = crate::ui::ids::CONFIRM_CHECK;
/// 点卡片外 = 取消。以前这里返回 btn 0 把点击吞掉，一旦 `close_ask` 卡住
/// 就再也点不开任何东西（表现为"点关闭没反应"）。
pub(crate) const BTN_CANCEL: u8 = crate::ui::ids::CONFIRM_OUTSIDE;

/// 共用弹窗卡片：阴影 + 面板，返回卡片矩形。两种确认框共用同一套视觉。
unsafe fn modal_card(g: *mut c_void, l: &Layout) -> RECT {
    let c = l.confirm_card();
    let (cx, cy) = (c.left as f32, c.top as f32);
    let (cw, ch) = ((c.right - c.left) as f32, (c.bottom - c.top) as f32);
    elevate(g, cx, cy, cw, ch, R_XL, Level::Raised);
    fill_round(g, cx, cy, cw, ch, R_XL, g_panel());
    c
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModalKind {
    Secondary,
    Primary,
    Danger,
}

/// 确认框胶囊按钮：两处弹窗共用同一套描边 / 主色 / 危险色与字号。
/// Primary 用大色块填充 + 深墨色文字；Danger 用红色实心 + 白字，语义更明确。
unsafe fn modal_btn(g: *mut c_void, hdc: HDC, r: RECT, label: &str,
                    kind: ModalKind, hot: bool, press: bool) {
    let (rx, ry) = (r.left as f32, r.top as f32);
    let (rw, rh) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let radius = rh * 0.5;
    match kind {
        ModalKind::Secondary => {
            let fill = widgets::press_fill(hot, press);
            if fill != 0 {
                fill_round(g, rx, ry, rw, rh, radius, fill);
            }
            widgets::stroke_round_w(g, rx, ry, rw, rh, radius,
                                    if hot { hov(72) } else { hov(56) }, 1.0);
        }
        ModalKind::Primary => {
            let base = th().accent_fill;
            let bg = if press {
                crate::theme::blend(base, (0, 0, 0), 0.18)
            } else if hot {
                crate::theme::blend(base, (255, 255, 255), 0.14)
            } else {
                base
            };
            fill_round(g, rx, ry, rw, rh, radius, crate::theme::ga(255, bg));
        }
        ModalKind::Danger => {
            let base = th().close_hover;
            let bg = if press {
                crate::theme::blend(base, (0, 0, 0), 0.16)
            } else if hot {
                crate::theme::blend(base, (255, 255, 255), 0.14)
            } else {
                base
            };
            fill_round(g, rx, ry, rw, rh, radius, crate::theme::ga(255, bg));
        }
    }
    let col = match kind {
        ModalKind::Secondary => if hot { c_text() } else { c_text2() },
        ModalKind::Primary => c_on_accent(),
        ModalKind::Danger => crate::theme::rgb((255, 255, 255)),
    };
    let tw = text_w(hdc, label, F_SM, W_SEMI) as f32;
    text_center_y(hdc, label, rx + (rw - tw) * 0.5, ry + rh * 0.5, col, F_SM, W_SEMI);
}

pub(crate) unsafe fn draw(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    if !s.close_ask && s.pl_delete_ask.is_none() {
        return;
    }
    // 弹入：遮罩透明度随进度淡入；卡片与内容轻微上浮 + 6px 位移（GDI 文字与 GDI+ 图形同步偏移）
    let p = crate::anim::progress(s.anim_pop_at, crate::anim::now_ms(), crate::anim::D_POP);
    // 遮罩：压暗整窗，但不要纯黑（保留一点背景轮廓，和系统模态一致）。
    // 遮罩不参与弹入位移，避免顶部露出未压暗的一条。
    fill_round(g, 0.0, 0.0, l.w, l.h, 0.0, argb((112.0 * p) as u8, 0, 0, 0));
    let dy = (1.0 - p) * 6.0;
    let mut st: u32 = 0;
    let saved = dy > 0.01 && crate::render::gfx::GdipSaveGraphics(g, &mut st) == 0;
    if dy > 0.01 {
        crate::render::gfx::GdipTranslateWorldTransform(g, 0.0, dy, 0);
        crate::render::gfx::set_offset(0.0, dy);
    }
    if s.close_ask {
        draw_close_dialog(g, hdc, s, l);
    } else if let Some(pi) = s.pl_delete_ask {
        draw_playlist_delete(g, hdc, s, l, pi);
    }
    if dy > 0.01 {
        crate::render::gfx::set_offset(0.0, 0.0);
        if saved {
            crate::render::gfx::GdipRestoreGraphics(g, st);
        } else {
            crate::render::gfx::GdipResetWorldTransform(g);
        }
    }
}

/// 歌单删除确认：与退出确认同一套遮罩、卡片与按钮。
unsafe fn draw_playlist_delete(g: *mut c_void, hdc: HDC, s: &State, l: &Layout, pi: usize) {
    let name = s.cfg.playlists.get(pi).map(|p| p.name.as_str()).unwrap_or("");
    let c = modal_card(g, l);
    let (cx, cy) = (c.left as f32, c.top as f32);
    text(hdc, "删除歌单？", (cx + 20.0) as i32, (cy + 24.0) as i32, c_text(), F_XL, W_BOLD);
    text(hdc, &format!("确定删除歌单《{name}》吗？"), (cx + 20.0) as i32,
         (cy + 58.0) as i32, c_text2(), F_SM, W_REG);
    text(hdc, "曲库里的歌曲不会受影响。", (cx + 20.0) as i32, (cy + 80.0) as i32,
         c_mute(), F_SM, W_REG);
    for (i, label) in ["取消", "删除歌单"].iter().enumerate() {
        let r = l.confirm_btn(i);
        let (id, kind) = if i == 0 {
            (crate::ui::ids::CONFIRM_PL_CANCEL, ModalKind::Secondary)
        } else {
            (crate::ui::ids::CONFIRM_PL_DELETE, ModalKind::Danger)
        };
        modal_btn(g, hdc, r, label, kind, s.hover_btn == id, s.pressed_btn == id);
    }
    let b0 = l.confirm_btn(0);
    text_center_y(hdc, "Esc 取消", cx + 20.0, (b0.top + b0.bottom) as f32 * 0.5,
                  c_mute(), F_XS, W_REG);
}

unsafe fn draw_close_dialog(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let c = modal_card(g, l);
    let (cx, cy) = (c.left as f32, c.top as f32);

    // 标题
    text(hdc, "退出狗蛋音乐？", (cx + 20.0) as i32, (cy + 22.0) as i32, c_text(), F_XL, W_BOLD);
    // 说明
    text(hdc, "关闭窗口后音乐将停止播放。", (cx + 20.0) as i32, (cy + 52.0) as i32,
         c_mute(), F_SM, W_REG);
    text(hdc, "也可以改为最小化到托盘，继续在后台听。", (cx + 20.0) as i32,
         (cy + 74.0) as i32, c_mute(), F_SM, W_REG);

    // 复选框
    let cb = l.confirm_check();
    let (bx, by) = (cb.left as f32, cb.top as f32);
    let box_hot = s.hover_btn == BTN_REMEMBER;
    widgets::stroke_round_w(
        g, bx, by, 20.0, 20.0, 3.0,
        if box_hot { g_accent_text() } else { hov(70) }, 1.4);
    if s.close_remember {
        // 勾：两段折线，使用有上限的缓存画笔。
        let p2 = crate::render::gfx::cached_pen(g_accent_text(), 1.8);
        if !p2.is_null() {
            GdipDrawLine(g, p2, bx + 4.5, by + 10.0, bx + 8.5, by + 14.5);
            GdipDrawLine(g, p2, bx + 8.5, by + 14.5, bx + 15.5, by + 5.5);
        }
    }
    text_center_y(hdc, "记住我的选择", bx + 28.0, by + 10.0,
                  if box_hot { c_text() } else { c_text2() }, F_XS, W_REG);

    // 两个动作键
    for (i, label) in ["最小化到托盘", "退出"].iter().enumerate() {
        let r = l.confirm_btn(i);
        let id = if i == 0 { BTN_TRAY } else { BTN_QUIT };
        let kind = if i == 0 { ModalKind::Secondary } else { ModalKind::Primary };
        modal_btn(g, hdc, r, label, kind,
                  s.hover_btn == id, s.pressed_btn == id);
    }

    // 提示：Esc 关闭对话框（等同什么都没有发生）
    let b0 = l.confirm_btn(0);
    text_center_y(hdc, "Esc 取消", cx + 20.0, (b0.top + b0.bottom) as f32 * 0.5,
                  c_mute(), F_XS, W_REG);
}

/// 对话框开着时吞掉所有点击：只认卡片里的三个区域。
pub(crate) fn hit(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) -> bool {
    if s.pl_delete_ask.is_some() {
        if rect_hit(&l.confirm_btn(0), x, y) {
            h.btn = crate::ui::ids::CONFIRM_PL_CANCEL;
        } else if rect_hit(&l.confirm_btn(1), x, y) {
            h.btn = crate::ui::ids::CONFIRM_PL_DELETE;
        } else {
            h.btn = BTN_CANCEL;
        }
        return true;
    }
    if !s.close_ask { return false; }
    // 复选框命中区放宽到「框 + 文字」，点文字也能勾上
    let cb = l.confirm_check();
    if x >= cb.left as f32 - 4.0 && x <= cb.left as f32 + 136.0
        && y >= cb.top as f32 - 6.0 && y <= cb.bottom as f32 + 6.0 {
        h.btn = BTN_REMEMBER;
        return true;
    }
    if rect_hit(&l.confirm_btn(0), x, y) {
        h.btn = BTN_TRAY;
        return true;
    }
    if rect_hit(&l.confirm_btn(1), x, y) {
        h.btn = BTN_QUIT;
        return true;
    }
    // 卡片外 = 取消（点穿到底下列表仍然不行，但弹窗必须能关掉）
    h.btn = BTN_CANCEL;
    true
}
