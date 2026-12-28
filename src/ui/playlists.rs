//! 歌单：总览页（列表风格）+ 详情页 + 添加歌曲页。
use winapi::ctypes::c_void;
use winapi::shared::windef::{HDC, HWND};
use winapi::um::winuser::GetFocus;

use crate::layout::{Layout, list_row_h};
use crate::render::gfx::{
    clip_end, draw_icon, fill_round, label,
};
use crate::state::{State, View};
use crate::theme::scale::*;
use crate::theme::{
    c_mute, c_text, g_mute, g_panel, g_playlist_tone,
};
use crate::ui::icons::Icon;
use crate::ui::ids;
use crate::ui::{scroll, widgets};

/// 单个歌单的总时长（秒）：按保存的路径在存活曲目中匹配。
fn playlist_secs(s: &State, pi: usize) -> u32 {
    let Some(pl) = s.cfg.playlists.get(pi) else { return 0 };
    pl.tracks.iter().map(|p| {
        s.tracks.iter()
            .find(|t| t.path.as_str() == p.as_str())
            .map(|t| t.duration)
            .unwrap_or(0)
    }).sum()
}

/// 歌单总览页（原型 v2：页头标题 + 右上「新建歌单」，行 = 36 色块 + 名称 + 「N 首 · 总时长」+ hover 删除）。
pub(crate) unsafe fn draw_playlists(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let n = s.cfg.playlists.len();
    let x = l.content_left();

    widgets::title_with_meta(hdc, x, l.grid_title_y(), "歌单",
                             &format!("{} 个歌单", n), l.content_w() - 140.0);

    let nb = l.pl_new_btn();
    widgets::button(g, hdc, nb, widgets::ButtonKind::Primary, "新建歌单",
                    Some(Icon::Plus), s.hover_btn == ids::PL_NEW, s.pressed_btn == ids::PL_NEW);

    if n == 0 {
        crate::ui::content::draw_empty_state(g, hdc, s, l, Icon::Playlist,
            "还没有歌单，点右上角新建一个。", false);
        return;
    }

    let rows_top = l.pl_rows_top();
    let view_h = l.pl_view_h();
    let max_scroll = l.pl_max_scroll(n);
    let sc = s.scroll_list.clamp(0.0, max_scroll).round();
    let clip = scroll::main_clip(g, hdc, l, rows_top, view_h);
    let rh = l.pl_row_h();
    for i in 0..n {
        let mut r = l.pl_row(i);
        r.top -= sc as i32;
        r.bottom -= sc as i32;
        if (r.top as f32) > rows_top + view_h { break; }
        if (r.bottom as f32) < rows_top { continue; }
        let hot = s.hover_pl == Some(i);
        let (rx, ry) = (r.left as f32, r.top as f32);
        let rw = (r.right - r.left) as f32;
        widgets::row_bg(g, rx, ry, rw, rh, hot, false, false);
        let cy = ry + rh * 0.5;
        // 歌单主题色 36×36 圆角色块 + 图标（`.pl-tone`）
        let pl = &s.cfg.playlists[i];
        let tx = rx + 12.0;
        fill_round(g, tx, cy - 18.0, 36.0, 36.0, R_MD, g_playlist_tone(pl.tone));
        draw_icon(g, hdc, Icon::Playlist, tx + 18.0, cy, 18.0, crate::theme::g_playlist_ink());
        let meta_x = tx + 36.0 + 14.0;
        let meta_w = (rw - 12.0 - 36.0 - 14.0 - 12.0 - 26.0 - 12.0).max(80.0);
        label(hdc, &pl.name, meta_x, cy - 9.0, meta_w, c_text(), F_MD, W_SEMI);
        let sub = format!("{} 首 · 总时长 {}", pl.tracks.len(),
                          widgets::fmt_span(playlist_secs(s, i), widgets::SpanStyle::Home));
        label(hdc, &sub, meta_x, cy + 9.5, meta_w, c_mute(), F_XS, W_REG);
        // 行尾：仅悬停时显示删除键（原型 `.del{opacity:0}` → hover 1）
        if hot {
            let mut d = l.pl_delete_btn(i);
            d.top -= sc as i32;
            d.bottom -= sc as i32;
            let dh = s.hover_btn == ids::PL_DELETE;
            let hf = widgets::hover_fill(dh);
            if hf != 0 {
                fill_round(g, d.left as f32, d.top as f32, 26.0, 26.0, R_MD, hf);
            }
            let col = if dh {
                crate::theme::ga(255, crate::theme::th().close_hover)
            } else {
                g_mute()
            };
            draw_icon(g, hdc, Icon::Trash, (d.left + d.right) as f32 * 0.5,
                      (d.top + d.bottom) as f32 * 0.5, 15.0, col);
        }
    }
    clip_end(g, hdc, clip);
    scroll::bar(g, l, rows_top, view_h, sc, max_scroll, n as f32 * rh,
                s.scroll_fade, s.scroll_hover);
}

/// 歌单详情 / 添加页（原型 v2 `.pl-detail-top`：色条 + 标题 + 副信息 + 筛选框；右侧四键）。
pub(crate) unsafe fn draw_playlist_detail(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let (pi, adding) = match s.view {
        View::Playlist(pi) => (pi, false),
        View::PlaylistAdd(pi) => (pi, true),
        _ => return,
    };
    let name = s.playlist_name(pi).to_string();
    let x = l.content_left();
    let tone = s.cfg.playlists.get(pi).map(|p| p.tone).unwrap_or(0);
    let total = s.cfg.playlists.get(pi).map(|p| p.tracks.len()).unwrap_or(0);

    // 标题行：4×24 主题色条（r2）+ 23/700 标题（标题文字 x = 内容左缘 + 16）
    let title_cy = l.grid_title_y();
    let title_x = l.pl_title_x();
    let text_w_max = (l.pl_head_text_right() - title_x).max(80.0);
    fill_round(g, x, title_cy - 12.0, 4.0, 24.0, 2.0, g_playlist_tone(tone));
    label(hdc, if adding { "添加歌曲" } else { &name }, title_x, title_cy, text_w_max,
          c_text(), F_4XL, W_BOLD);
    let lead_cy = l.grid_lead_y();
    if adding {
        label(hdc, &format!("{} 首 · 点击整行加入 / 移出", s.order.len()),
              x, lead_cy, l.content_w(), c_mute(), F_SM, W_REG);
    } else {
        let filtering = !s.pl_filter.trim().is_empty();
        let stat = if filtering {
            format!("筛选 {} / {} 首 · 总时长 {}", s.order.len(), total,
                    widgets::fmt_span(s.playlist_visible_secs(), widgets::SpanStyle::Detailed))
        } else {
            format!("{} 首 · 总时长 {}", s.order.len(),
                    widgets::fmt_span(s.playlist_visible_secs(), widgets::SpanStyle::Detailed))
        };
        label(hdc, &stat, x, lead_cy, l.content_w(), c_mute(), F_SM, W_REG);
    }

    if adding {
        let b = l.pl_done_btn();
        widgets::button(g, hdc, b, widgets::ButtonKind::Primary, "完成", None,
                        s.hover_btn == ids::PL_DONE, s.pressed_btn == ids::PL_DONE);
    } else {
        let has_tracks = !s.order.is_empty();
        let b = l.pl_play_all_btn();
        widgets::button_ex(g, hdc, b, widgets::ButtonKind::Primary, "播放全部",
                        Some(Icon::Play), s.hover_btn == ids::PL_PLAY_ALL,
                        s.pressed_btn == ids::PL_PLAY_ALL, has_tracks);
        let sh = l.pl_shuffle_btn();
        widgets::button_ex(g, hdc, sh, widgets::ButtonKind::Secondary, "随机播放",
                        Some(Icon::Shuffle), s.hover_btn == ids::PL_SHUFFLE,
                        s.pressed_btn == ids::PL_SHUFFLE, has_tracks);
        let a = l.pl_add_btn();
        widgets::button_ex(g, hdc, a, widgets::ButtonKind::Secondary, "添加歌曲", None,
                        s.hover_btn == ids::PL_ADD,
                        s.pressed_btn == ids::PL_ADD, s.alive_count() > 0);
        let r = l.pl_rename_btn();
        widgets::button(g, hdc, r, widgets::ButtonKind::Secondary, "重命名", None,
                        s.hover_btn == ids::PL_RENAME, s.pressed_btn == ids::PL_RENAME);

        // 筛选输入框底：原生 EDIT 画上面，这里画圆角框与聚焦描边（边框 accent + 3px 柔光）
        let fb = l.pl_filter_box();
        let (fx, fy) = (fb.left as f32, fb.top as f32);
        let (fw, fh) = ((fb.right - fb.left) as f32, (fb.bottom - fb.top) as f32);
        let editing = crate::search_edit::PL_EDIT_HWND != 0
            && GetFocus() == crate::search_edit::PL_EDIT_HWND as HWND;
        fill_round(g, fx, fy, fw, fh, R_MD, g_panel());
        if editing {
            widgets::stroke_round_w(g, fx - 3.0, fy - 3.0, fw + 6.0, fh + 6.0,
                                    R_MD + 3.0, crate::theme::th().accent_soft, 3.0);
        }
        widgets::stroke_round(g, fx, fy, fw, fh, R_MD,
                              if editing { crate::theme::g_accent() } else { crate::theme::g_line2() });
    }

    let table_top = l.table_top(s.view);
    let view_h = l.list_view_h(s.view);
    let filtering = !adding && !s.pl_filter.trim().is_empty();
    let (empty_icon, empty) = if adding { (Icon::Music, "曲库是空的") }
                else if filtering { (Icon::Search, "没有匹配的歌曲，换个关键词试试。") }
                else { (Icon::Music, "这个歌单还没有歌曲。") };
    let add_pl = if adding {
        match s.view { View::PlaylistAdd(pi) => Some(pi), _ => None }
    } else { None };
    crate::ui::library::draw_song_table(g, hdc, s, l, table_top, view_h, list_row_h(),
        &s.order, !adding, add_pl, empty_icon, empty);
}
