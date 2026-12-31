//! 鼠标移动：拖拽（进度 / 队列 / 音量）优先，其次才是悬浮命中与按面板脏标记。
//!
//! 「按面板分别重绘」是这里最关键的一条：鼠标扫过底栏时不该顺带重画整张列表。
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use winapi::shared::windef::{HWND, POINT, RECT};
use winapi::um::winuser::{GetCursorPos, ScreenToClient};

use crate::audio::Audio;
use crate::layout::Layout;
use crate::render::{logical_size, logical_xy};
use crate::state::{State, View};
use crate::ui::hit_test;
use crate::refresh_tip;

pub(crate) fn on_move(state: &Rc<RefCell<State>>, audio: &Arc<Audio>, ch: HWND) {
let (cw, chh) = logical_size(ch);
let l = Layout::new(cw as f32, chh as f32);
let mut pt: POINT = unsafe { std::mem::zeroed() };
unsafe { GetCursorPos(&mut pt); ScreenToClient(ch, &mut pt); }
let (x, y) = logical_xy(pt.x, pt.y);
{
    // 音量 / 进度 / 沉浸页进度统一走滑块拖拽实现
    if crate::event::slider::on_move(state, audio, ch, &l, x, y) {
        return;
    }
    let mut s = state.borrow_mut();
    if let Some(d) = s.scroll_drag {
        // 滚动条拖拽：按指针位置换算滚动值（与绘制同源几何）
        let g = crate::ui::scroll::BarGeom {
            track_x: d.track_x, top: d.top, view_h: d.view_h,
            thumb_y: 0.0, thumb_h: d.thumb_h, max: d.max,
        };
        let v = crate::ui::scroll::scroll_for_y(&g, y - d.grab_dy);
        crate::ui::content::apply_scroll(&mut s, d.queue, v);
        drop(s);
        unsafe {
            crate::window_proc::set_cursor_kind(3);
            crate::render::invalidate_logical(ch, std::ptr::null(), 0);
        }
        return;
    }
    if s.queue_drag.is_some() {
        // 队列行拖拽：只更新落点，松手才真正重排
        crate::window_proc::set_cursor_kind(2);
        let n = s.queue_display().len();
        let top = l.queue_list_top();
        let row_h = l.queue_row_h();
        let max = s.queue_max_scroll(&l);
        let scroll = s.queue_scroll.clamp(0.0, max);
        let t = (((y - top + scroll) / row_h).round() as i32)
            .clamp(0, n as i32) as usize;
        let changed = s.queue_drop != t;
        s.queue_drop = t;
        drop(s);
        if changed {
            unsafe { crate::render::invalidate_logical(ch, &l.queue_rect(), 0); }
        }
        return;
    }
}
let mut s = state.borrow_mut();
// 悬浮提示跟随指针：只存锚点，文案与位置由 ui::tip 派生
s.tip_x = x;
s.tip_y = y;
// 滚动条：贴着滚动条轨道热区（主区 / 设置页 / 队列小窗同一份几何）
let over_scroll = match crate::ui::content::scroll_bar(&s, &l) {
    Some((_, g)) => crate::ui::scroll::hit_zone(&g, x, y),
    None => false,
};
let scroll_dirty = s.scroll_hover != over_scroll;
s.scroll_hover = over_scroll;
// 进度轨：上下各放 8px 命中带，悬浮时加粗并出现进度点
let (pgx, pgy, pgw, pgph) = l.progress();
let over_prog = !s.immersive && s.current.is_some()
    && x >= pgx && x <= pgx + pgw
    && y >= pgy - 8.0 && y <= pgy + pgph + 8.0;
s.hover_prog = over_prog;
let h = hit_test(&s, &l, x, y);
// 右键菜单开着时只跟踪菜单项，底下的行不再高亮
let ctx_hover = match crate::ui::ctx::hit(&s, &l, x, y) {
    Some(crate::ui::ctx::CtxHit::Item(i)) => Some(i),
    _ => None,
};
// 歌单总览的行 hover 存在 hover_pl（行号含义与歌曲行不同）
let pl_hover = if s.view == View::Playlists { h.row } else { None };
// 歌手 / 专辑网格卡片悬停
let card_hover = h.card_idx;
let search_artist_hover = h.search_artist;
let search_album_hover = h.search_album;
// 按面板分别判定：鼠标扫过底栏时不该顺带重绘整张列表与侧栏
// （以前任一 hover 变化就三块全脏，这是悬停时最大的一笔浪费）。
let overlay = s.queue_open || s.ctx.is_some();
let overlay_hover = s.queue_hover != h.queue_row || s.hover_ctx != ctx_hover
    || (overlay && s.hover_btn != h.btn);
let overlay_bounds: Option<RECT> = if overlay {
    if s.queue_open {
        Some(l.queue_rect())
    } else if let Some((_, cx, cy)) = s.ctx {
        Some(l.ctx_rect(cx, cy, crate::ui::ctx::items(&s).len(),
                        if crate::ui::ctx::sep_after(&s).is_some() { 1 } else { 0 }))
    } else { None }
} else { None };
let btn_changed = s.hover_btn != h.btn;
let old_panel = crate::ui::ids::hover_panel(s.hover_btn);
let new_panel = crate::ui::ids::hover_panel(h.btn);
let btn_scope = old_panel | new_panel;
let title_dirty = btn_scope & crate::ticker::DIRTY_TITLE != 0
    && s.view != View::Settings && !s.immersive;
let bar_dirty = !overlay && ((btn_scope & crate::ticker::DIRTY_BAR != 0 && btn_changed)
    || s.queue_hover != h.queue_row || s.hover_prog != over_prog);
let side_dirty = !overlay && (s.hover_nav != h.nav || s.hover_nav_folder != h.nav_folder
    || s.hover_side_pl != h.pl_item
    || (btn_changed && btn_scope & crate::ticker::DIRTY_SIDE != 0));
let main_dirty = !overlay && (
    s.hover_row != h.row
    || s.hover_pl != pl_hover
    || s.hover_card != card_hover
    || s.hover_search_artist != search_artist_hover
    || s.hover_search_album != search_album_hover
    || s.hover_folder != h.folder
    // 内容区 / 设置页按钮走 main；标题与底栏按钮只脏各自面板。
    || (btn_changed && btn_scope & crate::ticker::DIRTY_MAIN != 0));
let mut hover_scope = 0u8;
if s.hover_row != h.row || s.hover_card != card_hover
    || s.hover_search_artist != search_artist_hover
    || s.hover_search_album != search_album_hover
    || s.hover_pl != pl_hover || s.hover_folder != h.folder {
    hover_scope |= crate::ticker::DIRTY_MAIN;
}
if s.hover_nav != h.nav || s.hover_nav_folder != h.nav_folder
    || s.hover_side_pl != h.pl_item {
    hover_scope |= crate::ticker::DIRTY_SIDE;
}
if btn_changed { hover_scope |= btn_scope; }
let hover_changed = btn_changed || s.hover_nav != h.nav
    || s.hover_row != h.row || s.hover_card != card_hover
    || s.hover_search_artist != search_artist_hover
    || s.hover_search_album != search_album_hover
    || s.hover_nav_folder != h.nav_folder || s.hover_side_pl != h.pl_item
    || s.hover_pl != pl_hover || s.hover_folder != h.folder
    || s.hover_ctx != ctx_hover;
// 所有悬停都做 140ms 淡入（原型 v2 `.trow/.card/.btn` transition）：
// `hover_mix` 只缩放当前 hover 目标的叠层 alpha，扫描列表时只有停手后约 9 帧
// 补完淡入，空闲仍为 0 CPU；离开目标不再做无用动画（hover_at 归零、进度视为 1）。
// 悬浮条目（右键菜单 / 队列小窗）由 overlay 分支单独处理，菜单用整窗 / 小窗失效。
let hovering = h.btn != 0 || h.row.is_some() || h.card_idx.is_some()
    || h.card_play.is_some() || h.pl_item.is_some() || h.nav != 0
    || h.nav_folder.is_some() || h.folder.is_some()
    || h.search_artist.is_some() || h.search_album.is_some()
    || h.queue_row.is_some() || ctx_hover.is_some();
if hover_changed {
    if hovering {
        s.hover_at = crate::anim::now_ms();
        s.hover_scope = if overlay {
            if s.ctx.is_some() { crate::ticker::DIRTY_IMM } else { crate::ticker::DIRTY_QUEUE }
        } else if s.immersive {
            crate::ticker::DIRTY_IMM
        } else {
            hover_scope
        };
    } else {
        s.hover_at = 0;
        s.hover_scope = 0;
    }
}
s.queue_hover = h.queue_row;
s.hover_ctx = ctx_hover;
s.hover_nav = h.nav;
s.hover_btn = h.btn;
s.hover_row = h.row;
s.hover_search_artist = search_artist_hover;
s.hover_search_album = search_album_hover;
s.hover_pl = pl_hover;
s.hover_card = card_hover;
s.hover_side_pl = h.pl_item;
s.hover_folder = h.folder;
s.hover_nav_folder = h.nav_folder;
// 指针形状：可点 = 手型（1）；队列拖拽 = 移动（2）；滑块 / 进度轨 / 滚动条 = 左右调整（3）
let dragging = s.queue_drag.is_some();
let slider_active = s.drag_slider.is_some() || s.scroll_drag.is_some();
let interactive = h.row.is_some() || h.queue_row.is_some() || h.card_idx.is_some()
    || h.card_play.is_some() || h.pl_item.is_some() || h.nav != 0
    || h.nav_folder.is_some() || h.folder.is_some()
    || h.search_artist.is_some() || h.search_album.is_some()
    || (h.btn != 0 && h.btn != crate::ui::ids::CAPTION);
let cursor_kind = if dragging { 2 }
    else if slider_active || over_prog || over_scroll { 3 }
    else if interactive { 1 } else { 0 };
crate::window_proc::set_cursor_kind(cursor_kind);
let immersive = s.immersive;
let queue_open_now = s.queue_open;
unsafe { refresh_tip(ch, &s, &l); }
drop(s);
unsafe {
    if scroll_dirty && !immersive {
        if queue_open_now {
            crate::render::invalidate_logical(ch, &l.queue_rect(), 0);
        } else {
            crate::render::invalidate_logical(ch, &l.main_panel(), 0);
        }
    }
    if overlay {
        // 弹层开着时只有弹层自身的悬停变化需要重画；静止的鼠标拖动不产生帧。
        if overlay_hover {
            if let Some(mut r) = overlay_bounds {
                r.left -= 28; r.top -= 28; r.right += 28; r.bottom += 28;
                crate::render::invalidate_logical(ch, &r, 0);
            }
        }
    } else if immersive {
        if btn_changed { crate::render::invalidate_logical(ch, std::ptr::null(), 0); }
    } else {
        if main_dirty { crate::render::invalidate_logical(ch, &l.main_panel(), 0); }
        if side_dirty { crate::render::invalidate_logical(ch, &l.side_panel(), 0); }
        if bar_dirty { crate::render::invalidate_logical(ch, &l.bar_panel(), 0); }
        // 顶栏（返回 / 前进 / 主题 / 设置 / 窗口键 / 搜索框）的悬停态
        if title_dirty {
            crate::render::invalidate_logical(ch, &l.title_panel(), 0);
        }
    }
}
}
