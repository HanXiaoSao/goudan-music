//! 播放栏：左（封面 + 曲名/歌手）、中（模式/上一首/播放/下一首 + 进度条）、右（音量 + 队列 + 展开）。
//! 原型 v2：flat panel 底 + 顶部 1px line；播放键 46 实心 accent_fill 无彩色投影。
use std::sync::atomic::Ordering;
use winapi::ctypes::c_void;
use winapi::shared::windef::HDC;

use crate::audio::Audio;
use crate::layout::Layout;
use crate::render::gfx::{
    draw_icon, fill_round, label, label_num_right,
};
use crate::state::{PlayMode, State};
use crate::theme::scale::*;
use crate::theme::{
    c_mute, c_text, g_accent, g_accent_fill, g_line, g_line2, g_mute,
    g_on_accent, g_panel, g_text, g_text2,
};
use crate::ui::icons::Icon;
use crate::ui::ids;
use crate::ui::Hit;

/// 左区：封面 + 曲名 + 歌手。
unsafe fn draw_bar_art(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let (cx, cy, cs) = l.bar_cover();
    if let Some(cur) = s.current {
        // 底栏是平铺 panel 底（原型 v2），遮罩环取 panel 合成色
        crate::ui::widgets::cover_or_gradient(g, s, cur, 0, cx, cy, cs, R_MD,
                                              g_panel());
        // `.bar-cover:hover::after`：rgba(0,0,0,.38) 遮罩 + E740（展开）图标
        if s.hover_btn == ids::BAR_ART {
            let k = crate::ui::widgets::hover_mix();
            fill_round(g, cx, cy, cs, cs, R_MD, crate::theme::ga((97.0 * k) as u8, (0, 0, 0)));
            if k > 0.5 {
                draw_icon(g, hdc, Icon::Expand, cx + cs * 0.5, cy + cs * 0.5, 16.0,
                          crate::theme::ga(255, (255, 255, 255)));
            }
        }
    } else {
        fill_round(g, cx, cy, cs, cs, R_MD, crate::theme::g_cover_empty());
    }

    let tx = l.bar_text_x();
    let tw = (l.bar_text_right() - tx).max(80.0);
    let ty = l.bar_title_y();
    if let Some(i) = s.current {
        if let Some(t) = s.tracks.get(i) {
            label(hdc, &t.title, tx, ty, tw, c_text(), F_MD, W_SEMI);
            label(hdc, if t.artist.is_empty() { "未知艺术家" } else { &t.artist },
                  tx, l.bar_sub_y(), tw, c_mute(), F_XS, W_REG);
        }
    } else {
        label(hdc, "未在播放", tx, ty, tw, c_text(), F_MD, W_SEMI);
        label(hdc, "从列表中选择一首开始", tx, l.bar_sub_y(), tw, c_mute(), F_XS, W_REG);
    }
}

/// 传输组圆键（32×32 圆形悬停底）。
unsafe fn tp_hover_bg(g: *mut c_void, cx: f32, cy: f32, hot: bool, press: bool) {
    let fill = crate::ui::widgets::press_fill(hot, press);
    if fill != 0 {
        fill_round(g, cx - 16.0, cy - 16.0, 32.0, 32.0, 16.0, fill);
    }
}

pub(crate) unsafe fn draw_bar_chrome(g: *mut c_void, hdc: HDC, s: &State, a: &Audio, l: &Layout) {
    // 播放栏平铺 panel 底 + 顶部 1px 分割线（原型 v2）
    fill_round(g, l.bar_x, l.bar_y, l.bar_w, l.bar_h, 0.0, g_panel());
    fill_round(g, l.bar_x, l.bar_y, l.bar_w, 1.0, 0.0, g_line());

    draw_bar_art(g, hdc, s, l);

    let playing = a.shared.playing.load(Ordering::Relaxed);
    let (pcx, pcy) = l.play_c();
    let (mxc, myc) = l.mode_c();
    let (vcx, vcy) = l.prev_c();
    let (ncx, ncy) = l.next_c();

    // 模式单键：`.tp{32×32;color:t2}`，`.tp.on{color:accent}`
    {
        let id = ids::PLAY_MODE;
        let hot = s.hover_btn == id;
        let press = s.pressed_btn == id;
        tp_hover_bg(g, mxc, myc, hot, press);
        let on = s.play_mode != PlayMode::Loop;
        let col = if on { g_accent() }
                  else if hot || press { g_text() } else { g_text2() };
        let ic = match s.play_mode {
            PlayMode::Shuffle => Icon::Shuffle,
            PlayMode::Single => Icon::RepeatOne,
            PlayMode::Loop => Icon::RepeatAll,
        };
        draw_icon(g, hdc, ic, mxc, myc, 17.0, col);
    }

    // 上一首 / 下一首
    for (x, y, id, ic) in [(vcx, vcy, ids::PREV, Icon::Prev), (ncx, ncy, ids::NEXT, Icon::Next)] {
        let hot = s.hover_btn == id;
        let press = s.pressed_btn == id;
        tp_hover_bg(g, x, y, hot, press);
        draw_icon(g, hdc, ic, x, y, 17.0, if hot || press { g_text() } else { g_text2() });
    }

    // 播放键：46px 实心 accent_fill（无彩色投影），hover +10% 白，按下 0.96 缩放
    let ps = if s.pressed_btn == ids::PLAY { s.press_scale.clamp(0.9, 1.0) } else { 1.0 };
    let pr = 23.0 * ps;
    fill_round(g, pcx - pr, pcy - pr, pr * 2.0, pr * 2.0, pr, g_accent_fill());
    if s.pressed_btn == ids::PLAY {
        fill_round(g, pcx - pr, pcy - pr, pr * 2.0, pr * 2.0, pr, crate::theme::argb(26, 0, 0, 0));
    } else if s.hover_btn == ids::PLAY {
        let k = crate::ui::widgets::hover_mix();
        fill_round(g, pcx - pr, pcy - pr, pr * 2.0, pr * 2.0, pr,
                   crate::theme::argb((26.0 * k) as u8, 255, 255, 255));
    }
    draw_icon(g, hdc, if playing { Icon::Pause } else { Icon::Play },
              pcx + if playing { 0.0 } else { 1.0 }, pcy, 20.0 * ps, g_on_accent());

    // 进度条（播放钮下方）：3px line-2 轨 + t1 填充；悬停/拖动加粗 4px 并显示 9px 旋钮
    let total = s.current.and_then(|i| s.tracks.get(i)).map(|t| t.duration).unwrap_or(0);
    let live = a.shared.elapsed_ms();
    let elapsed = s.progress_secs(live);
    let pct = if total > 0 { (elapsed as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
    let (px, py, pw, ph) = l.progress();
    let hot = s.hover_prog || s.dragging_progress();
    let trk = if hot { 4.0 } else { ph };
    let ty = py + (ph - trk) * 0.5;
    fill_round(g, px, ty, pw, trk, trk * 0.5, g_line2());
    if pct > 0.0 {
        let fw = (pw * pct).max(trk);
        fill_round(g, px, ty, fw, trk, trk * 0.5, g_text());
    }
    if hot {
        let cx = px + pw * pct;
        let kr = 4.5;
        fill_round(g, cx - kr, py + ph * 0.5 - kr, kr * 2.0, kr * 2.0, kr, g_text());
    }
    // 时间码（`.pg-line .t{font-size:10;width:34}`）：左右对齐、右右对齐
    let (left_x, right_right) = l.progress_time_x();
    let fy = py + ph * 0.5;
    label_num_right(hdc, &fmt_time(elapsed), left_x, fy, c_mute(), F_10, W_REG);
    label_num_right(hdc, &fmt_time(total), right_right, fy, c_mute(), F_10, W_REG);

    // 右区：音量 + 队列 + 展开（`.ib` 30×30；hover bg-hover t1；on accent）
    let muted = a.shared.get_volume() <= 0.001;
    for (cx2, cy2, id, on) in [
        { let (x, y) = l.vol_btn_c(); (x, y, ids::VOL_BTN, false) },
        { let (x, y) = l.list_btn_c(); (x, y, ids::QUEUE_POPUP, s.queue_open) },
        { let (x, y) = l.expand_btn_c(); (x, y, ids::IMM_EXPAND, false) },
    ] {
        let hot = s.hover_btn == id;
        let press = s.pressed_btn == id;
        let fill = crate::ui::widgets::press_fill(hot, press);
        if fill != 0 { fill_round(g, cx2 - 15.0, cy2 - 15.0, 30.0, 30.0, R_MD, fill); }
        let col = if on { g_accent() }
                  else if hot || press { g_text() }
                  else { g_mute() };
        let ic = match id {
            ids::VOL_BTN => if muted { Icon::Mute } else { Icon::Volume },
            ids::QUEUE_POPUP => Icon::Playlist,
            _ => Icon::Expand,
        };
        draw_icon(g, hdc, ic, cx2, cy2, 16.0, col);
    }
}

fn fmt_time(secs: u32) -> crate::ui::widgets::ClockBuf {
    crate::ui::widgets::fmt_clock(secs as u64)
}

/// 音量横向轨：`.vol` 96×3 line-2 底 + t2 填充 + 9px t1 旋钮（常显）。
pub(crate) unsafe fn draw_vol_live(g: *mut c_void, _s: &State, a: &Audio, l: &Layout) {
    let (tx, ty, tw, tht) = l.volume(true);
    if tw <= 1.0 { return; }
    let vol = a.shared.get_volume().clamp(0.0, 1.0);
    let filled = tw * vol;
    let r = tht * 0.5;
    fill_round(g, tx, ty, tw, tht, r, g_line2());
    if filled > 0.0 {
        fill_round(g, tx, ty, filled, tht, r, g_text2());
    }
    let kx = tx + filled;
    let kr = 4.5;
    fill_round(g, kx - kr, ty + r - kr, kr * 2.0, kr * 2.0, kr, g_text());
}

pub(crate) fn hit_artwork(_s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) {
    let (cx, cy, cs) = l.bar_cover();
    if x >= cx && x < cx + cs && y >= cy && y < cy + cs { h.btn = ids::BAR_ART; }
}

pub(crate) fn hit_transport(_s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) {
    let dist = |cx: f32, cy: f32| ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
    let (tx, ty, tw, th) = l.volume(true);
    if x >= tx - 8.0 && x <= tx + tw + 8.0 && y >= ty - 12.0 && y <= ty + th + 12.0 {
        h.btn = ids::VOL_TRACK;
        return;
    }
    let (sx, sy) = l.vol_btn_c();
    if dist(sx, sy) < 18.0 { h.btn = ids::VOL_BTN; return; }
    let (lx, ly) = l.list_btn_c();
    if dist(lx, ly) < 18.0 { h.btn = ids::QUEUE_POPUP; return; }
    let (ex, ey) = l.expand_btn_c();
    if dist(ex, ey) < 18.0 { h.btn = ids::IMM_EXPAND; return; }
    let (pcx, pcy) = l.play_c();
    let (vcx, vcy) = l.prev_c();
    let (ncx, ncy) = l.next_c();
    let (mxc, myc) = l.mode_c();
    if dist(pcx, pcy) < 24.0 { h.btn = ids::PLAY; }
    else if dist(vcx, vcy) < 18.0 { h.btn = ids::PREV; }
    else if dist(ncx, ncy) < 18.0 { h.btn = ids::NEXT; }
    else if dist(mxc, myc) < 18.0 { h.btn = ids::PLAY_MODE; }
}
