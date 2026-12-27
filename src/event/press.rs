//! 鼠标左键按下：决定这次按下属于哪种手势（音量拖拽 / 进度拖拽 / 行拖拽 / 标题栏）。
//!
//! 真正的动作大多在松手时才发生（见 `click`）；这里只负责建立拖拽状态并抢捕获。
use std::cell::RefCell;
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;

use winapi::shared::windef::{HWND, POINT};
use winapi::um::winuser::{
    GetCursorPos, GetFocus, ReleaseCapture, ScreenToClient, SendMessageW, SetCapture, SetFocus,
    HTCAPTION, WM_NCLBUTTONDOWN,
};

use crate::audio::Audio;
use crate::layout::Layout;
use crate::render::{logical_size, logical_xy};
use crate::state::State;
use crate::ui::{hit_test, ids};
use crate::EDIT_HWND;

pub(crate) fn on_press(state: &Rc<RefCell<State>>, audio: &Arc<Audio>, ch: HWND, wh: HWND) {
let (cw, chh) = logical_size(ch);
let l = Layout::new(cw as f32, chh as f32);
let mut pt: POINT = unsafe { std::mem::zeroed() };
unsafe { GetCursorPos(&mut pt); ScreenToClient(ch, &mut pt); }
let (lx, ly) = logical_xy(pt.x, pt.y);
// 点搜索框以外任何地方：立刻把焦点还给主窗口。
// 以前只有 EDIT 自己丢焦点才重绘，而画布不可聚焦 → 高亮框一直挂着。
{
    let b = l.search_box();
    let f = l.pl_filter_box();
    let inside = (lx >= b.left as f32 && lx < b.right as f32
        && ly >= b.top as f32 && ly < b.bottom as f32)
        || (lx >= f.left as f32 && lx < f.right as f32
            && ly >= f.top as f32 && ly < f.bottom as f32);
    let fcs = unsafe { GetFocus() };
    let on_edit = (unsafe { EDIT_HWND } != 0 && fcs == unsafe { EDIT_HWND } as HWND)
        || (unsafe { crate::search_edit::PL_EDIT_HWND } != 0
            && fcs == unsafe { crate::search_edit::PL_EDIT_HWND } as HWND);
    if !inside && on_edit {
        unsafe { SetFocus(ch); crate::render::invalidate_logical(ch, ptr::null(), 0); }
    }
}
// 菜单开着时不进入任何拖拽（音量/进度/队列行），点哪都交给松手那一步
if state.borrow().ctx.is_some() { return; }
// 滚动条：抓滑块 / 点轨道翻页 → 进入拖拽（主区 / 设置页 / 队列小窗同一份几何）
{
    let mut s = state.borrow_mut();
    if let Some((queue, g)) = crate::ui::content::scroll_bar(&s, &l) {
        if crate::ui::scroll::hit_zone(&g, lx, ly) {
            let cur = if queue { s.queue_scroll } else { s.scroll_list };
            let in_thumb = ly >= g.thumb_y && ly <= g.thumb_y + g.thumb_h;
            let v = if in_thumb {
                cur
            } else {
                crate::ui::scroll::page_for_y(&g, ly, cur)
            };
            crate::ui::content::apply_scroll(&mut s, queue, v);
            s.scroll_drag = Some(crate::state::ScrollDrag {
                queue,
                track_x: g.track_x,
                top: g.top,
                view_h: g.view_h,
                thumb_h: g.thumb_h,
                max: g.max,
                grab_dy: if in_thumb { ly - (g.thumb_y + g.thumb_h * 0.5) } else { 0.0 },
            });
            drop(s);
            unsafe {
                SetCapture(ch);
                crate::window_proc::set_cursor_kind(3);
                crate::render::invalidate_logical(ch, ptr::null(), 0);
            }
            return;
        }
    }
}
// 滑块（音量轨 / 底栏进度 / 沉浸页进度）：按下即进入拖拽，三个滑块共用一套逻辑
if crate::event::slider::on_press(state, audio, ch, &l, lx, ly) {
    return;
}
let (drag, pressed, dragged_row) = {
    let mut s = state.borrow_mut();
    let h = hit_test(&s, &l, lx, ly);
    if h.btn == ids::CAPTION {
        (true, 0u8, None)
    } else {
        s.pressed_btn = h.btn;
        s.pressed_row = h.row;
        s.queue_pressed = h.queue_row;
        // 按在队列行上就进入"可拖"状态；没移动 = 单击，落点等于原位、重排是空操作
        if let Some(i) = h.queue_row {
            s.queue_drag = Some(i);
            s.queue_drop = i;
        }
        (false, h.btn, h.queue_row)
    }
};
if drag {
    unsafe {
        ReleaseCapture();
        SendMessageW(wh, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
    }
} else {
    if dragged_row.is_some() {
        unsafe {
            SetCapture(ch);
            crate::window_proc::set_cursor_kind(2);
        }
    }
    if pressed != 0 {
        // show the press before the action fires on button-up
        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    }
}
}
