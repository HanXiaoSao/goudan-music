//! 关闭确认对话框（自绘，模态覆盖层）与歌单删除确认框。
//!
//! 原型 v2 `.modal-card`：420 宽、panel 填充 + 1px line-2 边 + r14 + 轻阴影；
//! 标题 16/700、说明 12/t3、16px 复选框、底部三键（幽灵取消 + 主/次 + 危险红）。
use winapi::ctypes::c_void;
use winapi::shared::windef::{HDC, RECT};

use crate::layout::{rect_hit, Layout};
use crate::render::elevate::{elevate, Level};
use crate::render::gfx::{draw_icon, fill_round, text, text_center_y, text_w};
use crate::state::State;
use crate::theme::scale::*;
use crate::theme::{
    argb, c_mute, c_on_accent, c_text, c_text2, g_accent_fill, g_panel, th,
};
use crate::ui::icons::Icon;
use crate::ui::widgets;
use crate::ui::Hit;

/// 三个可点区域
pub(crate) const BTN_TRAY: u8 = crate::ui::ids::CONFIRM_TRAY;
pub(crate) const BTN_QUIT: u8 = crate::ui::ids::CONFIRM_QUIT;
pub(crate) const BTN_REMEMBER: u8 = crate::ui::ids::CONFIRM_CHECK;
/// 点卡片外 / 取消键 = 取消。
pub(crate) const BTN_CANCEL: u8 = crate::ui::ids::CONFIRM_OUTSIDE;

const CLOSE_BTNS: [&str; 3] = ["取消", "最小化到托盘", "退出"];
const DELETE_BTNS: [&str; 2] = ["取消", "删除歌单"];

/// 共用弹窗卡片：阴影 + 面板 + 1px line-2 描边，返回卡片矩形。
unsafe fn modal_card(g: *mut c_void, l: &Layout, check: bool) -> RECT {
    let c = l.confirm_card(check);
    let (cx, cy) = (c.left as f32, c.top as f32);
    let (cw, ch) = ((c.right - c.left) as f32, (c.bottom - c.top) as f32);
    elevate(g, cx, cy, cw, ch, R_XL, Level::Raised);
    fill_round(g, cx, cy, cw, ch, R_XL, g_panel());
    widgets::stroke_round(g, cx, cy, cw, ch, R_XL, crate::theme::g_line2());
    c
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModalKind {
    Ghost,
    Primary,
    Danger,
}

/// 确认框胶囊按钮（高 34、padding 0 18、12/600）：两处弹窗共用。
unsafe fn modal_btn(g: *mut c_void, hdc: HDC, r: RECT, label: &str,
                    kind: ModalKind, hot: bool, press: bool) {
    let (rx, ry) = (r.left as f32, r.top as f32);
    let (rw, rh) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let radius = rh * 0.5;
    match kind {
        ModalKind::Ghost => {
            let fill = widgets::press_fill(hot, press);
            if fill != 0 {
                fill_round(g, rx, ry, rw, rh, radius, fill);
            }
            widgets::stroke_round(g, rx, ry, rw, rh, radius,
                                  if hot { crate::theme::g_ctrl_line() } else { crate::theme::g_line2() });
        }
        ModalKind::Primary => {
            fill_round(g, rx, ry, rw, rh, radius, g_accent_fill());
            if press {
                fill_round(g, rx, ry, rw, rh, radius, argb(26, 0, 0, 0));
            } else if hot {
                let a = (26.0 * widgets::hover_mix()) as u8;
                fill_round(g, rx, ry, rw, rh, radius, argb(a, 255, 255, 255));
            }
        }
        ModalKind::Danger => {
            let base = th().close_hover;
            let bg = if press {
                crate::theme::blend(base, (0, 0, 0), 0.16)
            } else if hot {
                crate::theme::blend(base, (255, 255, 255), 0.12)
            } else {
                base
            };
            fill_round(g, rx, ry, rw, rh, radius, crate::theme::ga(255, bg));
        }
    }
    let col = match kind {
        ModalKind::Ghost => if hot { c_text() } else { c_text2() },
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
    // 弹入：遮罩透明度随进度淡入；卡片与内容轻微上浮 + 6px 位移
    let p = crate::anim::progress(s.anim_pop_at, crate::anim::now_ms(), crate::anim::D_POP);
    // 遮罩：深色 rgba(0,0,0,.44)；浅色 rgba(30,34,50,.28)
    let (mr, mg, mb, ma) = if crate::theme::is_dark() {
        (0u8, 0u8, 0u8, 112u8)
    } else {
        (30u8, 34u8, 50u8, 71u8)
    };
    fill_round(g, 0.0, 0.0, l.w, l.h, 0.0, argb((ma as f32 * p) as u8, mr, mg, mb));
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

/// 歌单删除确认：危险红实心按钮。
unsafe fn draw_playlist_delete(g: *mut c_void, hdc: HDC, s: &State, l: &Layout, pi: usize) {
    let name = s.cfg.playlists.get(pi).map(|p| p.name.as_str()).unwrap_or("");
    let c = modal_card(g, l, false);
    let (cx, cy) = (c.left as f32, c.top as f32);
    text(hdc, &format!("删除歌单「{name}」？"), (cx + 20.0) as i32, (cy + 20.0) as i32,
         c_text(), F_XL, W_BOLD);
    text(hdc, "歌单将被删除，曲库里的歌曲文件不受影响。", (cx + 20.0) as i32,
         (cy + 47.0) as i32, c_mute(), F_SM, W_REG);
    let ids_arr = [crate::ui::ids::CONFIRM_PL_CANCEL, crate::ui::ids::CONFIRM_PL_DELETE];
    let kinds = [ModalKind::Ghost, ModalKind::Danger];
    for (i, label) in DELETE_BTNS.iter().enumerate() {
        let r = l.confirm_btn(false, &DELETE_BTNS, i);
        modal_btn(g, hdc, r, label, kinds[i],
                  s.hover_btn == ids_arr[i], s.pressed_btn == ids_arr[i]);
    }
}

unsafe fn draw_close_dialog(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let c = modal_card(g, l, true);
    let (cx, cy) = (c.left as f32, c.top as f32);

    // 标题 16/700 + 说明两行 12/t3
    text(hdc, "退出狗蛋音乐？", (cx + 20.0) as i32, (cy + 20.0) as i32, c_text(), F_XL, W_BOLD);
    text(hdc, "关闭窗口后音乐将停止播放。", (cx + 20.0) as i32, (cy + 47.0) as i32,
         c_mute(), F_SM, W_REG);
    text(hdc, "也可以改为最小化到托盘，继续在后台听。", (cx + 20.0) as i32,
         (cy + 67.5) as i32, c_mute(), F_SM, W_REG);

    // 复选框 16×16 r4（ctrl_line 描边；勾选 accent_fill + check 图标）
    let cb = l.confirm_check();
    let (bx, by) = (cb.left as f32, cb.top as f32);
    let box_hot = s.hover_btn == BTN_REMEMBER;
    if s.close_remember {
        fill_round(g, bx, by, 16.0, 16.0, 4.0, g_accent_fill());
        draw_icon(g, hdc, Icon::Check, bx + 8.0, by + 8.0, 11.0, crate::theme::g_on_accent());
    } else {
        widgets::stroke_round_w(g, bx, by, 16.0, 16.0, 4.0,
                                if box_hot { crate::theme::g_ctrl_line() } else { crate::theme::g_line2() }, 1.2);
    }
    text_center_y(hdc, "记住我的选择", bx + 16.0 + 8.0, by + 8.0,
                  if box_hot { c_text() } else { c_text2() }, F_SM, W_REG);

    // 三个动作键：取消（幽灵）/ 最小化到托盘（主）/ 退出（主）
    let ids_arr = [BTN_CANCEL, BTN_TRAY, BTN_QUIT];
    let kinds = [ModalKind::Ghost, ModalKind::Primary, ModalKind::Primary];
    for (i, label) in CLOSE_BTNS.iter().enumerate() {
        let r = l.confirm_btn(true, &CLOSE_BTNS, i);
        modal_btn(g, hdc, r, label, kinds[i],
                  s.hover_btn == ids_arr[i], s.pressed_btn == ids_arr[i]);
    }
}

/// 对话框开着时吞掉所有点击：只认卡片里的区域。
pub(crate) fn hit(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) -> bool {
    if s.pl_delete_ask.is_some() {
        if rect_hit(&l.confirm_btn(false, &DELETE_BTNS, 0), x, y) {
            h.btn = crate::ui::ids::CONFIRM_PL_CANCEL;
        } else if rect_hit(&l.confirm_btn(false, &DELETE_BTNS, 1), x, y) {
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
    for (i, id) in [BTN_CANCEL, BTN_TRAY, BTN_QUIT].iter().enumerate() {
        if rect_hit(&l.confirm_btn(true, &CLOSE_BTNS, i), x, y) {
            h.btn = *id;
            return true;
        }
    }
    // 卡片外 = 取消（弹窗必须能关掉）
    h.btn = BTN_CANCEL;
    true
}
