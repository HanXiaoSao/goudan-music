//! 播放队列：整页（设计稿风格：拖拽手柄 + 序号 + 封面 + 歌曲/歌手 + 专辑 + 时长 + 移除）
//! 和右下角小窗（小窗与整页共用行绘制）。
use winapi::ctypes::c_void;
use winapi::shared::windef::HDC;

use crate::layout::{rect_hit, Layout};
use crate::render::gfx::{
    clip_begin, clip_end, draw_icon, fill_round, label, text,
    text_center_y, text_right_center_y,
};
use crate::state::State;
use crate::theme::scale::*;
use crate::theme::{
    c_mute, c_text, c_text2, g_accent, g_line, g_mute, g_text, g_text2,
};
use crate::ui::icons::Icon;
use crate::ui::ids;
use crate::ui::{scroll, widgets, Hit};

/// 小窗内的点击是否落在面板内（含阴影外扩）
pub(crate) fn inside(l: &Layout, x: f32, y: f32) -> bool {
    let r = l.queue_rect();
    x >= r.left as f32 - 20.0 && x <= r.right as f32 + 20.0
        && y >= r.top as f32 - 20.0 && y <= r.bottom as f32 + 20.0
}

/// 右下角队列小窗。
pub(crate) unsafe fn draw(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    if !s.queue_open { return; }
    let r = l.queue_rect();
    let (x, y) = (r.left as f32, r.top as f32);
    let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    crate::render::elevate::elevate(g, x, y, w, h, R_XL, crate::render::elevate::Level::Raised);
    fill_round(g, x, y, w, h, R_XL, crate::theme::g_panel());
    widgets::stroke_round(g, x, y, w, h, R_XL, crate::theme::g_line2());

    let list = s.queue_display();
    // 标题：设计稿 `.qp-head{padding:14px 16px;border-bottom:1px solid var(--line)}`
    label(hdc, "播放队列", x + 16.0, y + 27.0, 140.0, c_text(), F_MD, W_BOLD);
    let cnt = format!("{} 首", list.len());
    // 计数跟在标题实测宽度之后 + 8，不写死 x+92（标题一变长就压字）
    let tw = crate::render::gfx::text_w(hdc, "播放队列", F_MD, W_BOLD) as f32;
    text_center_y(hdc, &cnt, x + 16.0 + tw + 8.0, y + 27.0, c_mute(), F_XS, W_REG);
    // 头部底部分割线
    fill_round(g, x + 1.0, y + l.queue_header_h() - 1.5, w - 2.0, 1.0, 0.0, g_line());
    // 关闭键（26×26 r7）
    let cb = l.queue_close_btn();
    let cb_hot = s.hover_btn == ids::QUEUE_CLOSE;
    let cb_press = s.pressed_btn == ids::QUEUE_CLOSE;
    let cb_fill = widgets::press_fill(cb_hot, cb_press);
    if cb_fill != 0 {
        fill_round(g, cb.left as f32, cb.top as f32, (cb.right - cb.left) as f32,
                   (cb.bottom - cb.top) as f32, 7.0, cb_fill);
    }
    draw_icon(g, hdc, Icon::Close, (cb.left + cb.right) as f32 * 0.5,
              (cb.top + cb.bottom) as f32 * 0.5, 15.0,
              if cb_hot || cb_press { g_text() } else { g_mute() });

    // 列表
    let top = l.queue_list_top();
    let view_h = l.queue_list_h();
    let row_h = l.queue_row_h();
    let content = list.len() as f32 * row_h;
    let max = (content - view_h).max(0.0);
    let sc = s.queue_scroll.clamp(0.0, max).round();
    if list.is_empty() {
        text(hdc, "队列是空的", (x + 18.0) as i32, (top + 26.0) as i32, c_mute(), F_SM, W_REG);
        text(hdc, "在任意列表点「播放全部」生成队列", (x + 18.0) as i32,
             (top + 48.0) as i32, c_mute(), F_XS, W_REG);
        return;
    }
    let clip = clip_begin(g, hdc, x + 4.0, top, w - 8.0, view_h);
    let first = (sc / row_h).floor() as usize;
    let count = (view_h / row_h) as usize + 2;
    let style = RowStyle {
        band_x: x + 6.0, band_w: w - 12.0, row_h, thumb_x: x + 16.0,
        thumb_size: 36.0, thumb_r: R_XS, title_x: x + 62.0,
        title_w: (w - 12.0 - 62.0 - 56.0).max(60.0), album: None,
        dur_right: r.right as f32 - 34.0, rm_cx: r.right as f32 - 21.0,
        page: false, drag_cx: 0.0, num_cx: 0.0, title_dy: -7.0, artist_dy: 9.0,
        artist_fs: F_10, dur_fs: F_10,
    };
    for k in 0..count {
        let i = first + k;
        if i >= list.len() { break; }
        let ti = list[i];
        let ry = top + i as f32 * row_h - sc;
        let cur = s.current == Some(ti);
        let picked = s.queue_selected == Some(i);
        draw_row(g, hdc, s, &style, i, ti, ry, cur, picked || cur,
                 s.queue_hover == Some(i), s.queue_pressed == Some(i));
    }
    draw_drop_indicator(g, s, x + 6.0, w - 12.0, top, row_h, sc, list.len());
    clip_end(g, hdc, clip);

    if max > 0.5 {
        // 小窗的滚动条必须画在弹窗内部右缘，不能沿用整窗右缘的主区轨道
        crate::ui::scroll::bar_at(g, r.right as f32 - 8.0, top, view_h, sc, max, content,
                                  s.scroll_fade, s.scroll_hover);
    }
}

/// 小窗与整页共用的行样式。只放几何与列差异，状态和内容绘制不再各写一套。
struct RowStyle {
    band_x: f32,
    band_w: f32,
    row_h: f32,
    thumb_x: f32,
    thumb_size: f32,
    thumb_r: f32,
    title_x: f32,
    title_w: f32,
    album: Option<(f32, f32)>,
    dur_right: f32,
    rm_cx: f32,
    page: bool,
    drag_cx: f32,
    num_cx: f32,
    title_dy: f32,
    artist_dy: f32,
    artist_fs: i32,
    dur_fs: i32,
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_row(g: *mut c_void, hdc: HDC, s: &State, st: &RowStyle,
                   i: usize, ti: usize, ry: f32, cur: bool, selected: bool,
                   hot: bool, held: bool) {
    let Some(t) = s.tracks.get(ti) else { return };
    widgets::row_bg(g, st.band_x, ry, st.band_w, st.row_h, hot, selected, held);
    if cur { widgets::playing_bar(g, st.band_x, ry + st.row_h * 0.5); }
    let cy = ry + st.row_h * 0.5;
    if st.page {
        draw_icon(g, hdc, Icon::Drag, st.drag_cx, cy, 14.0, g_text2());
        if cur {
            widgets::eq_bars(g, st.num_cx, cy, g_accent());
        } else {
            text_center_y(hdc, &format!("{:02}", i + 1), st.num_cx, cy,
                          c_mute(), F_XS, W_REG);
        }
    }
    let ring = if st.page {
        crate::theme::g_row_surface_mix(hot, cur, held, widgets::hover_mix())
    } else {
        crate::theme::g_panel_surface_mix(hot, selected, held, widgets::hover_mix())
    };
    widgets::cover_or_gradient(g, s, ti, ti, st.thumb_x,
        ry + (st.row_h - st.thumb_size) * 0.5, st.thumb_size, st.thumb_r, ring);
    label(hdc, &t.title, st.title_x, cy + st.title_dy, st.title_w,
          if cur { crate::theme::c_accent_text() } else { c_text() }, F_SM, W_SEMI);
    let artist = if t.artist.is_empty() { "未知艺术家" } else { t.artist.as_str() };
    label(hdc, artist, st.title_x, cy + st.artist_dy, st.title_w, c_mute(), st.artist_fs, W_REG);
    if let Some((ax, aw)) = st.album {
        if !t.album.is_empty() {
            label(hdc, &t.album, ax, cy, aw, c_text2(), F_XS, W_REG);
        }
    }
    let dur = widgets::fmt_clock(t.duration as u64);
    text_right_center_y(hdc, &dur, st.dur_right, cy, c_mute(), st.dur_fs, W_REG);
    if hot {
        let k = widgets::hover_mix();
        let base = if st.page { crate::theme::th().bg } else { crate::theme::th().panel };
        let col = crate::theme::blend(base, crate::theme::th().t1, k);
        draw_icon(g, hdc, Icon::Close, st.rm_cx, cy, 15.0, crate::theme::ga(255, col));
    }
}

/// 队列行命中：小窗与整页都先算同一行，再判断移除键。
#[allow(clippy::too_many_arguments)]
pub(crate) fn hit_row(top: f32, row_h: f32, scroll: f32, count: usize,
                      x: f32, y: f32, rm_cx: f32, rm_half: f32) -> Option<(usize, bool)> {
    if count == 0 || y < top { return None; }
    let rel = y - top + scroll;
    if rel < 0.0 || rel >= count as f32 * row_h { return None; }
    let i = (rel / row_h) as usize;
    Some((i, (x - rm_cx).abs() <= rm_half))
}

/// 拖拽落点指示：在目标槽位边界画 2px 强调色插入线（含拖到末尾）。
/// 小窗与整页共用；`top` 是首行未滚动前的屏幕 y，`sc` 是当前滚动偏移。
#[allow(clippy::too_many_arguments)]
unsafe fn draw_drop_indicator(g: *mut c_void, s: &State, band_x: f32, band_w: f32,
                              top: f32, row_h: f32, sc: f32, count: usize) {
    let Some(from) = s.queue_drag else { return };
    let to = s.queue_drop.min(count);
    if to == from || to == from + 1 { return; }
    let y = top + to as f32 * row_h - sc;
    if y < top - 0.5 || y > top + (count as f32 * row_h - sc) + 0.5 { return; }
    fill_round(g, band_x + 12.0, y - 1.0, (band_w - 24.0).max(20.0), 2.0, 1.0, g_accent());
}

/// 队列整页。
pub(crate) unsafe fn draw_page(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let x = l.content_left();
    let w = l.content_w();
    let list = s.queue_display();
    let rest_secs = s.cache.stats.queue_rest_secs;

    widgets::title_with_meta(hdc, x, l.queue_title_y(), "播放队列",
        &format!("{} 首 · 剩余 {} 分 {:02} 秒", list.len(), rest_secs / 60, rest_secs % 60),
        w);
    label(hdc, "当前待播列表，拖拽即可调整顺序。", x, l.queue_lead_y(), w * 0.6,
          c_mute(), F_SM, W_REG);
    widgets::subhead(g, hdc, x, l.queue_sub_y(), "待播放", w * 0.5);

    // 右侧工具胶囊：清空 / 保存为歌单（与 subhead 垂直居中）；空队列时禁用
    let has_items = !list.is_empty();
    let cb = l.queue_page_clear_btn();
    widgets::tool_button_ex(g, hdc, cb, "清空", Some(Icon::Close),
                            false, s.hover_btn == ids::QUEUE_CLEAR_PAGE,
                            s.pressed_btn == ids::QUEUE_CLEAR_PAGE, has_items);
    let sb = l.queue_page_save_btn();
    widgets::tool_button_ex(g, hdc, sb, "保存为歌单", Some(Icon::Plus),
                            false, s.hover_btn == ids::QUEUE_SAVE,
                            s.pressed_btn == ids::QUEUE_SAVE, has_items);

    let table_top = l.queue_table_top();
    let list_top = table_top + crate::layout::THEAD_H;
    let view_h = (l.main_y + l.main_h - 12.0 - list_top).max(0.0);
    let row_h = crate::layout::queue_row_h();
    let content = list.len() as f32 * row_h;
    let max = (content - view_h).max(0.0);
    let sc = s.scroll_list.clamp(0.0, max).round();

    if list.is_empty() {
        crate::ui::content::draw_empty_state(g, hdc, s, l, "队列是空的",
            "在任意列表点「播放全部」，就会生成待播队列", false);
        return;
    }

    // 表头：列几何统一来自 `layout::queue_cols`（绘制与命中同源）
    let qc = l.queue_cols();
    let cy = table_top + crate::layout::THEAD_H * 0.5;
    // 分割线（整行含 padding）
    let line_l = x;
    let line_r = l.content_right();
    fill_round(g, line_l, table_top + crate::layout::THEAD_H - 1.0,
               line_r - line_l, 1.0, 0.0, g_line());
    let hash_w = crate::render::gfx::text_w(hdc, "#", F_XS, W_MED) as f32;
    text_center_y(hdc, "#", qc.num_cx - hash_w * 0.5, cy, c_mute(), F_XS, W_MED);
    label(hdc, "歌曲", qc.info_x, cy, qc.info_w, c_mute(), F_XS, W_MED);
    label(hdc, "专辑", qc.album_x, cy, qc.album_w, c_mute(), F_XS, W_MED);
    crate::render::gfx::text_right_center_y(hdc, "时长", qc.dur_right, cy,
                                            c_mute(), F_XS, W_MED);

    let clip = scroll::main_clip(g, hdc, l, list_top, view_h);
    let first = (sc / row_h).floor() as usize;
    let count = (view_h / row_h) as usize + 2;
    let style = RowStyle {
        band_x: x, band_w: w, row_h, thumb_x: qc.thumb_x, thumb_size: 38.0,
        thumb_r: R_SM, title_x: qc.info_x, title_w: qc.info_w,
        album: Some((qc.album_x, qc.album_w)), dur_right: qc.dur_right,
        rm_cx: qc.rm_cx, page: true, drag_cx: qc.drag_cx, num_cx: qc.num_cx,
        title_dy: -8.5, artist_dy: 9.5, artist_fs: F_XS, dur_fs: F_XS,
    };
    for k in 0..count {
        let i = first + k;
        if i >= list.len() { break; }
        let ti = list[i];
        let ry = list_top + i as f32 * row_h - sc;
        let cur = s.current == Some(ti);
        // 整页同样支持单击选中（此前只传了 cur，点了看不到任何反馈）
        draw_row(g, hdc, s, &style, i, ti, ry, cur,
                 cur || s.queue_selected == Some(i),
                 s.hover_row == Some(i), s.pressed_row == Some(i));
    }
    draw_drop_indicator(g, s, x, w, list_top, row_h, sc, list.len());
    clip_end(g, hdc, clip);
    scroll::bar(g, l, list_top, view_h, sc, max, content, s.scroll_fade, s.scroll_hover);
}

/// 小窗命中
pub(crate) fn hit(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) -> bool {
    if !s.queue_open || !inside(l, x, y) { return false; }
    if rect_hit(&l.queue_close_btn(), x, y) { h.btn = ids::QUEUE_CLOSE; return true; }
    let r = l.queue_rect();
    let top = l.queue_list_top();
    if y >= top && y < r.bottom as f32 && x >= r.left as f32 && x <= r.right as f32 {
        let count = s.queue_display().len();
        let sc = s.queue_scroll.clamp(0.0, s.queue_max_scroll(l)).round();
        if let Some((i, remove)) = hit_row(top, l.queue_row_h(), sc, count,
                x, y, r.right as f32 - 21.0, 13.0) {
            if remove { h.queue_remove = Some(i); } else { h.queue_row = Some(i); }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::hit_row;

    #[test]
    fn queue_row_hit_matches_visible_rows_and_remove_zone() {
        let hit = hit_row(100.0, 52.0, 10.0, 20, 300.0, 100.0 + 2.7 * 52.0 - 10.0, 400.0, 20.0);
        assert_eq!(hit, Some((2, false)));
        let hit = hit_row(100.0, 52.0, 10.0, 20, 400.0, 100.0 + 3.0 * 52.0 - 10.0, 400.0, 20.0);
        assert_eq!(hit, Some((3, true)));
        assert_eq!(hit_row(100.0, 52.0, 0.0, 2, 100.0, 300.0, 200.0, 20.0), None);
        assert_eq!(hit_row(100.0, 52.0, 0.0, 0, 100.0, 110.0, 200.0, 20.0), None);
    }
}
