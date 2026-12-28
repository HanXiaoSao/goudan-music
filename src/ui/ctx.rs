//! 右键弹层：绘制与命中的唯一出口（原型 v2）。
//!
//! 两种用途共用同一套位置、悬停与收起逻辑，由 `State::ctx_kind` 选择条目：
//! - `CtxKind::Track`：歌曲行右键（播放 / 下一首播放 / 加入歌单 / ── / 复制歌曲信息 / 在曲库中显示）
//! - `CtxKind::AddToPlaylist`：加入歌单弹层（新建歌单 / ── / 歌单名 + 数量）
//!
//! 不新建第二套弹层——两套弹层意味着两套收起条件，历史上就是这里出过
//! "菜单关不掉、整窗点不动" 的事故。
use winapi::ctypes::c_void;
use winapi::shared::windef::HDC;

use crate::layout::{rect_hit, Layout};
use crate::render::elevate::{elevate, Level};
use crate::render::gfx::{draw_icon, fill_round, label};
use crate::state::{CtxKind, State};
use crate::theme::scale::*;
use crate::theme::{c_mute, c_text, c_text2, g_line, g_line2, g_mute, g_panel};
use crate::ui::icons::Icon;
use crate::ui::widgets;

const TRACK_ITEMS: [&str; 5] = ["播放", "下一首播放", "加入歌单", "复制歌曲信息", "在曲库中显示"];
const TRACK_ICONS: [Icon; 5] = [Icon::Play, Icon::Next, Icon::Playlist, Icon::Copy, Icon::Locate];

/// 当前菜单的动作条目（分隔线不算条目）。`AddToPlaylist` 的第 0 项是「新建歌单」。
pub(crate) fn items(s: &State) -> Vec<String> {
    match s.ctx_kind {
        CtxKind::Track => TRACK_ITEMS.iter().map(|x| x.to_string()).collect(),
        CtxKind::AddToPlaylist => {
            let mut v = Vec::with_capacity(s.cfg.playlists.len() + 1);
            v.push("新建歌单".to_string());
            v.extend(s.cfg.playlists.iter().map(|p| p.name.clone()));
            v
        }
    }
}

/// 分隔线插在第几项之后（`Track`：加入歌单之后；`AddToPlaylist`：新建歌单之后）。
pub(crate) fn sep_after(s: &State) -> Option<usize> {
    match s.ctx_kind {
        CtxKind::Track => Some(2),
        CtxKind::AddToPlaylist => Some(0),
    }
}

/// 菜单项图标（纯粹按语义选系统字形）。
pub(crate) fn item_icon(s: &State, i: usize) -> Icon {
    match s.ctx_kind {
        CtxKind::Track => TRACK_ICONS[i.min(TRACK_ICONS.len() - 1)],
        CtxKind::AddToPlaylist => if i == 0 { Icon::Plus } else { Icon::Playlist },
    }
}

/// 一次命中的结果：点在动作项上 / 点在菜单空白处（吞掉，别透传） / 点在外面（收起）。
pub(crate) enum CtxHit {
    Item(usize),
    Inside,
    Outside,
}

pub(crate) unsafe fn draw(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let Some((_, x, y)) = s.ctx else { return };
    let list = items(s);
    let sep = sep_after(s);
    let m = l.ctx_rect(x, y, list.len(), if sep.is_some() { 1 } else { 0 });
    let (mx, my) = (m.left as f32, m.top as f32);
    let (mw, mh) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
    elevate(g, mx, my, mw, mh, R_MENU, Level::Card);
    fill_round(g, mx, my, mw, mh, R_MENU, g_panel());
    widgets::stroke_round(g, mx, my, mw, mh, R_MENU, g_line2());
    if let Some(k) = sep {
        let sr = l.ctx_sep(m, k);
        fill_round(g, sr.left as f32, sr.top as f32, (sr.right - sr.left) as f32, 1.0, 0.0, g_line());
    }
    for (i, label_text) in list.iter().enumerate() {
        let r = l.ctx_item(m, i, sep);
        let hot = s.hover_ctx == Some(i);
        let fill = widgets::hover_fill(hot);
        if fill != 0 {
            fill_round(g, r.left as f32, r.top as f32, (r.right - r.left) as f32,
                       (r.bottom - r.top) as f32, R_SM, fill);
        }
        let cy = (r.top + r.bottom) as f32 * 0.5;
        let x0 = r.left as f32 + 10.0;
        draw_icon(g, hdc, item_icon(s, i), x0 + 7.0, cy, 14.0, g_mute());
        let count = if s.ctx_kind == CtxKind::AddToPlaylist && i > 0 {
            s.cfg.playlists.get(i - 1).map(|p| p.tracks.len())
        } else {
            None
        };
        let right_pad = if count.is_some() { 40.0 } else { 10.0 };
        let tw = ((r.right - r.left) as f32 - 10.0 - 14.0 - 10.0 - right_pad).max(40.0);
        label(hdc, label_text, x0 + 24.0, cy, tw,
              if hot { c_text() } else { c_text2() }, F_SM, W_REG);
        if let Some(n) = count {
            let s_cnt = n.to_string();
            crate::render::gfx::label_num_right(hdc, &s_cnt, r.right as f32 - 10.0, cy,
                                                c_mute(), F_10, W_REG);
        }
    }
}

pub(crate) fn hit(s: &State, l: &Layout, x: f32, y: f32) -> Option<CtxHit> {
    let (_, mx, my) = s.ctx?;
    let n = items(s).len();
    let sep = sep_after(s);
    let m = l.ctx_rect(mx, my, n, if sep.is_some() { 1 } else { 0 });
    if !rect_hit(&m, x, y) {
        return Some(CtxHit::Outside);
    }
    for i in 0..n {
        if rect_hit(&l.ctx_item(m, i, sep), x, y) {
            return Some(CtxHit::Item(i));
        }
    }
    Some(CtxHit::Inside)
}

/// 复制到剪贴板（CF_UNICODETEXT）。复制不是关键路径，失败就静默。
pub(crate) unsafe fn copy_text(s: &str) {
    use winapi::um::winbase::{GlobalAlloc, GlobalFree, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use winapi::um::winuser::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData, CF_UNICODETEXT,
    };
    let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    if OpenClipboard(std::ptr::null_mut()) == 0 {
        return;
    }
    EmptyClipboard();
    let h = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
    if h.is_null() {
        CloseClipboard();
        return;
    }
    let p = GlobalLock(h) as *mut u16;
    if p.is_null() {
        GlobalFree(h);
        CloseClipboard();
        return;
    }
    std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
    GlobalUnlock(h);
    // 交给系统后句柄归剪贴板所有，不能再 free
    if SetClipboardData(CF_UNICODETEXT, h as *mut c_void).is_null() {
        GlobalFree(h);
    }
    CloseClipboard();
}
