//! 曲库一族页面的统一绘制：首页 / 歌手 / 专辑 / 歌手详情 / 专辑详情 / 歌曲表。
//!
//! 所有列表与卡片共用 `list::track_row`、`widgets` 控件与 `layout` 几何，
//! 避免每页各画一套导致的坐标漂移。
use winapi::ctypes::c_void;
use winapi::shared::windef::HDC;

use crate::layout::{Layout, COL_DUR, COL_GAP, COL_IDX, COL_PAD, THEAD_H, card_row_h, list_row_h};
use crate::render::gfx::{
    clip_end, draw_icon, fill_round, fill_round_grad_v, label, label_top, text,
    text_center_y, text_w,
};
use crate::render::elevate::{elevate, Level};
use crate::state::State;
use crate::theme::scale::*;
use crate::theme::{
    c_mute, c_on_grad, c_on_grad_soft_of, c_text, c_text2, ga, th,
};
use crate::ui::icons::Icon;
use crate::ui::list::{track_row, RowIcon, TrackRow};
use crate::ui::scroll;
use crate::ui::widgets;

/// 表头：`# 歌曲 歌手 专辑 时长`（高 32、底部 1px line 分割线）。
pub(crate) unsafe fn draw_table_header_g(g: *mut c_void, hdc: HDC, top: f32,
                                           tx: f32, ax: f32, alx: f32, right: f32) {
    let cy = top + THEAD_H * 0.5;
    // 底部分割线：整行（含左右 padding）
    let line_l = tx - (COL_PAD + COL_IDX + COL_GAP);
    let line_r = right + COL_PAD;
    crate::render::gfx::fill_round(g, line_l, top + THEAD_H - 1.0,
                                   line_r - line_l, 1.0, 0.0, crate::theme::g_line());
    let hash_w = crate::render::gfx::text_w(hdc, "#", F_XS, W_MED) as f32;
    // 序号列中心与行序号共用同一个式子（tx 就是封面列起点）
    text_center_y(hdc, "#", tx - COL_GAP - COL_IDX * 0.5 - hash_w * 0.5, cy,
                  c_mute(), F_XS, W_MED);
    // 表头与行同 grid：`歌曲` 对齐到 2fr 列起点（行内封面也在该点），
    // 不跟到歌名起点，否则表头会比行内容右移 44px。
    label(hdc, "歌曲", tx, cy, ax - tx - COL_GAP, c_mute(), F_XS, W_SEMI);
    label(hdc, "歌手", ax, cy, alx - ax - COL_GAP, c_mute(), F_XS, W_SEMI);
    label(hdc, "专辑", alx, cy,
          right - COL_DUR - COL_GAP - alx,
          c_mute(), F_XS, W_SEMI);
    crate::render::gfx::text_right_center_y(hdc, "时长", right, cy, c_mute(), F_XS, W_SEMI);
}

/// 歌曲行批量绘制（唯一实现）：`top` 是第一行在屏幕上的 y（已扣滚动）。
/// 只画与 `[clip_top, clip_top + clip_h]` 相交的行，裁剪由本函数成对完成。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn draw_song_rows(
    g: *mut c_void, hdc: HDC, s: &State, l: &Layout,
    top: f32, rows: &[usize], row_h: f32, can_remove: bool, add_pl: Option<usize>,
    clip_top: f32, clip_h: f32,
) {
    if rows.is_empty() || clip_h <= 0.0 { return; }
    let (tx, ax, alx, right) = l.cols();
    let x0 = l.content_left();
    let first = ((clip_top - top) / row_h).floor().max(0.0) as usize;
    let last = ((((clip_top + clip_h - top) / row_h).ceil().max(0.0) as usize) + 1)
        .min(rows.len());
    if first >= last { return; }
    let clip = scroll::main_clip(g, hdc, l, clip_top, clip_h);
    for (i, &ti) in rows.iter().enumerate().take(last).skip(first) {
        let Some(track) = s.tracks.get(ti) else { continue };
        let y = top + i as f32 * row_h;
        if y + row_h < clip_top - 2.0 || y > clip_top + clip_h + 2.0 { continue; }
        track_row(g, hdc, &TrackRow {
            track,
            y,
            h: row_h,
            cols: (tx, ax, alx, right),
            x0,
            w: l.content_w(),
            cur: Some(ti) == s.current,
            hover: s.hover_row == Some(i),
            picked: s.selected == Some(ti) || s.sel.contains(&ti),
            held: s.pressed_row == Some(i),
            icon: if let Some(pi) = add_pl {
                if s.playlist_contains(pi, ti) { RowIcon::Added } else { RowIcon::Add }
            } else if can_remove { RowIcon::Remove } else { RowIcon::None },
            index: i as u32 + 1,
            cover: s.track_cover(ti).map(|c| (c.img, c.px)),
            highlight: None,
        });
    }
    clip_end(g, hdc, clip);
}

/// 歌曲表（全部歌曲 / 歌手详情 / 专辑详情 / 歌单详情共用）。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn draw_song_table(
    g: *mut c_void, hdc: HDC, s: &State, l: &Layout,
    table_top: f32, view_h: f32, row_h: f32, list: &[usize],
    can_remove: bool, add_pl: Option<usize>, empty_text: &str,
) {
    let (tx, ax, alx, right) = l.cols();
    let x0 = l.content_left();
    let list_top = table_top + THEAD_H;
    let content = list.len() as f32 * row_h;
    let max_scroll = (content - view_h).max(0.0);
    let scroll = s.scroll_list.clamp(0.0, max_scroll).round();

    draw_table_header_g(g, hdc, table_top, tx, ax, alx, right);

    if list.is_empty() {
        text(hdc, empty_text, x0 as i32, (list_top + 24.0) as i32, c_mute(), F_MD, W_REG);
        return;
    }

    draw_song_rows(g, hdc, s, l, list_top - scroll, list, row_h, can_remove, add_pl,
                   list_top, view_h);
    scroll::bar(g, l, list_top, view_h, scroll, max_scroll, content,
                s.scroll_fade, s.scroll_hover);
}

/// 居中截断文字（居中版 `label`，用于网格卡片的名字 / 副标题）。
#[allow(clippy::too_many_arguments)]
unsafe fn label_center(hdc: HDC, txt: &str, cx: f32, cy: f32, max_w: f32,
                       color: u32, size: i32, weight: i32) {
    if txt.is_empty() { return; }
    let s = crate::render::gfx::ellipsize(hdc, txt, size, weight, max_w.max(8.0) as i32);
    let tw = text_w(hdc, &s, size, weight) as f32;
    text_center_y(hdc, &s, cx - tw * 0.5, cy, color, size, weight);
}

/// 卡片 hover 播放角标：accent 实心圆 + 白色 play（设计稿 `.play-badge`）。
/// 按 hover_mix 淡入，网格卡片悬停时不再瞬间弹出。
unsafe fn draw_play_badge(g: *mut c_void, hdc: HDC, r: winapi::shared::windef::RECT, icon: f32) {
    let k = widgets::hover_mix();
    let (x, y) = (r.left as f32, r.top as f32);
    let w = (r.right - r.left) as f32;
    fill_round(g, x, y, w, w, w * 0.5, ga((255.0 * k) as u8, th().accent));
    if k > 0.5 {
        draw_icon(g, hdc, Icon::Play, x + w * 0.5 + 0.5, y + w * 0.5, icon,
                  crate::theme::g_on_accent());
    }
}

/// 列表态悬停时缩略图上的深色播放遮罩（设计稿 `.list-item .thumb .play-badge`）。
/// 遮罩按 hover_mix 淡入；图标在遮罩过半后出现，避免在亮图上先露出黑/白块。
unsafe fn thumb_hover_overlay(g: *mut c_void, hdc: HDC, x: f32, cy: f32, size: f32, radius: f32) {
    let k = widgets::hover_mix();
    fill_round(g, x, cy - size * 0.5, size, size, radius, ga((107.0 * k) as u8, (0, 0, 0)));
    if k > 0.5 {
        draw_icon(g, hdc, Icon::Play, x + size * 0.5 + 0.5, cy, 18.0, ga(255, (255, 255, 255)));
    }
}

/// 首页：直接展示全部歌曲列表（不再有问候语与「继续收听」Hero 栏）。
pub(crate) unsafe fn draw_home(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    if s.order.is_empty() && s.folder_filter.is_none() {
        crate::ui::content::draw_empty_state(g, hdc, s, l, "还没有音乐",
            "添加音乐文件夹，开始构建你的曲库。", true);
        return;
    }
    let x = l.content_left();
    widgets::title_with_meta(hdc, x, l.home_hello_y(), "全部歌曲",
                             &format!("{} 首", s.alive_count()), l.content_w());
    draw_song_table(g, hdc, s, l, l.home_table_top(), l.home_list_h(), list_row_h(),
                    &s.order, false, None, "当前文件夹下没有歌曲");
}

/// 歌手网格 / 列表
pub(crate) unsafe fn draw_artists(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    draw_grid_page(g, hdc, s, l, true);
}

/// 专辑网格 / 列表
pub(crate) unsafe fn draw_albums(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    draw_grid_page(g, hdc, s, l, false);
}

/// 网格页统一实现：歌手（圆形头像）和专辑（封面方块）共用。
unsafe fn draw_grid_page(g: *mut c_void, hdc: HDC, s: &State, l: &Layout, artists: bool) {
    let x = l.content_left();
    let w = l.content_w();
    let title = if artists { "歌手" } else { "专辑" };
    let total = if artists { s.artist_groups.len() } else { s.album_order.len() };
    let order = if artists { s.visible_artist_order() } else { s.visible_album_order() };
    let count = order.len();
    let grid = if artists { s.artist_grid } else { s.album_grid };

    widgets::title_with_meta(hdc, x, l.grid_title_y(), title,
                             &format!("{} {}", total, if artists { "位" } else { "张" }), w);
    let lead = if artists { "浏览你的音乐库，按歌手发现熟悉的声音。" }
               else { "按专辑整理你的收藏，点封面即可播放。" };
    label(hdc, lead, x, l.grid_lead_y(), w, c_mute(), F_SM, W_REG);

    widgets::subhead(g, hdc, x, l.grid_sub_y(),
                     if artists { "全部歌手" } else { "全部专辑" }, w);
    let (gi, li, ids_pair) = if artists {
        (Icon::Grid, Icon::List, (crate::ui::ids::ARTIST_GRID, crate::ui::ids::ARTIST_LIST))
    } else {
        (Icon::Grid, Icon::List, (crate::ui::ids::ALBUM_GRID, crate::ui::ids::ALBUM_LIST))
    };
    for (i, (txt, ic)) in [("网格", gi), ("列表", li)].iter().enumerate() {
        let r = l.grid_tool_btn(i);
        let on = (i == 0) == grid;
        widgets::tool_button(g, hdc, r, txt, Some(*ic), on,
                             s.hover_btn == if i == 0 { ids_pair.0 } else { ids_pair.1 });
    }

    // 筛选胶囊（全部 / 无损 / 有封面）
    for (i, label) in ["全部", "无损", "有封面"].iter().enumerate() {
        let r = l.grid_filter_btn(i);
        widgets::tool_button(g, hdc, r, label, None, s.grid_filter == i as u8,
                             s.hover_btn == crate::ui::ids::GRID_FILTER_BASE + i as u8);
    }

    let area_top = l.grid_area_top();
    let view_h = l.grid_view_h();
    let min_w = if artists { 130.0 } else { 150.0 };
    let cols = l.grid_cols(min_w);
    let scroll = s.scroll_list;
    if count == 0 {
        // 与首页 / 队列 / 搜索同一套卡片化空态，不再是一行灰字
        let (title, hint) = if artists {
            ("还没有歌手", "扫描媒体库后会自动按歌手分组。")
        } else {
            ("还没有专辑", "扫描媒体库后会自动整理专辑。")
        };
        crate::ui::content::draw_empty_state(g, hdc, s, l, title, hint, false);
        return;
    }
    let clip = scroll::main_clip(g, hdc, l, area_top, view_h);

    if grid {
        let wcell = l.grid_cell_w(cols);
        let cell_h = l.grid_cell_h(cols, artists);
        let first_row = (scroll / (cell_h + 20.0)).floor().max(0.0) as usize;
        for (i, &target) in order.iter().enumerate().take(count).skip(first_row * cols) {
            let cell = l.grid_cell(i, cols, scroll, artists);
            let (cx, y) = (cell.left as f32, cell.top as f32);
            if y > area_top + view_h { break; }
            if y + cell_h < area_top { continue; }
            if s.hover_card == Some(target) {
                elevate(g, cx, y + 4.0, wcell, cell_h, R_LG, Level::Card);
                widgets::row_bg(g, cx, y, wcell, cell_h, true, false, false);
            }
            if artists {
                let name = s.artist_groups.get(target).map(|g| g.0.clone()).unwrap_or_default();
                let samples = s.artist_groups.get(target).map(|g| g.1.len()).unwrap_or(0);
                // 圆形头像：cell 内缩 10（设计稿 `padding:14px 10px`），底色用 8 组渐变
                let ava = wcell - 20.0;
                let (avx, avy) = (cx + 10.0, y + 14.0);
                if let Some(c) = s.artist_cover_key(target).and_then(|k| s.cache.covers.get(&k)) {
                    let ring = crate::theme::g_row_surface_mix(
                        s.hover_card == Some(target), false, false, widgets::hover_mix());
                    c.paint_on(g, avx, avy, ava, ava * 0.5, ring);
                } else {
                    fill_round(g, avx, avy, ava, ava, ava * 0.5, crate::theme::g_cover_empty());
                    let letter = name.chars().next().map(|c| c.to_string()).unwrap_or_default();
                    let tw = text_w(hdc, &letter, F_AVATAR_GRID, W_BOLD) as f32;
                    text_center_y(hdc, &letter, avx + (ava - tw) * 0.5, avy + ava * 0.5,
                                  c_text2(), F_AVATAR_GRID, W_BOLD);
                }
                // 名字 13/600（居中，设计稿 `text-align:center`）
                label_center(hdc, &name, cx + wcell * 0.5, avy + ava + 12.0 + 9.0,
                             wcell - 8.0, c_text(), F_MD, W_SEMI);
                let secs = s.cache.stats.artist_secs.get(target).copied().unwrap_or(0);
                label_center(hdc, &format!("{samples} 首 · {}", widgets::fmt_span(secs, widgets::SpanStyle::Home)),
                             cx + wcell * 0.5,
                             avy + ava + 12.0 + 18.0 + 4.0 + 7.0,
                             wcell - 8.0, c_mute(), F_XS, W_REG);
                // hover 播放角标
                if s.hover_card == Some(target) {
                    draw_play_badge(g, hdc, l.grid_badge(cell, true), 16.0);
                }
            } else {
                let key = target;
                let art = wcell - 16.0;
                let (ax, ay) = (cx + 8.0, y + 8.0);
                if let Some(c) = s.album_key_of_idx(key).and_then(|k| s.cache.covers.get(&k)) {
                    let ring = crate::theme::g_row_surface_mix(
                        s.hover_card == Some(target), false, false, widgets::hover_mix());
                    c.paint_on(g, ax, ay, art, 10.0, ring);
                } else {
                    fill_round(g, ax, ay, art, art, 10.0, crate::theme::g_cover_empty());
                }
                if let Some(a) = s.albums.get(key) {
                    // 名字 12/600 `margin-top:10px`，歌手 11/400 `margin-top:3px`
                    label(hdc, &a.name, ax, ay + art + 10.0 + 8.0, art,
                          c_text(), F_SM, W_SEMI);
                    label(hdc, &a.artist, ax, ay + art + 10.0 + 17.0 + 3.0 + 7.0, art,
                          c_mute(), F_XS, W_REG);
                }
                if s.hover_card == Some(target) {
                    draw_play_badge(g, hdc, l.grid_badge(cell, false), 17.0);
                }
            }
        }
    } else {
        let rh = card_row_h();
        let first = (scroll / rh).floor() as usize;
        for (i, &target) in order.iter().enumerate().take(count).skip(first) {
            let y = area_top + i as f32 * rh - scroll;
            if y > area_top + view_h { break; }
            if y + rh < area_top { continue; }
            let hot = s.hover_card == Some(target);
            widgets::row_bg(g, x, y, w, rh, hot, false, false);
            let cy = y + rh * 0.5;
            let (name, sub) = if artists {
                let name = s.artist_groups.get(target).map(|g| g.0.clone()).unwrap_or_default();
                let n = s.artist_groups.get(target).map(|g| g.1.len()).unwrap_or(0);
                let secs = s.cache.stats.artist_secs.get(target).copied().unwrap_or(0);
                (name, format!("{n} 首 · {}", widgets::fmt_span(secs, widgets::SpanStyle::Home)))
            } else {
                let key = target;
                let (name, artist) = s.albums.get(key)
                    .map(|a| (a.name.clone(), a.artist.clone()))
                    .unwrap_or_default();
                (name, artist)
            };
            // 设计稿 `.list-item{padding:0 12px;gap:14px}`，缩略图 44 r7（歌手圆头像用 50%）
            let (tx, th_thumb) = (x + 12.0, 44.0);
            let meta_x = tx + th_thumb + 14.0;
            let meta_w = (x + w - meta_x - 44.0).max(80.0);
            if artists {
                if let Some(c) = s.artist_cover_key(target).and_then(|k| s.cache.covers.get(&k)) {
                    let ring = crate::theme::g_row_surface_mix(hot, false, false, widgets::hover_mix());
                    c.paint_on(g, tx, cy - th_thumb * 0.5, th_thumb, th_thumb * 0.5, ring);
                } else {
                    fill_round(g, tx, cy - th_thumb * 0.5, th_thumb, th_thumb, th_thumb * 0.5,
                               crate::theme::g_cover_empty());
                    let letter = name.chars().next().map(|c| c.to_string()).unwrap_or_default();
                    let tw = text_w(hdc, &letter, F_AVATAR_LIST, W_BOLD) as f32;
                    text_center_y(hdc, &letter, tx + th_thumb * 0.5 - tw * 0.5, cy,
                                  c_text2(), F_AVATAR_LIST, W_BOLD);
                }
                if hot { thumb_hover_overlay(g, hdc, tx, cy, th_thumb, th_thumb * 0.5); }
            } else {
                let key = target;
                if let Some(c) = s.album_key_of_idx(key).and_then(|k| s.cache.covers.get(&k)) {
                    let ring = crate::theme::g_row_surface_mix(hot, false, false, widgets::hover_mix());
                    c.paint_on(g, tx, cy - th_thumb * 0.5, th_thumb, R_THUMB, ring);
                } else {
                    fill_round(g, tx, cy - th_thumb * 0.5, th_thumb, th_thumb, R_THUMB,
                               crate::theme::g_cover_empty());
                }
                if hot { thumb_hover_overlay(g, hdc, tx, cy, th_thumb, R_THUMB); }
            }
            // 名字 13/600 + 副标题 11/400 `margin-top:3px`
            label(hdc, &name, meta_x, cy - 9.0, meta_w, c_text(), F_MD, W_SEMI);
            label(hdc, &sub, meta_x, cy + 10.0, meta_w, c_mute(), F_XS, W_REG);
            // 列表态行尾序号（设计稿 `.list-item .count{font-size:11px;color:var(--t3)}`）
            let count = format!("{:02}", i + 1);
            crate::render::gfx::label_right(hdc, &count, x + w - 12.0, cy, 30.0,
                                            c_mute(), F_XS, W_REG);
        }
    }
    clip_end(g, hdc, clip);

    let content_h = l.grid_content_h(count, artists, grid);
    let max_scroll = (content_h - view_h).max(0.0);
    scroll::bar(g, l, area_top, view_h, scroll, max_scroll, content_h,
                s.scroll_fade, s.scroll_hover);
}

/// 歌手详情页
pub(crate) unsafe fn draw_artist_detail(g: *mut c_void, hdc: HDC, s: &State, l: &Layout, ai: usize) {
    let Some((name, idxs)) = s.artist_groups.get(ai) else { return };
    let secs = s.cache.stats.artist_secs.get(ai).copied().unwrap_or(0);
    let stat = format!("{} 首 · {} · 本地音乐", idxs.len(), widgets::fmt_span(secs, widgets::SpanStyle::Home));
    let cover = s.artist_cover_key(ai).and_then(|k| s.cache.covers.get(&k));
    draw_detail_page(g, hdc, s, l, name, "歌手", &stat, true, cover, None, ai);
}

/// 专辑详情页
pub(crate) unsafe fn draw_album_detail(g: *mut c_void, hdc: HDC, s: &State, l: &Layout, ai: usize) {
    let Some(a) = s.albums.get(ai) else { return };
    let stat = format!("{} · 本地音乐", a.artist);
    let cover = s.cache.covers.get(&a.key);
    draw_detail_page(g, hdc, s, l, &a.name, "专辑", &stat, false, cover, Some(a.key), ai);
}

/// 详情页共用：渐变 Banner + 标题 + 曲目表。
#[allow(clippy::too_many_arguments)]
unsafe fn draw_detail_page(
    g: *mut c_void, hdc: HDC, s: &State, l: &Layout,
    title: &str, kind: &str, stat: &str, round: bool,
    cover: Option<&crate::render::cover::Cover>, _key: Option<u64>, grad: usize,
) {
    let x = l.content_left();
    let w = l.content_w();
    let hero = l.detail_hero();
    let hy = hero.top as f32;
    let hh = (hero.bottom - hero.top) as f32;

    // Banner：设计稿用 GRADS 渐变（歌手取第 i 组、专辑取第 i+2 组）+ 底部压暗
    let gi = if round { grad } else { grad.wrapping_add(2) };
    let (g1, g2) = crate::theme::COVER_GRADS[gi % crate::theme::COVER_GRADS.len()];
    let g0 = crate::theme::blend(g1, (0, 0, 0), 0.16);
    crate::render::gfx::fill_round_grad3(g, x, hy, w, hh, R_2XL, 110.0,
        crate::theme::ga(255, g0), crate::theme::ga(255, g1), crate::theme::ga(255, g2));
    fill_round_grad_v(g, x, hy, w, hh, R_2XL, ga(22, (255, 255, 255)), ga(0, (255, 255, 255)));
    // 底部压暗：设计稿 `linear-gradient(0deg,rgba(0,0,0,.55),rgba(0,0,0,.05))`。
    // 整块铺在 Banner 上做竖向渐变，不能只盖下半段——那会留一条硬横线。
    crate::render::gfx::fill_round_grad_v(g, x, hy, w, hh, R_2XL,
                                          ga(13, (0, 0, 0)), ga(140, (0, 0, 0)));

    // 封面（Banner 上用极淡暗线收边，不再是一圈厚黑边）
    let (cvx, cvy, cs) = l.detail_cover();
    if let Some(c) = cover {
        let ring = crate::theme::argb(36, 0, 0, 0);
        c.paint_on(g, cvx, cvy, cs, if round { cs * 0.5 } else { R_LG }, ring);
    } else if round {
        fill_round(g, cvx, cvy, cs, cs, cs * 0.5, crate::theme::g_cover_empty());
        let letter = title.chars().next().map(|c| c.to_string()).unwrap_or_default();
        let tw = text_w(hdc, &letter, F_AVATAR_DETAIL, W_BOLD) as f32;
        text_center_y(hdc, &letter, cvx + cs * 0.5 - tw * 0.5, cvy + cs * 0.5,
                      c_text2(), F_AVATAR_DETAIL, W_BOLD);
    } else {
        fill_round(g, cvx, cvy, cs, cs, R_LG, crate::theme::g_cover_empty());
    }

    let tx = l.detail_info_x();
    // 文字锚点由 layout 统一给出（贴着 Banner 底部堆叠，见 `detail_text_anchors`）
    let (kind_cy, title_top, stat_cy) = l.detail_text_anchors();
    let tw = (hero.right as f32 - tx - 26.0).max(120.0);
    // 设计稿 `.detail-info h1{font-size:clamp(22px,3.4vw,34px)}`
    let title_size = (l.w * 0.034).clamp(22.0, F_DETAIL as f32).round() as i32;
    let mid = crate::theme::grad_mid(g1, g2);
    label(hdc, kind, tx, kind_cy, 200.0, c_on_grad_soft_of(mid, 0.88), F_10, W_BOLD);
    label_top(hdc, title, tx, title_top, tw, c_on_grad(), title_size, W_BOLD);
    label(hdc, stat, tx, stat_cy, tw, c_on_grad_soft_of(mid, 0.88), F_SM, W_REG);
    let has_tracks = !s.order.is_empty();
    widgets::button_ex(g, hdc, l.detail_btn(0), widgets::ButtonKind::Light, "播放全部",
                    Some(Icon::Play), s.hover_btn == crate::ui::ids::PLAY_ALL,
                    s.pressed_btn == crate::ui::ids::PLAY_ALL, has_tracks);
    // 第二个动作：随机播放全部（把整组曲目洗牌进队列并切到随机模式）
    widgets::button_ex(g, hdc, l.detail_btn(1), widgets::ButtonKind::Ghost, "随机播放全部",
                    Some(Icon::Shuffle), s.hover_btn == crate::ui::ids::DETAIL_SHUFFLE,
                    s.pressed_btn == crate::ui::ids::DETAIL_SHUFFLE, has_tracks);
    // 第三个动作：整组加入歌单（与右键「加入歌单」同一套歌单选择弹层）
    widgets::button_ex(g, hdc, l.detail_btn(2), widgets::ButtonKind::Ghost, "整组加入歌单",
                    Some(Icon::Plus), s.hover_btn == crate::ui::ids::DETAIL_ADD_PL,
                    s.pressed_btn == crate::ui::ids::DETAIL_ADD_PL, has_tracks);

    // 曲目表（歌手详情「热门歌曲」/ 专辑详情「专辑曲目」）
    widgets::subhead(g, hdc, x, l.detail_section_cy(),
                     if round { "热门歌曲" } else { "专辑曲目" }, w);
    let table_top = l.detail_table_top();
    let list_top = l.detail_list_top();
    let view_h = l.detail_list_h();
    let (txc, ax, alx, right) = l.cols();
    draw_table_header_g(g, hdc, table_top, txc, ax, alx, right);
    let content = s.order.len() as f32 * list_row_h();
    let max_scroll = (content - view_h).max(0.0);
    let sc = s.scroll_list.clamp(0.0, max_scroll).round();
    draw_song_rows(g, hdc, s, l, list_top - sc, &s.order, list_row_h(), false, None,
                   list_top, view_h);
    scroll::bar(g, l, list_top, view_h, sc, max_scroll, content,
                s.scroll_fade, s.scroll_hover);
}
