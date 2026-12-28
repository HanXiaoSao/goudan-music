//! 内容区：页面分派、库头、空态、命中。
use winapi::ctypes::c_void;
use winapi::shared::windef::HDC;

use crate::layout::{rect, rect_hit, Layout, list_row_h, queue_row_h, card_row_h};
use crate::render::gfx::{draw_icon, fill_round};
use crate::state::{State, View};
use crate::theme::scale::*;
use crate::theme::{c_mute, g_text2};
use crate::ui::icons::Icon;
use crate::ui::ids;
use crate::ui::{library, widgets, Hit};

pub(crate) use crate::ui::library::draw_table_header_g;
pub(crate) use crate::ui::playlists::draw_playlists;
pub(crate) use crate::ui::search::draw_search;
pub(crate) use crate::ui::settings::hit_settings;

/// 搜索结果页的库头控制行：「播放全部」主按钮（无结果时禁用）。
pub(crate) unsafe fn draw_header_controls(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let pb = l.play_all_btn();
    widgets::button_ex(g, hdc, pb, widgets::ButtonKind::Primary, "播放全部",
                    Some(Icon::Play), s.hover_btn == ids::PLAY_ALL,
                    s.pressed_btn == ids::PLAY_ALL, s.has_visible());
}


/// 主内容区派发。
pub(crate) unsafe fn draw_main(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    if !s.search_query.is_empty() {
        draw_search(g, hdc, s, l);
        crate::ui::selbar::draw(g, hdc, s, l);
        return;
    }
    match s.view {
        View::Settings => crate::ui::settings::draw_settings(g, hdc, s, l),
        View::Playlists => draw_playlists(g, hdc, s, l),
        View::Artists => library::draw_artists(g, hdc, s, l),
        View::Albums => library::draw_albums(g, hdc, s, l),
        View::Artist(ai) => library::draw_artist_detail(g, hdc, s, l, ai),
        View::Album(ai) => library::draw_album_detail(g, hdc, s, l, ai),
        View::AllSongs => draw_all_songs(g, hdc, s, l),
        View::Library => library::draw_home(g, hdc, s, l),
        View::Queue => crate::ui::queue::draw_page(g, hdc, s, l),
        View::Playlist(_) | View::PlaylistAdd(_) => draw_playlist_detail(g, hdc, s, l),
    }
    crate::ui::selbar::draw(g, hdc, s, l);
}

/// 歌单页头 / 曲目分发（lib::draw_song_table 的薄封装）。
unsafe fn draw_playlist_detail(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    crate::ui::playlists::draw_playlist_detail(g, hdc, s, l);
}

/// 全部歌曲页：标题 + 引导语 + 播放全部 + 歌曲表（与首页同构）。
unsafe fn draw_all_songs(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let x = l.content_left();

    widgets::title_with_meta(hdc, x, l.view_title_y(), "全部歌曲",
                             &format!("{} 首", s.alive_count()), l.content_w() - 200.0);
    let lead = format!("本地音乐库 · 共 {} 首歌曲", s.alive_count());
    crate::render::gfx::label(hdc, &lead, x, l.view_lead_y(), l.content_w(), c_mute(), F_SM, W_REG);

    // 播放全部（空曲库时禁用）
    let pb = l.play_all_btn();
    widgets::button_ex(g, hdc, pb, widgets::ButtonKind::Primary, "播放全部",
                    Some(Icon::Play), s.hover_btn == ids::PLAY_ALL,
                    s.pressed_btn == ids::PLAY_ALL, s.has_visible());

    let table_top = l.home_table_top();
    let view_h = l.home_list_h();
    library::draw_song_table(g, hdc, s, l, table_top, view_h, list_row_h(),
        &s.order, false, None, Icon::Music, "还没有音乐，点左下角「设置」添加文件夹");
    draw_locate(g, hdc, s, l);
}

/// 空态块（原型 v2 `.empty`）：44px panel2 圆角盒 + 图标 20 + 12/t3 文案，居中于 `cy`。
pub(crate) unsafe fn draw_empty_at(
    g: *mut c_void, hdc: HDC, cx: f32, cy: f32, icon: Icon, line: &str,
) {
    let top = cy - 36.5;
    fill_round(g, cx - 22.0, top, 44.0, 44.0, R_LG, crate::theme::g_panel2());
    draw_icon(g, hdc, icon, cx, top + 22.0, 20.0, crate::theme::g_mute());
    let tw = crate::render::gfx::text_w(hdc, line, F_SM, W_REG) as f32;
    crate::render::gfx::text_center_y(hdc, line, cx - tw * 0.5, top + 44.0 + 12.0 + 8.5,
                                      c_mute(), F_SM, W_REG);
}

/// 空态：图标 + 结论（原型 v2 `.empty`）；曲库为空时附「添加音乐文件夹」主按钮。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn draw_empty_state(g: *mut c_void, hdc: HDC, s: &State, l: &Layout,
                                      icon: Icon, line: &str, show_add: bool) {
    let mid = l.main_y + l.main_h * 0.5;
    let cx = l.main_x + l.main_w * 0.5;
    if show_add {
        let top = mid - 58.0;
        fill_round(g, cx - 22.0, top, 44.0, 44.0, R_LG, crate::theme::g_panel2());
        draw_icon(g, hdc, icon, cx, top + 22.0, 20.0, crate::theme::g_mute());
        let tw = crate::render::gfx::text_w(hdc, line, F_SM, W_REG) as f32;
        crate::render::gfx::text_center_y(hdc, line, cx - tw * 0.5, top + 44.0 + 12.0 + 8.5,
                                          c_mute(), F_SM, W_REG);
        let b = l.empty_add_btn();
        widgets::button(g, hdc, b, widgets::ButtonKind::Primary, "添加音乐文件夹",
                        Some(Icon::Plus), s.hover_btn == ids::ADD_FOLDER,
                        s.pressed_btn == ids::ADD_FOLDER);
    } else {
        draw_empty_at(g, hdc, cx, mid, icon, line);
    }
}


/// 右下角定位当前曲目（小按钮，悬浮出现）。
pub(crate) unsafe fn draw_locate(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    if s.current.is_none() { return; }
    let b = l.locate_btn();
    let bx = b.left as f32;
    let by = b.top as f32;
    let hot = s.hover_btn == ids::LOCATE;
    let press = s.pressed_btn == ids::LOCATE;
    fill_round(g, bx, by, 34.0, 34.0, 17.0, crate::theme::g_panel());
    let fill = widgets::press_fill(hot, press);
    if fill != 0 { fill_round(g, bx, by, 34.0, 34.0, 17.0, fill); }
    widgets::stroke_round(g, bx, by, 34.0, 34.0, 17.0, crate::theme::g_line2());
    draw_icon(g, hdc, Icon::Locate, bx + 17.0, by + 17.0, 16.0,
              if hot || press { crate::theme::g_text() } else { g_text2() });
}

/// 定位当前播放：把当前行滚到视口中部。
pub(crate) fn locate_current(s: &mut State, l: &Layout) {
    let Some(cur) = s.current else { return };
    if let Some(row) = s.row_of_track(cur) {
        let view_h = l.list_view_h(s.view);
        let max = (s.rows_h - view_h).max(0.0);
        let target = s.row_top(row) - view_h * 0.5 + l.row_h * 0.5;
        s.jump_list(target, max);
        return;
    }
    if s.folder_filter.is_some() {
        s.set_folder_filter(None);
        locate_current(s, l);
    }
}

/// 工具栏命中（播放全部 / 网格切换 / 返回）
pub(crate) fn hit_toolbar(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) -> bool {
    if !s.search_query.is_empty() { return false; }
    if s.view == View::Playlists {
        if rect_hit(&l.pl_new_btn(), x, y) { h.btn = ids::PL_NEW; return true; }
        return false;
    }
    if s.view == View::Library {
        // 首页标题：点击进入完整歌曲页；页头「歌手」次按钮进入歌手页
        let cy = l.home_section_cy();
        let r = rect(l.content_left(), cy - 16.0, 220.0, 32.0);
        if rect_hit(&r, x, y) { h.btn = ids::ALL_SONGS_BTN; return true; }
        if rect_hit(&l.home_artists_btn(), x, y) { h.btn = ids::HOME_ARTISTS; return true; }
        return false;
    }
    if matches!(s.view, View::Playlist(_)) {
        let has_tracks = !s.order.is_empty();
        let can_add = s.alive_count() > 0;
        for (r, id, enabled) in [
            (l.pl_play_all_btn(), ids::PL_PLAY_ALL, has_tracks),
            (l.pl_shuffle_btn(), ids::PL_SHUFFLE, has_tracks),
            (l.pl_add_btn(), ids::PL_ADD, can_add),
            (l.pl_rename_btn(), ids::PL_RENAME, true),
            (l.pl_filter_box(), ids::PL_FILTER, true),
        ] {
            if enabled && rect_hit(&r, x, y) { h.btn = id; return true; }
        }
    }
    if matches!(s.view, View::PlaylistAdd(_)) && rect_hit(&l.pl_done_btn(), x, y) {
        h.btn = ids::PL_DONE;
        return true;
    }
    false
}

/// 播放全部命中
pub(crate) fn hit_mode(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) -> bool {
    if !s.search_query.is_empty() {
        if s.has_visible() && rect_hit(&l.play_all_btn(), x, y) {
            h.btn = ids::PLAY_ALL;
            return true;
        }
        return false;
    }
    if s.view == View::Library {
        // 首页页头「播放全部」主按钮
        if s.has_visible() && rect_hit(&l.play_all_btn(), x, y) {
            h.btn = ids::PLAY_ALL;
            return true;
        }
        return false;
    }
    if matches!(s.view, View::Artist(_) | View::Album(_)) {
        if s.order.is_empty() { return false; }
        if rect_hit(&l.detail_btn(0), x, y) {
            h.btn = ids::PLAY_ALL;
            return true;
        }
        if rect_hit(&l.detail_btn(1), x, y) {
            h.btn = ids::DETAIL_SHUFFLE;
            return true;
        }
        if rect_hit(&l.detail_btn(2), x, y) {
            h.btn = ids::DETAIL_ADD_PL;
            return true;
        }
        return false;
    }
    if s.view != View::AllSongs {
        return false;
    }
    if s.has_visible() && rect_hit(&l.play_all_btn(), x, y) {
        h.btn = ids::PLAY_ALL;
        return true;
    }
    false
}

pub(crate) fn hit_search(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) -> bool {
    crate::ui::search::hit_search(s, l, x, y, h)
}

pub(crate) fn hit_locate(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) {
    if s.view == View::AllSongs && s.current.is_some() && rect_hit(&l.locate_btn(), x, y) {
        h.btn = ids::LOCATE;
    }
}

/// 当前页面的滚动上限：绘制、命中、滚轮共用同一份公式。
pub(crate) fn scroll_max(s: &State, l: &Layout) -> f32 {
    if !s.search_query.is_empty() {
        let sl = l.search_layout(s.search_artist_hits.len(),
                                 s.search_album_hits.len(), s.search_hits.len());
        return (sl.end_y - (l.main_y + l.main_h - 12.0)).max(0.0);
    }
    match s.view {
        View::Settings => crate::ui::settings::max_scroll(s, l),
        View::Playlists => l.pl_max_scroll(s.cfg.playlists.len()),
        View::Artists | View::Albums => {
            let artists = s.view == View::Artists;
            let grid = if artists { s.artist_grid } else { s.album_grid };
            let n = if artists { s.visible_artist_order().len() } else { s.visible_album_order().len() };
            let content = l.grid_content_h(n, artists, grid);
            (content - l.grid_view_h()).max(0.0)
        }
        View::Library => l.home_max_scroll(s.order.len()),
        View::Artist(_) | View::Album(_) => {
            let content = s.order.len() as f32 * list_row_h();
            (content - l.detail_list_h()).max(0.0)
        }
        View::Queue => {
            let n = s.queue_display().len();
            (n as f32 * queue_row_h() - l.list_view_h(View::Queue)).max(0.0)
        }
        _ => (s.rows_h - l.list_view_h(s.view)).max(0.0),
    }
}

/// 当前视图滚动条的几何与归属（绘制、悬停、拖拽共用同一份）。
/// 返回 `(queue, geom)`：`queue = true` 表示队列小窗，滚动量写 `queue_scroll`；
/// 其余都写 `scroll_list`。几何与各页面 `scroll::bar` 调用逐项对齐。
pub(crate) fn scroll_bar(s: &State, l: &Layout) -> Option<(bool, crate::ui::scroll::BarGeom)> {
    if s.queue_open {
        let content = s.queue_display().len() as f32 * l.queue_row_h();
        let max = s.queue_max_scroll(l);
        let r = l.queue_rect();
        return crate::ui::scroll::geom(r.right as f32 - 8.0, l.queue_list_top(),
                                       l.queue_list_h(), s.queue_scroll.clamp(0.0, max),
                                       max, content)
            .map(|g| (true, g));
    }
    if s.view == View::Settings {
        let v = l.settings_view();
        let top = v.top as f32;
        let view_h = (v.bottom - v.top) as f32;
        let max = crate::ui::settings::max_scroll(s, l);
        let content = crate::ui::settings::content_height(s, l);
        return crate::ui::scroll::geom(l.main_x + l.main_w - 8.0, top, view_h,
                                       s.scroll_list.clamp(0.0, max), max, content)
            .map(|g| (false, g));
    }
    let track_x = l.main_x + l.main_w - 8.0;
    let (top, view_h, content): (f32, f32, f32) = if !s.search_query.is_empty() {
        let sl = l.search_layout(s.search_artist_hits.len(),
                                 s.search_album_hits.len(), s.search_hits.len());
        let btop = l.search_body_top();
        let vh = ((l.main_y + l.main_h - 12.0) - btop).max(0.0);
        (btop, vh, (sl.end_y - btop).max(vh))
    } else {
        match s.view {
            View::Library => (l.home_list_top(), l.home_list_h(), s.order.len() as f32 * list_row_h()),
            View::Artists | View::Albums => {
                let artists = s.view == View::Artists;
                let grid = if artists { s.artist_grid } else { s.album_grid };
                let n = if artists {
                    s.visible_artist_order().len()
                } else {
                    s.visible_album_order().len()
                };
                (l.grid_area_top(), l.grid_view_h(), l.grid_content_h(n, artists, grid))
            }
            View::Playlists => {
                let n = s.cfg.playlists.len();
                (l.pl_rows_top(), l.pl_view_h(), n as f32 * l.pl_row_h())
            }
            View::Artist(_) | View::Album(_) => {
                (l.detail_list_top(), l.detail_list_h(),
                 s.order.len() as f32 * list_row_h())
            }
            View::Queue => {
                let content = s.queue_display().len() as f32 * queue_row_h();
                (l.list_top(View::Queue), l.list_view_h(View::Queue), content)
            }
            _ => {
                let top = l.list_top(s.view);
                (top, l.list_view_h(s.view), s.order.len() as f32 * list_row_h())
            }
        }
    };
    let max = scroll_max(s, l);
    crate::ui::scroll::geom(track_x, top, view_h, s.scroll_list.clamp(0.0, max), max, content)
        .map(|g| (false, g))
}

/// 写入滚动位置（滚轮立即到位，拖拽直接跟手）。
pub(crate) fn apply_scroll(s: &mut State, queue: bool, v: f32) {
    if queue {
        s.queue_scroll = v;
    } else {
        s.scroll_list = v;
    }
    s.scroll_hold = 12;
    s.scroll_fade = 1.0;
}

/// 列表行命中（歌曲表 / 队列页 / 歌单页 / 网格）。
pub(crate) fn hit_rows(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) {
    // 空态按钮
    if matches!(s.view, View::Library | View::AllSongs) && s.order.is_empty() {
        if rect_hit(&l.empty_add_btn(), x, y) { h.btn = ids::ADD_FOLDER; }
        return;
    }
    if s.view == View::Settings { return; }

    // 歌手/专辑网格
    if matches!(s.view, View::Artists | View::Albums) {
        let artists = s.view == View::Artists;
        let grid = if artists { s.artist_grid } else { s.album_grid };
        let order = if artists { s.visible_artist_order() } else { s.visible_album_order() };
        let n = order.len();
        let area_top = l.grid_area_top();
        let min_w = if artists { 130.0 } else { 150.0 };
        let cols = l.grid_cols(min_w);
        let scroll = s.scroll_list;
        if y < area_top || y > l.main_y + l.main_h { return; }
        if grid {
            let cell_h = l.grid_cell_h(cols, artists);
            // 按行列直接定位，不再从第一张卡片扫到末尾。
            let cell_w = l.grid_cell_w(cols);
            let gx = x - l.content_left();
            let gy = y - area_top + scroll;
            if gx >= 0.0 && gy >= 0.0 {
                let col = (gx / (cell_w + 16.0)).floor() as usize;
                let row = (gy / (cell_h + 20.0)).floor() as usize;
                let i = row.saturating_mul(cols).saturating_add(col);
                if col < cols && i < n {
                    let cell = l.grid_cell(i, cols, scroll, artists);
                    let target = order[i];
                    if rect_hit(&l.grid_badge(cell, artists), x, y) {
                        h.card_play = Some(target);
                        return;
                    }
                    let rect_i = rect(cell.left as f32, cell.top as f32,
                                      (cell.right - cell.left) as f32, cell_h);
                    if rect_hit(&rect_i, x, y) { h.card_idx = Some(target); return; }
                }
            }
        } else {
            let rh = card_row_h();
            let idx = ((y - area_top + scroll) / rh).floor();
            if idx >= 0.0 && (idx as usize) < n {
                h.card_idx = Some(order[idx as usize]);
                return;
            }
        }
        return;
    }

    if s.view == View::Queue {
        let n = s.queue_display().len();
        if n > 0 {
            if rect_hit(&l.queue_page_clear_btn(), x, y) { h.btn = ids::QUEUE_CLEAR_PAGE; return; }
            if rect_hit(&l.queue_save_btn(), x, y) { h.btn = ids::QUEUE_SAVE; return; }
        }
        let top = l.list_top(View::Queue);
        let row_h = queue_row_h();
        let max = (n as f32 * row_h - l.list_view_h(View::Queue)).max(0.0);
        let scroll = s.scroll_list.clamp(0.0, max).round();
        let qc = l.queue_cols();
        if y >= top && y < l.main_y + l.main_h {
            if let Some((i, remove)) = crate::ui::queue::hit_row(
                top, row_h, scroll, n, x, y, qc.rm_cx, 20.0) {
                if remove { h.queue_remove = Some(i); } else { h.row = Some(i); }
            }
        }
        return;
    }
    if s.view == View::Playlists {
        let n = s.cfg.playlists.len();
        let scroll = s.scroll_list.clamp(0.0, l.pl_max_scroll(n)).round();
        for i in 0..n {
            let mut r = l.pl_row(i);
            r.top -= scroll as i32;
            r.bottom -= scroll as i32;
            if rect_hit(&r, x, y) {
                let mut d = l.pl_delete_btn(i);
                d.top -= scroll as i32;
                d.bottom -= scroll as i32;
                if rect_hit(&d, x, y) { h.btn = ids::PL_DELETE; h.row = Some(i); }
                else { h.row = Some(i); }
                return;
            }
        }
        return;
    }

    // 歌曲表类视图（首页与全部歌曲页同构：标题与表头固定，只滚列表）
    let table_top = match s.view {
        View::Artist(_) | View::Album(_) => l.detail_table_top(),
        View::Library => l.home_table_top(),
        _ => l.table_top(s.view),
    };
    let list_top = table_top + crate::layout::THEAD_H;
    let view_h = match s.view {
        View::Artist(_) | View::Album(_) => l.detail_list_h(),
        View::Library => l.home_list_h(),
        _ => (l.main_y + l.main_h - 12.0 - list_top).max(0.0),
    };
    let max = (s.rows_h - view_h).max(0.0);
    let scroll = s.scroll_list.clamp(0.0, max).round();
    if y >= list_top && y < l.main_y + l.main_h && x >= l.main_x && x < l.main_x + l.main_w {
        let rel = y - list_top + scroll;
        if rel >= 0.0 && rel < s.rows_h {
            let i = s.row_at(rel);
            if s.rows.get(i).is_some() {
                // 歌单详情：行尾移除键；其它表整行可选
                if matches!(s.view, View::Playlist(_)) && x >= l.content_right() - 34.0 {
                    h.heart = Some(i);
                } else {
                    h.row = Some(i);
                }
            }
        }
    }
}
