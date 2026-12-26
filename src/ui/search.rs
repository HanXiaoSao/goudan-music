//! 搜索结果页：分组展示匹配到的歌手卡片、专辑卡片与歌曲表。
//! 歌手 / 专辑卡片可点击进入对应详情页；歌曲行命中关键词高亮显示。
use winapi::ctypes::c_void;
use winapi::shared::windef::HDC;

use crate::layout::{list_row_h, Layout};
use crate::render::elevate::{elevate, Level};
use crate::render::gfx::{
    clip_end, draw_icon, fill_round, fill_round_grad, label, label_mark, label_right,
    text_center_y, text_w,
};
use crate::state::State;
use crate::theme::scale::*;
use crate::theme::{c_accent, c_mute, c_text, c_text2, g_accent, g_card_top, g_mute, g_text};
use crate::ui::content::{draw_header_controls, draw_table_header_g};
use crate::ui::icons::Icon;
use crate::ui::list::{track_row, RowIcon, TrackRow};
use crate::ui::scroll;
use crate::ui::widgets;
use crate::ui::Hit;

/// 搜索页正文顶部（标题区下方），结果分组从这里开始裁剪/滚动。
fn body_top(l: &Layout) -> f32 {
    l.view_top() + crate::layout::PAD_TOP + 72.0
}

pub(crate) unsafe fn draw_search(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let na = s.search_artists().len();
    let nal = s.search_albums().len();
    let ns = s.search_results().len();
    let title = format!("“{}” 的搜索结果", s.search_query);
    let sub = if na + nal + ns == 0 {
        "没有匹配的内容  ·  换个关键词试试".to_string()
    } else {
        let mut parts: Vec<String> = Vec::new();
        if na > 0 { parts.push(format!("{na} 位歌手")); }
        if nal > 0 { parts.push(format!("{nal} 张专辑")); }
        if ns > 0 { parts.push(format!("{ns} 首歌曲")); }
        format!("{}  ·  跨全部文件夹", parts.join(" · "))
    };
    let x = l.content_left();
    let top = l.view_top();
    label(hdc, &title, x, top + crate::layout::PAD_TOP + 17.0, l.content_w() - 140.0,
          c_text(), F_4XL, W_BOLD);
    label(hdc, &sub, x, top + crate::layout::PAD_TOP + 47.0, 520.0, c_mute(), F_SM, W_REG);
    if ns > 0 {
        draw_header_controls(g, hdc, s, l);
    }

    if na + nal + ns == 0 {
        draw_empty_search(g, hdc, s, l);
        return;
    }

    let terms = &s.search_terms;

    let sl = l.search_layout(na, nal, ns);
    let view_bottom = l.main_y + l.main_h - 12.0;
    let max_scroll = (sl.end_y - view_bottom).max(0.0);
    let scroll = s.scroll_list.clamp(0.0, max_scroll).round();
    let btop = body_top(l);
    let clip = scroll::main_clip(g, hdc, l, btop, (view_bottom - btop).max(0.0));

    // ---- 歌手分组 -----------------------------------------------------------
    if na > 0 {
        let sec_y = sl.artists_title_y - scroll;
        widgets::subhead(g, hdc, x, sec_y, "歌手", l.content_w());
        let meta = if na > sl.artist_cols { format!("显示前 {} / 共 {na} 位", sl.artist_cols) }
                   else { format!("{na} 位") };
        label_right(hdc, &meta, l.content_right(), sec_y, 160.0,
                    c_text2(), F_XS, W_MED);
        for (i, &ai) in s.search_artists().iter().take(sl.artist_cols).enumerate() {
            let r = sl.artist_card(l, i);
            let y = r.top as f32 - scroll;
            let h = (r.bottom - r.top) as f32;
            if y + h < btop || y > view_bottom { continue; }
            draw_artist_card(g, hdc, s, r.left as f32, y,
                             (r.right - r.left) as f32, h, ai,
                             s.hover_search_artist == Some(ai), terms);
        }
    }

    // ---- 专辑分组 -----------------------------------------------------------
    if nal > 0 {
        let sec_y = sl.albums_title_y - scroll;
        widgets::subhead(g, hdc, x, sec_y, "专辑", l.content_w());
        let meta = if nal > sl.album_cols { format!("显示前 {} / 共 {nal} 张", sl.album_cols) }
                   else { format!("{nal} 张") };
        label_right(hdc, &meta, l.content_right(), sec_y, 160.0,
                    c_text2(), F_XS, W_MED);
        for (i, &ai) in s.search_albums().iter().take(sl.album_cols).enumerate() {
            let r = sl.album_card(l, i);
            let y = r.top as f32 - scroll;
            let h = (r.bottom - r.top) as f32;
            if y + h < btop || y > view_bottom { continue; }
            draw_album_card(g, hdc, s, r.left as f32, y,
                            (r.right - r.left) as f32, h, ai,
                            s.hover_search_album == Some(ai), terms);
        }
    }

    // ---- 歌曲分组 -----------------------------------------------------------
    if ns > 0 {
        let sec_y = sl.songs_title_y - scroll;
        widgets::subhead(g, hdc, x, sec_y, "歌曲", l.content_w());
        label_right(hdc, &format!("{ns} 首"), l.content_right(), sec_y, 120.0,
                    c_text2(), F_XS, W_MED);
        let (tx, ax, alx, right) = l.cols();
        let table_top = sl.table_top - scroll;
        draw_table_header_g(g, hdc, table_top, tx, ax, alx, right);
        let list_top = sl.list_top - scroll;
        let row_h = list_row_h();
        let first = ((btop - list_top) / row_h).floor().max(0.0) as usize;
        let last = ((((view_bottom - list_top) / row_h).ceil().max(0.0) as usize) + 1)
            .min(ns);
        let x0 = l.content_left();
        let w = l.content_w();
        for i in first..last {
            let ti = s.search_results()[i];
            let Some(track) = s.tracks.get(ti) else { continue };
            let y = list_top + i as f32 * row_h;
            track_row(g, hdc, &TrackRow {
                track, y, h: row_h,
                cols: (tx, ax, alx, right),
                x0, w,
                cur: Some(ti) == s.current,
                hover: s.hover_row == Some(i),
                picked: s.selected == Some(ti) || s.sel.contains(&ti),
                held: s.pressed_row == Some(i),
                icon: RowIcon::None,
                index: i as u32 + 1,
                cover: s.track_cover(ti).map(|c| (c.img, c.px)),
                highlight: Some(terms),
            });
        }
    }
    clip_end(g, hdc, clip);

    let bh = (view_bottom - btop).max(0.0);
    let content_h = (sl.end_y - btop).max(bh);
    scroll::bar(g, l, btop, bh, scroll, max_scroll, content_h,
                s.scroll_fade, s.scroll_hover);
}

unsafe fn draw_empty_search(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    let cx = l.main_x + l.main_w * 0.5;
    let cy = l.view_top() + (l.main_h * 0.42).max(120.0);
    widgets::card(g, cx - 210.0, cy - 70.0, 420.0, 180.0, R_2XL);
    fill_round(g, cx - 36.0, cy - 46.0, 72.0, 72.0, 36.0,
               crate::theme::ga(crate::theme::th().chip_a, crate::theme::th().t1));
    draw_icon(g, hdc, Icon::Search, cx, cy - 10.0, 28.0, crate::theme::g_text2());
    let title = format!("没有找到“{}”", s.search_query);
    let tw = text_w(hdc, &title, F_3XL, W_SEMI) as f32;
    text_center_y(hdc, &title, cx - tw * 0.5, cy + 44.0, c_text(), F_3XL, W_SEMI);
    let hint = "试试歌手、专辑、歌曲名，或拼音全拼 / 首字母";
    let hw = text_w(hdc, hint, F_SM, W_REG) as f32;
    text_center_y(hdc, hint, cx - hw * 0.5, cy + 72.0, c_mute(), F_SM, W_REG);
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_artist_card(
    g: *mut c_void, hdc: HDC, s: &State,
    x: f32, y: f32, w: f32, h: f32, ai: usize, hot: bool, terms: &[String],
) {
    if hot {
        elevate(g, x, y + 4.0, w, h, R_LG, Level::Card);
    }
    widgets::card(g, x, y, w, h, R_LG);
    if hot {
        widgets::stroke_round(g, x, y, w, h, R_LG, g_accent());
    }
    let name = s.artist_groups.get(ai).map(|g| g.0.clone()).unwrap_or_default();
    let n = s.artist_groups.get(ai).map(|g| g.1.len()).unwrap_or(0);
    // 圆形头像 36
    let asz = 36.0;
    let ax = x + 12.0;
    let ay = y + (h - asz) * 0.5;
    if let Some(c) = s.artist_cover_key(ai).and_then(|k| s.cache.covers.get(&k)) {
        c.paint_on(g, ax, ay, asz, asz * 0.5, g_card_top());
    } else {
        let (g1, g2) = crate::theme::cover_grad(ai);
        fill_round_grad(g, ax, ay, asz, asz, asz * 0.5, g1, g2);
        let letter = name.chars().next().map(|c| c.to_string()).unwrap_or_default();
        let lw = text_w(hdc, &letter, 15, W_BOLD) as f32;
        text_center_y(hdc, &letter, ax + (asz - lw) * 0.5, ay + asz * 0.5,
                      crate::theme::c_on_grad(), 15, W_BOLD);
    }
    let tx = x + 58.0;
    let tw = (w - 58.0 - 28.0).max(40.0);
    label_mark(hdc, &name, tx, y + 21.0, tw, c_text(), c_accent(), F_MD, W_SEMI, terms);
    label(hdc, &format!("{n} 首歌曲"), tx, y + 40.0, tw, c_mute(), F_XS, W_REG);
    draw_icon(g, hdc, Icon::ChevronRight, x + w - 16.0, y + h * 0.5, 14.0,
              if hot { g_text() } else { g_mute() });
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_album_card(
    g: *mut c_void, hdc: HDC, s: &State,
    x: f32, y: f32, w: f32, h: f32, ai: usize, hot: bool, terms: &[String],
) {
    if hot {
        elevate(g, x, y + 4.0, w, h, R_LG, Level::Card);
    }
    widgets::card(g, x, y, w, h, R_LG);
    if hot {
        widgets::stroke_round(g, x, y, w, h, R_LG, g_accent());
    }
    let (name, artist, key) = s.albums.get(ai)
        .map(|a| (a.name.clone(), a.artist.clone(), Some(a.key)))
        .unwrap_or_else(|| (String::new(), String::new(), None));
    let csz = 40.0;
    let cx = x + 12.0;
    let cy = y + (h - csz) * 0.5;
    if let Some(c) = key.and_then(|k| s.cache.covers.get(&k)) {
        c.paint_on(g, cx, cy, csz, 8.0, g_card_top());
    } else {
        let (g1, g2) = crate::theme::cover_grad(ai);
        fill_round_grad(g, cx, cy, csz, csz, 8.0, g1, g2);
    }
    let tx = x + 60.0;
    let tw = (w - 60.0 - 28.0).max(40.0);
    label_mark(hdc, &name, tx, y + 23.0, tw, c_text(), c_accent(), F_MD, W_SEMI, terms);
    label_mark(hdc, if artist.is_empty() { "未知歌手" } else { &artist },
               tx, y + 41.0, tw, c_text2(), c_accent(), F_XS, W_REG, terms);
    draw_icon(g, hdc, Icon::ChevronRight, x + w - 16.0, y + h * 0.5, 14.0,
              if hot { g_text() } else { g_mute() });
}

pub(crate) fn hit_search(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) -> bool {
    if s.search_query.is_empty() { return false; }
    if !(x >= l.main_x && x < l.main_x + l.main_w
        && y >= l.view_top() && y < l.main_y + l.main_h) {
        return false;
    }
    let na = s.search_artists().len();
    let nal = s.search_albums().len();
    let ns = s.search_results().len();
    if na + nal + ns == 0 { return true; }
    let sl = l.search_layout(na, nal, ns);
    let view_bottom = l.main_y + l.main_h - 12.0;
    let max = (sl.end_y - view_bottom).max(0.0);
    let scroll = s.scroll_list.clamp(0.0, max).round();
    let btop = body_top(l);
    if y < btop { return true; }

    for i in 0..na.min(sl.artist_cols) {
        let r = sl.artist_card(l, i);
        let rr = crate::layout::rect(r.left as f32, r.top as f32 - scroll,
            (r.right - r.left) as f32, (r.bottom - r.top) as f32);
        if crate::layout::rect_hit(&rr, x, y) {
            h.search_artist = s.search_artists().get(i).copied();
            return true;
        }
    }
    for i in 0..nal.min(sl.album_cols) {
        let r = sl.album_card(l, i);
        let rr = crate::layout::rect(r.left as f32, r.top as f32 - scroll,
            (r.right - r.left) as f32, (r.bottom - r.top) as f32);
        if crate::layout::rect_hit(&rr, x, y) {
            h.search_album = s.search_albums().get(i).copied();
            return true;
        }
    }
    if ns > 0 {
        let top = sl.list_top - scroll;
        if y >= top && y < view_bottom {
            let i = ((y - top) / list_row_h()).floor();
            if i >= 0.0 && (i as usize) < ns {
                h.row = Some(i as usize);
            }
        }
    }
    true
}
