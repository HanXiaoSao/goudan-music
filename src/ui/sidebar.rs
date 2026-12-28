//! 侧栏：品牌 + 导航（首页/歌手/专辑/播放队列）+ 歌单列表（可折叠）+ 文件夹（可折叠）。
//!
//! 原型 v2：side 底、选中项 active 底 + accent 图标（无左侧竖条）、行高 36；
//! 歌单行 34、8px 粉彩圆点；折叠头「歌单」+ 右侧「＋」。
use winapi::ctypes::c_void;
use winapi::shared::windef::{HDC, RECT};
use crate::render::gfx::{draw_icon, fill_round, label, text_center_y, text_w};
use crate::layout::{rect, rect_hit, Layout};
use crate::state::{State, View};
use crate::theme::scale::*;
use crate::theme::{
    c_mute, c_text, c_text2, g_accent, g_line, g_mute, g_sel_bg, g_side, g_text,
};
use crate::ui::icons::Icon;
use crate::ui::ids;
use crate::ui::{widgets, Hit};

fn nav_active(s: &State, i: usize) -> bool {
    match i {
        0 => matches!(s.view, View::Library | View::AllSongs),
        1 => matches!(s.view, View::Artists | View::Artist(_)),
        2 => matches!(s.view, View::Albums | View::Album(_)),
        _ => s.view == View::Queue,
    }
}

/// 折叠分组（歌单 / 文件夹）在容量有限时的行分配：
/// 超出容量时最后一格让给「还有 N 个…」提示行，返回 `(实际行数, 溢出数量)`。
fn fold_slots(total: usize, cap: usize) -> (usize, usize) {
    if cap == 0 {
        (0, 0)
    } else if total > cap {
        (cap - 1, total - (cap - 1))
    } else {
        (total, 0)
    }
}

/// 组内一行：图标 / 圆点 + 文字 + 可选计数，右侧额外区域由调用方处理。
#[allow(clippy::too_many_arguments)]
unsafe fn side_row(
    g: *mut c_void, hdc: HDC, r: RECT, icon: Option<Icon>, dot: Option<(u8, u8, u8)>,
    title: &str, meta: &str, active: bool, hover: bool,
    fs: i32, icon_sz: f32, meta_fs: i32,
) {
    let (x, y) = (r.left as f32, r.top as f32);
    let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    if active {
        fill_round(g, x, y, w, h, R_MD, g_sel_bg());
    } else {
        let fill = widgets::hover_fill(hover);
        if fill != 0 { fill_round(g, x, y, w, h, R_MD, fill); }
    }
    let cy = y + h * 0.5;
    // 几何（原型 v2）：nav `padding:0 12;gap:12;icon 16` → 文字 x+40；
    // `.pl{padding:0 12;gap:10}`：圆点 8 → 文字 x+30，文件夹 icon 15 → 文字 x+37。
    let tx = if icon.is_some() {
        x + 12.0 + icon_sz + if fs >= F_MD { 12.0 } else { 10.0 }
    } else if dot.is_some() {
        x + 12.0 + 8.0 + 10.0
    } else {
        x + 12.0
    };
    if let Some(ic) = icon {
        draw_icon(g, hdc, ic, x + 12.0 + icon_sz * 0.5, cy, icon_sz,
                  if active { g_accent() } else { g_mute() });
    }
    if let Some((tr, tg, tb)) = dot {
        fill_round(g, x + 12.0, cy - 4.0, 8.0, 8.0, 4.0, crate::theme::argb(255, tr, tg, tb));
    }
    let avail = (x + w - tx - if meta.is_empty() { 10.0 } else { 52.0 }).max(20.0);
    label(hdc, title, tx, cy, avail,
          if active { c_text() } else { c_text2() },
          fs, if active { W_SEMI } else { W_REG });
    if !meta.is_empty() {
        let mw = text_w(hdc, meta, meta_fs, W_REG) as f32;
        text_center_y(hdc, meta, x + w - 12.0 - mw, cy, c_mute(), meta_fs, W_REG);
    }
}

/// 折叠头（`.fold-head`：26 高、padding 6px 10px、gap 6、10/600 t3；箭头 12、文字 +28）。
#[allow(clippy::too_many_arguments)]
unsafe fn fold_head(g: *mut c_void, hdc: HDC, r: RECT, open: bool, title: &str,
                    hot: bool, plus_hot: bool, has_plus: bool) {
    let (x, y) = (r.left as f32, r.top as f32);
    let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    if hot && !plus_hot {
        let fill = widgets::hover_fill(true);
        if fill != 0 { fill_round(g, x, y, w, h, R_SM, fill); }
    }
    let cy = y + h * 0.5;
    draw_icon(g, hdc, if open { Icon::ChevronDown } else { Icon::ChevronRight },
              x + 10.0 + 6.0, cy, 12.0, if hot { g_text() } else { g_mute() });
    label(hdc, title, x + 28.0, cy, 120.0, c_mute(), F_10, W_SEMI);
    if has_plus {
        let pr = rect(x + w - 10.0 - 22.0, y + (h - 22.0) * 0.5, 22.0, 22.0);
        if plus_hot {
            let fill = widgets::hover_fill(true);
            if fill != 0 {
                fill_round(g, pr.left as f32, pr.top as f32, 22.0, 22.0, R_SM, fill);
            }
        }
        draw_icon(g, hdc, Icon::Plus, (pr.left + pr.right) as f32 * 0.5,
                  (pr.top + pr.bottom) as f32 * 0.5, 12.0,
                  if plus_hot { g_text() } else { g_mute() });
    }
}

pub(crate) unsafe fn draw_sidebar(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    // 侧栏底 + 右缘 1px 分割线
    fill_round(g, l.side_x, l.side_y, l.side_w, l.side_h, 0.0, g_side());
    fill_round(g, l.side_x + l.side_w - 1.0, l.side_y, 1.0, l.side_h, 0.0, g_line());

    // 品牌：渐变方形 Logo 34 r10 + 名称 15/700 + 副标题 10/t3（原型 v2 无彩色投影）
    let b = l.side_brand();
    let (bx, by) = (b.left as f32, b.top as f32);
    crate::render::gfx::fill_round_grad(g, bx, by, 34.0, 34.0, R_MENU,
        crate::theme::g_accent(), crate::theme::g_accent2());
    draw_icon(g, hdc, Icon::Disc, bx + 17.0, by + 17.0, 18.0,
              crate::theme::g_on_accent());
    text_center_y(hdc, "狗蛋音乐", bx + 45.0, by + 11.0, c_text(), F_LG + 1, W_BOLD);
    text_center_y(hdc, "GOUDANMUSIC", bx + 45.0, by + 26.0, c_mute(), F_10, W_REG);

    // 分组标签：`padding:0 12;margin:14px 0 6px`
    label(hdc, "发现", l.side_x + 26.0, l.side_y + 99.0, 80.0, c_mute(), F_10, W_SEMI);

    // 主导航 4 项（36 高）
    let icons_arr = [Icon::Home, Icon::Person, Icon::Disc, Icon::Playlist];
    let names = ["首页", "歌手", "专辑", "播放队列"];
    for i in 0..4 {
        let r = l.nav_rect(i);
        let meta = if i == 3 { format!("{}", s.queue_display().len()) } else { String::new() };
        side_row(g, hdc, r, Some(icons_arr[i]), None, names[i], &meta,
                 nav_active(s, i), s.hover_nav == i as u8 + 1,
                 F_MD, 16.0, F_XS);
    }

    // 歌单折叠头（「歌单」+ 右侧「＋」新建）
    let ph = l.playlist_head_rect();
    let ph_hot = s.hover_btn == ids::PLAYLISTS_FOLD || s.hover_btn == ids::PLAYLISTS_ALL;
    let plus_hot = s.hover_btn == ids::PL_NEW;
    fold_head(g, hdc, ph, s.cfg.playlists_open, "歌单", ph_hot, plus_hot, true);

    if s.cfg.playlists_open {
        let cap = l.playlist_rows_capacity();
        let total = s.cfg.playlists.len();
        let (shown, more) = fold_slots(total, cap);
        if total == 0 {
            label(hdc, "还没有歌单", ph.left as f32 + 30.0, ph.bottom as f32 + 18.0, 150.0,
                  c_mute(), F_XS, W_REG);
        }
        for i in 0..shown {
            let r = l.playlist_row(i);
            let hover = s.hover_side_pl == Some(i);
            let pl = &s.cfg.playlists[i];
            let cnt = pl.tracks.len().to_string();
            let active = matches!(s.view, View::Playlist(pi) | View::PlaylistAdd(pi) if pi == i);
            side_row(g, hdc, r, None, Some(crate::theme::playlist_tone(pl.tone)),
                     &pl.name, &cnt, active, hover, F_SM, 8.0, F_10);
        }
        if more > 0 {
            let r = l.playlist_row(shown);
            let (x0, y0) = (r.left as f32, r.top as f32);
            let (w0, h0) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
            let hot = s.hover_btn == ids::SIDEBAR_MORE;
            let fill = widgets::hover_fill(hot);
            if fill != 0 { fill_round(g, x0, y0, w0, h0, R_MD, fill); }
            label(hdc, &format!("还有 {more} 个歌单…"), x0 + 30.0, y0 + h0 * 0.5,
                  w0 - 40.0, c_mute(), F_XS, W_REG);
        }
    }

    // 文件夹折叠头
    let fh = l.folder_head_rect_at(s.cfg.playlists_open, s.cfg.playlists.len());
    let fh_hot = s.hover_btn == ids::FOLDERS_FOLD;
    fold_head(g, hdc, fh, s.cfg.folders_open, "文件夹", fh_hot, false, false);

    if s.cfg.folders_open {
        let cap = l.folder_rows_capacity_at(fh);
        let total = s.folder_groups().len();
        let (shown, more) = fold_slots(total, cap);
        for (i, (dir, name, tracks)) in s.folder_groups().iter().take(shown).enumerate() {
            let r = l.folder_row_at(fh, i);
            let active = s.folder_filter.as_deref() == Some(dir.as_str());
            let hover = s.hover_nav_folder == Some(i);
            let count = tracks.len().to_string();
            side_row(g, hdc, r, Some(Icon::Folder), None, name, &count, active, hover,
                     F_SM, 15.0, F_10);
        }
        if more > 0 {
            let r = l.folder_row_at(fh, shown);
            label(hdc, &format!("还有 {more} 个文件夹…"), r.left as f32 + 37.0,
                  (r.top + r.bottom) as f32 * 0.5, (r.right - r.left - 49) as f32,
                  c_mute(), F_XS, W_REG);
        }
    }
}

pub(crate) fn hit(s: &State, l: &Layout, x: f32, y: f32, h: &mut Hit) {
    for i in 0..4 {
        if rect_hit(&l.nav_rect(i), x, y) { h.nav = i as u8 + 1; }
    }
    let ph = l.playlist_head_rect();
    if rect_hit(&ph, x, y) {
        let rel = x - ph.left as f32;
        let w = (ph.right - ph.left) as f32;
        if rel >= w - 34.0 {
            h.btn = ids::PL_NEW;
        } else if rel < 24.0 {
            h.btn = ids::PLAYLISTS_FOLD;
        } else {
            h.btn = ids::PLAYLISTS_ALL;
        }
    }
    if s.cfg.playlists_open {
        let (shown, more) = fold_slots(s.cfg.playlists.len(), l.playlist_rows_capacity());
        for i in 0..shown {
            if rect_hit(&l.playlist_row(i), x, y) { h.pl_item = Some(i); }
        }
        if more > 0 && rect_hit(&l.playlist_row(shown), x, y) { h.btn = ids::SIDEBAR_MORE; }
    }
    let fh = l.folder_head_rect_at(s.cfg.playlists_open, s.cfg.playlists.len());
    if rect_hit(&fh, x, y) { h.btn = ids::FOLDERS_FOLD; }
    if s.cfg.folders_open {
        let (shown, _) = fold_slots(s.folder_groups().len(), l.folder_rows_capacity_at(fh));
        for i in 0..shown {
            if rect_hit(&l.folder_row_at(fh, i), x, y) { h.nav_folder = Some(i); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fold_slots;

    #[test]
    fn fold_slots_reserve_last_row_for_overflow_hint() {
        assert_eq!(fold_slots(0, 6), (0, 0));
        assert_eq!(fold_slots(5, 6), (5, 0));
        assert_eq!(fold_slots(6, 6), (6, 0));
        assert_eq!(fold_slots(7, 6), (5, 2));
        assert_eq!(fold_slots(10, 6), (5, 5));
        assert_eq!(fold_slots(3, 0), (0, 0));
    }
}
