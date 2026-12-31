//! 鼠标左键抬起：一次点击的完整语义（拖拽收尾 → 控件 → 行 → 多选/双击）。
//!
//! 这是全项目分支最多的一处，单独成文件是为了让「点一下会发生什么」能在一屏内读完。
//! 函数返回即表示这次点击已经处理完：需要重绘的地方在内部直接 `InvalidateRect`。
use std::cell::RefCell;
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use winapi::shared::windef::{HWND, POINT};
use winapi::um::winuser::{
    GetCursorPos, GetDoubleClickTime, GetFocus, GetKeyState, IsZoomed,
    PostMessageW, ReleaseCapture, ScreenToClient, SendMessageW, SetFocus, SetWindowPos,
    ShowWindow, HWND_TOP, SWP_NOACTIVATE, VK_CONTROL, VK_SHIFT, WM_CLOSE, WM_SETFONT,
};

use crate::app::{add_folder, now_ms, play_at, reload_library, rescan_library, step_track, toggle_play};
use crate::audio::Audio;
use crate::layout::{Layout, LYR_SLOT};
use crate::lyrics::lyric_index;
use crate::platform::set_dwm_border;
use crate::render::{logical_size, logical_xy};
use crate::render::gfx::font_for;
use crate::search_edit::{edit_set_text, edit_show, edit_text};
use crate::state::{State, View};
use crate::theme::{is_dark, set_dark};
use crate::tray;
use crate::ui::content::locate_current;
use crate::ui::{hit_test, ids};
use crate::{queue_row_is_double, EDIT_HWND, EDIT_SAVED, RENAME_ACTIVE, RENAME_DONE};

/// 左键抬起。`state` / `audio` 是共享句柄，`ch` 是画布、`wh` 是主窗口。
pub(crate) fn on_left_up(state: &Rc<RefCell<State>>, audio: &Arc<Audio>, ch: HWND, wh: HWND) {
let (cw, chh) = logical_size(ch);
let l = Layout::new(cw as f32, chh as f32);
let mut pt: POINT = unsafe { std::mem::zeroed() };
unsafe { GetCursorPos(&mut pt); ScreenToClient(ch, &mut pt); }
let (x, y) = logical_xy(pt.x, pt.y);
{
    // 音量 / 进度 / 沉浸页进度：松手提交，统一走滑块收尾
    if crate::event::slider::on_release(state, audio, ch, &l, x, y) {
        return;
    }
}
{
    // 滚动条拖拽松手：结束状态、复位指针形状
    let mut s = state.borrow_mut();
    if s.scroll_drag.take().is_some() {
        s.scroll_hover = false;
        drop(s);
        unsafe {
            ReleaseCapture();
            crate::window_proc::set_cursor_kind(0);
            crate::render::invalidate_logical(ch, ptr::null(), 0);
        }
        return;
    }
}
{
    // 队列拖拽松手：重排 + 清状态；原地松手等于单击，继续走下面的选中/双击逻辑
    let mut s = state.borrow_mut();
    if let Some(from) = s.queue_drag {
        let to = s.queue_drop;
        let moved = to != from && to != from + 1;
        s.queue_drag = None;
        s.queue_pressed = None;
        if moved {
            s.move_queue(from, to);
        }
        drop(s);
        unsafe {
            ReleaseCapture();
            crate::window_proc::set_cursor_kind(0);
            crate::render::invalidate_logical(ch, &l.queue_rect(), 0);
        }
        if moved {
            return;
        }                    }
}
{
    let mut s = state.borrow_mut();
    if s.pressed_btn != 0 || s.pressed_row.is_some()
        || s.queue_pressed.is_some() {
        s.pressed_btn = 0;
        s.pressed_row = None;
        s.queue_pressed = None;
        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    }
}
let mut s = state.borrow_mut();
let h = hit_test(&s, &l, x, y);
let mut redraw_main = false;
let mut redraw_bar = false;
let mut redraw_side = false;
let mut toggle_now = false;

// 右键菜单：命中在 hit_test 最前面，所以这里必须先于所有控件判断
if s.ctx.is_some() {
    let ti = s.ctx.map(|c| c.0);
    // 「加入歌单」菜单：新建歌单 / 点中某个歌单
    if s.ctx_kind == crate::state::CtxKind::AddToPlaylist {
        let tracks: Vec<usize> = match s.ctx_target {
            Some(t) => vec![t],
            None => s.order.clone(),
        };
        if h.btn == ids::CTX_NEW_PL {
            if tracks.is_empty() {
                s.notify("当前没有可加入的歌曲");
            } else {
                let (name, added) = s.new_playlist_with_tracks(&tracks);
                s.notify(format!("已新建《{name}》并加入 {added} 首"));
            }
        } else if h.btn == ids::CTX_PICK_PL {
            if let Some(pi) = h.ctx_pl {
                let n = s.cfg.playlists.len();
                if pi < n && !tracks.is_empty() {
                    let name = s.playlist_name(pi).to_string();
                    let added = s.add_tracks_to_playlist(pi, &tracks);
                    if added > 0 {
                        s.notify(format!("已加入《{name}》（{added} 首）"));
                    } else {
                        s.notify(format!("这些歌曲都已在《{name}》中"));
                    }
                }
            }
        }
        s.ctx = None;
        s.ctx_kind = Default::default();
        s.ctx_target = None;
        s.hover_ctx = None;
        drop(s);
        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
        return;
    }
    match h.btn {
        ids::CTX_PLAY => {
            s.ctx = None;
            s.ctx_kind = Default::default();
            s.ctx_target = None;
            s.hover_ctx = None;
            drop(s);
            if let Some(ti) = ti {
                play_at(state, audio, ti);
            }
            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
            return;
        }
        ids::CTX_NEXT => {
            if let Some(ti) = ti {
                s.insert_next(ti);
                s.notify("已加入下一首播放");
            }
        }
        ids::CTX_ADD_PL => {
            // 切到歌单选择弹层，目标为当前曲目（位置不变）
            s.ctx_kind = crate::state::CtxKind::AddToPlaylist;
            s.ctx_target = ti;
            s.hover_ctx = None;
            s.anim_pop_at = now_ms();
            drop(s);
            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
            return;
        }
        ids::CTX_COPY => {
            if let Some(ti) = ti {
                let info = s.tracks.get(ti).map(|t| {
                    format!("{} - {}", t.title,
                            if t.artist.is_empty() { "未知歌手" } else { t.artist.as_str() })
                }).unwrap_or_default();
                unsafe { crate::ui::ctx::copy_text(&info); }
                s.notify("已复制歌曲信息");
            }
        }
        ids::CTX_LOCATE => {
            s.clear_search();
            s.set_folder_filter(None);
            s.set_view(View::Library);
            if let Some(ti) = ti {
                s.selected = Some(ti);
                if let Some(row) = s.row_of_track(ti) {
                    let view_h = l.home_list_h();
                    let max = l.home_max_scroll(s.order.len());
                    let target = s.row_top(row) - view_h * 0.5 + l.row_h * 0.5;
                    s.jump_list(target, max);
                }
                s.notify("已在曲库中定位");
            }
        }
        _ => {}
    }
    s.ctx = None;
    s.ctx_kind = Default::default();
    s.ctx_target = None;
    s.hover_ctx = None;
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}

if h.btn == ids::SEARCH_CLEAR {
    s.clear_search();
    s.hover_btn = 0;
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::SEARCH_FIELD {
    // the field is a real control; give it the keyboard
    unsafe {
        let e = EDIT_HWND as HWND;
        if !e.is_null() {
            SetFocus(e);
        }
    }
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::PL_FILTER {
    unsafe {
        let e = crate::search_edit::PL_EDIT_HWND as HWND;
        if !e.is_null() {
            SetFocus(e);
        }
    }
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
// 搜索结果：点歌手 / 专辑卡片 → 清空搜索并进入对应详情页
if let Some(ai) = h.search_artist {
    s.clear_search();
    s.set_view(View::Artist(ai));
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if let Some(ai) = h.search_album {
    s.clear_search();
    s.set_view(View::Album(ai));
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
// any click elsewhere takes the keyboard back from the field
unsafe {
    let f = GetFocus();
    let on_edit = (EDIT_HWND != 0 && f == EDIT_HWND as HWND)
        || (crate::search_edit::PL_EDIT_HWND != 0 && f == crate::search_edit::PL_EDIT_HWND as HWND);
    if on_edit {
        SetFocus(wh);
        crate::render::invalidate_logical(ch, ptr::null(), 0);
    }
}

// 沉浸页：歌词显示模式菜单（右上图标开关菜单；选中项切换模式；点菜单外先收起）
if s.immersive && (s.lyric_menu || h.btn == ids::LYRIC_MODE) {
    let opt = if (ids::LYRIC_OPT_BASE..ids::LYRIC_OPT_BASE + 3).contains(&h.btn) {
        Some(h.btn - ids::LYRIC_OPT_BASE)
    } else {
        None
    };
    if let Some(d) = opt {
        s.cfg.lyrics_display = d;
        s.lyric_menu = false;
        s.cfg.save();
        let label = match d { 0 => "原文", 2 => "翻译", _ => "双语" };
        // 切到双语 / 翻译但当前歌词没有译文时明确提示，而不是看起来"没反应"
        let has_sub = s.lrc.iter().any(|l| l.sub.is_some());
        if d != 0 && !has_sub {
            s.osd(format!("歌词：{label}（当前歌词无翻译）"));
        } else {
            s.osd(format!("歌词：{label}"));
        }
    } else if h.btn == ids::LYRIC_MODE {
        s.lyric_menu = !s.lyric_menu;
        if s.lyric_menu {
            s.anim_pop_at = crate::anim::now_ms();
        }
    } else if h.btn != ids::LYRIC_MENU_INSIDE {
        // 点菜单外的任意位置：只收起菜单，不穿透触发底层控件
        s.lyric_menu = false;
    }
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}

// 沉浸页：点歌词行跳到该句（进度条拖动由滑块统一实现处理）
if s.immersive && h.btn == ids::IMM_LYRIC {
    let ms = h.row.and_then(|i| s.lrc.get(i)).map(|l| l.t);
    if let Some(ms) = ms {
        let idx = lyric_index(&s.lrc, ms);
        s.lrc_idx = idx;
        // 歌词列立即对齐到该句，而不是从上一次的位置慢慢滚过去
        s.lrc_y = -(idx.max(0) as f32) * LYR_SLOT;
        s.anim = false;
    }
    drop(s);
    if let Some(ms) = ms { audio.shared.seek(ms); }
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}

// 设置页右上关闭：回到打开设置前的视图
if h.btn == ids::SET_CLOSE {
    s.nav_back();
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::THEME {
    let dark = !is_dark();
    set_dark(dark);
    unsafe { set_dwm_border(wh); }
    s.cfg.dark = dark;
    // 深浅主题的混色比例不同（0.13 vs 0.20），背景渐变要跟着重算
    s.cfg.save();
    // the EDIT paints with its own brush; nudge it or it keeps
    // the previous theme's fill
    unsafe {
        let e = EDIT_HWND as HWND;
        if !e.is_null() {
            crate::render::invalidate_logical(e, ptr::null(), 1);
        }
    }
    // no mousemove follows a click, so clear it by hand: a lit
    // sun/moon button reads as "selected"
    s.hover_btn = 0;
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::BAR_ART {
    // 点底栏封面 = 进入沉浸页
    s.enter_immersive();
    // no mousemove follows a click: drop the lit state by hand
    s.hover_btn = 0;
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if (ids::CLOSE_ASK..=ids::CLOSE_QUIT).contains(&h.btn) {
    // 设置页「关闭窗口时」：0 询问 / 1 最小化到托盘 / 2 直接退出
    let want = match h.btn {
        ids::CLOSE_ASK => 0, ids::CLOSE_TRAY => 1, _ => 2 };
    if s.cfg.close_action != want {
        s.cfg.close_action = want;
        s.cfg.save();
    }
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::CONFIRM_PL_DELETE || h.btn == ids::CONFIRM_PL_CANCEL {
    let pi = s.pl_delete_ask.take();
    if h.btn == ids::CONFIRM_PL_DELETE {
        if let Some(pi) = pi {
            s.delete_playlist(pi);
            s.notify("歌单已删除（曲库歌曲不受影响）");
        }
    }
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if (ids::CONFIRM_TRAY..=ids::CONFIRM_OUTSIDE).contains(&h.btn) {
    // 关闭确认框：最小化到托盘 / 退出 / 勾选"记住" / 点外部取消
    match h.btn {
        ids::CONFIRM_TRAY => {
            if s.close_remember { s.cfg.close_action = 1; s.cfg.save(); }
            s.close_ask = false;
            drop(s);
            unsafe { PostMessageW(wh, tray::WM_HIDE_TRAY, 0, 0); }
        }
        ids::CONFIRM_QUIT => {
            if s.close_remember { s.cfg.close_action = 2; s.cfg.save(); }
            s.close_ask = false;
            drop(s);
            unsafe {
                tray::allow_quit();
                PostMessageW(wh, WM_CLOSE, 0, 0);
            }
        }
        ids::CONFIRM_OUTSIDE => {
            // 点卡片外 = 取消：弹窗必须永远能关掉
            s.close_ask = false;
            s.pl_delete_ask = None;
            drop(s);
            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
        }
        _ => {
            s.close_remember = !s.close_remember;
            drop(s);
            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
        }
    }
    return;
}
if h.btn == ids::SETTINGS_BTN {
    s.clear_search();
    s.queue_open = false;
    s.set_view(View::Settings);
    s.scroll_list = 0.0;
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::ALL_SONGS_BTN {
    s.clear_search();
    s.set_folder_filter(None);
    s.set_view(View::AllSongs);
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::HOME_ARTISTS {
    s.clear_search();
    s.set_folder_filter(None);
    s.set_view(View::Artists);
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
// ---- 新界面交互：顶栏返回 / 前进 / 设置分页 / 网格切换 / 卡片 -----------------
if h.btn == ids::NAV_BACK {
    s.nav_back();
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::NAV_FORWARD {
    s.nav_forward();
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if (ids::SET_PAGE_BASE..=ids::SET_PAGE_BASE + 5).contains(&h.btn) {
    let page = h.btn - ids::SET_PAGE_BASE;
    if s.settings_page != page {
        s.settings_page = page;
        // 设置分页切换：内容区上移 + 淡入过渡从此刻起算
        s.anim_page_at = crate::anim::now_ms();
    }
    s.scroll_list = 0.0;
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
for (id, artists, grid) in [
    (ids::ARTIST_GRID, true, true), (ids::ARTIST_LIST, true, false),
    (ids::ALBUM_GRID, false, true), (ids::ALBUM_LIST, false, false),
] {
    if h.btn == id {
        if artists { s.artist_grid = grid; } else { s.album_grid = grid; }
        s.scroll_list = 0.0;
        drop(s);
        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
        return;
    }
}
if h.btn == ids::PLAYLISTS_FOLD {
    s.cfg.playlists_open = !s.cfg.playlists_open;
    s.cfg.save();
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::PLAYLISTS_ALL || h.btn == ids::SIDEBAR_MORE {
    // 侧栏「全部歌单」入口与溢出行：进入歌单总览
    if !s.search_query.is_empty() { s.clear_search(); }
    s.set_view(View::Playlists);
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::QUEUE_SAVE {
    let list = s.queue_display().to_vec();
    let (name, added) = s.new_playlist_with_tracks(&list);
    s.notify(format!("已保存为《{name}》（{added} 首）"));
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::IMM_EXPAND {
    s.enter_immersive();
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
// 卡片角标：直接播放该歌手 / 专辑的全部曲目
// `ci` 已经是 artist_groups / albums 的真实下标（命中由 visible_*_order 给出）
if let Some(ci) = h.card_play {
    let first = match s.view {
        View::Artists => {
            s.set_view(View::Artist(ci));
            s.play_all()
        }
        View::Albums => {
            s.set_view(View::Album(ci));
            s.play_all()
        }
        _ => None,
    };
    drop(s);
    if let Some(ti) = first { play_at(state, audio, ti); }
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if let Some(ci) = h.card_idx {
    match s.view {
        View::Artists => { s.set_view(View::Artist(ci)); }
        View::Albums => { s.set_view(View::Album(ci)); }
        _ => {}
    }
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if let Some(pi) = h.pl_item {
    s.set_view(View::Playlist(pi));
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::IMM_BACK {
    // 沉浸页左上向下箭头：退出沉浸，回到进入前的页面
    s.immersive = false;
    s.lyric_menu = false;
    s.hover_btn = 0;
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
// 设置 - 外观：主题 / 强调色 / 密度
if h.btn == ids::SET_THEME_LIGHT || h.btn == ids::SET_THEME_DARK || h.btn == ids::SET_THEME_SYSTEM {
    let (dark, follow) = match h.btn {
        ids::SET_THEME_LIGHT => (false, false),
        ids::SET_THEME_DARK => (true, false),
        _ => (crate::platform::system_prefers_dark().unwrap_or(crate::theme::is_dark()), true),
    };
    s.cfg.theme_follow = follow;
    s.cfg.dark = dark;
    crate::theme::set_dark(dark);
    s.cfg.save();
    drop(s);
    unsafe {
        set_dwm_border(wh);
        let e = EDIT_HWND as HWND;
        if !e.is_null() { crate::render::invalidate_logical(e, ptr::null(), 1); }
        crate::render::invalidate_logical(ch, ptr::null(), 0);
    }
    return;
}
if (ids::SET_DENSITY_BASE..=ids::SET_DENSITY_BASE + 2).contains(&h.btn) {
    let d = h.btn - ids::SET_DENSITY_BASE;
    s.cfg.density = d;
    s.cfg.save();
    crate::layout::set_density(d);
    s.rebuild_rows();
    s.scroll_list = 0.0;
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if (ids::SET_ACCENT_BASE..=ids::SET_ACCENT_BASE + 4).contains(&h.btn) {
    let idx = h.btn - ids::SET_ACCENT_BASE;
    crate::theme::set_accent(idx);
    s.accent_idx = idx;
    s.cfg.accent = idx;
    s.cfg.save();
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if (ids::SET_OPT_BASE..=ids::SET_OPT_BASE + 2).contains(&h.btn)
    || matches!(h.btn, ids::SET_SHOW_COVERS | ids::SET_ROUNDED
        | ids::SET_RESUME_POS | ids::SET_AUTO_NEXT | ids::SET_REMEMBER_MODE
        | ids::SET_REMEMBER_VOL) {
    let mut border = false;
    match h.btn {
        ids::SET_OPT_BASE => s.cfg.auto_scan = !s.cfg.auto_scan,
        x if x == ids::SET_OPT_BASE + 1 => s.cfg.scan_recursive = !s.cfg.scan_recursive,
        x if x == ids::SET_OPT_BASE + 2 => s.cfg.scan_notify = !s.cfg.scan_notify,
        ids::SET_SHOW_COVERS => s.cfg.show_covers = !s.cfg.show_covers,
        ids::SET_ROUNDED => {
            s.cfg.window_rounded = !s.cfg.window_rounded;
            crate::platform::set_round_enabled(s.cfg.window_rounded);
            border = true;
        }
        ids::SET_RESUME_POS => s.cfg.resume_position = !s.cfg.resume_position,
        ids::SET_AUTO_NEXT => s.cfg.auto_next = !s.cfg.auto_next,
        ids::SET_REMEMBER_MODE => s.cfg.remember_mode = !s.cfg.remember_mode,
        ids::SET_REMEMBER_VOL => s.cfg.remember_volume = !s.cfg.remember_volume,
        _ => {}
    }
    s.cfg.save();
    drop(s);
    unsafe {
        if border { set_dwm_border(wh); }
        crate::render::invalidate_logical(ch, ptr::null(), 0);
    }
    return;
}
if (ids::SET_FADE_BASE..=ids::SET_FADE_BASE + 2).contains(&h.btn) {
    let fade = [0u32, 150, 300][(h.btn - ids::SET_FADE_BASE) as usize];
    s.cfg.fade_ms = fade;
    s.cfg.save();
    drop(s);
    audio.shared.set_fade_ms(fade);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if (ids::HOTKEY_BASE..ids::HOTKEY_BASE + crate::hotkeys::ACTION_COUNT as u8).contains(&h.btn) {
    let a = h.btn - ids::HOTKEY_BASE;
    s.hotkey_record = Some(a);
    s.osd(format!("录制快捷键：{}（按 Esc 取消）", crate::hotkeys::LABELS[a as usize]));
    drop(s);
    unsafe { SetFocus(ch); crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::HOTKEY_CLEAR {
    s.cfg.hotkeys.clear();
    s.cfg.save();
    drop(s);
    unsafe {
        crate::hotkeys::register_all(wh, &state.borrow().cfg);
        crate::render::invalidate_logical(ch, ptr::null(), 0);
    }
    state.borrow_mut().notify("已清空全部全局快捷键");
    return;
}
if (ids::SET_MODE_BASE..=ids::SET_MODE_BASE + 2).contains(&h.btn) {
    let mode = match h.btn - ids::SET_MODE_BASE {
        0 => crate::state::PlayMode::Loop,
        1 => crate::state::PlayMode::Single,
        _ => crate::state::PlayMode::Shuffle,
    };
    s.set_play_mode(mode);
    s.cfg.play_mode = s.play_mode.as_str().to_string();
    s.cfg.save_soon();
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if h.btn == ids::SET_AUDIO_DEVICE {
    let devices = crate::audio::list_output_devices();
    let next = {
        let cur = s.cfg.output_device.as_str();
        let idx = devices.iter().position(|d| d == cur).map(|i| i + 1).unwrap_or(0);
        if idx >= devices.len() { String::new() } else { devices[idx].clone() }
    };
    s.cfg.output_device = next.clone();
    s.cfg.save();
    drop(s);
    unsafe { crate::OUTPUT_REBUILD.store(true, Ordering::Relaxed); crate::render::invalidate_logical(ch, ptr::null(), 0); }
    state.borrow_mut().notify(if next.is_empty() { "输出设备：系统默认".to_string() } else { format!("输出设备：{next}") });
    return;
}
if (ids::SET_BUFFER_BASE..=ids::SET_BUFFER_BASE + 3).contains(&h.btn) {
    let sizes = [0u32, 256, 512, 1024];
    let sz = sizes[(h.btn - ids::SET_BUFFER_BASE) as usize];
    s.cfg.buffer_size = sz;
    s.cfg.save();
    drop(s);
    unsafe { crate::OUTPUT_REBUILD.store(true, Ordering::Relaxed); crate::render::invalidate_logical(ch, ptr::null(), 0); }
    state.borrow_mut().notify(if sz == 0 { "缓冲大小：默认".to_string() } else { format!("缓冲大小：{sz} 采样点") });
    return;
}
if h.btn == ids::SET_REPLAY {
    s.cfg.replay_gain = !s.cfg.replay_gain;
    s.cfg.save();
    let rg = if s.cfg.replay_gain {
        let db = s.current.and_then(|i| s.tracks.get(i)).map(|t| t.gain).unwrap_or(0.0);
        if db == 0.0 { 1.0 } else { 10f32.powf(db / 20.0).min(1.0) }
    } else {
        1.0
    };
    drop(s);
    audio.shared.set_rg(rg);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
// 详情页「加入歌单」：打开歌单选择弹层（新建歌单 / 选择已有歌单，整组加入）
if h.btn == ids::DETAIL_ADD_PL {
    let r = l.detail_btn(2);
    s.ctx = Some((0, r.left as f32, (r.bottom + 6) as f32));
    s.ctx_kind = crate::state::CtxKind::AddToPlaylist;
    s.ctx_target = None;
    s.hover_ctx = None;
    s.anim_pop_at = crate::anim::now_ms();
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
}
if (ids::WIN_MIN..=ids::WIN_CLOSE).contains(&h.btn) {
    let action = h.btn;
    let pref = s.cfg.close_action;
    // 关闭且还没记住选择 → 弹确认框
    if action == ids::WIN_CLOSE && pref == 0 {
        s.close_ask = true;
        s.close_remember = false;
        s.hover_btn = 0;
        s.anim_pop_at = crate::anim::now_ms();
        drop(s);
        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
        return;
    }
    // 最小化 = 隐藏到托盘（与主流播放器一致）；关闭按记住的选择走
    let hide = action == ids::WIN_MIN
        || (action == ids::WIN_CLOSE && pref == 1);
    s.hover_btn = 0;
    drop(s);
    unsafe {
        if action == ids::WIN_MAX {
            if IsZoomed(wh) != 0 { ShowWindow(wh, 9); }
            else { ShowWindow(wh, 3); }
            crate::render::invalidate_logical(ch, ptr::null(), 0);
        } else if hide {
            PostMessageW(wh, tray::WM_HIDE_TRAY, 0, 0);
        } else {
            tray::allow_quit();
            PostMessageW(wh, WM_CLOSE, 0, 0);
        }
    }
    return;
}

if h.btn == ids::ADD_FOLDER {
    drop(s);
    add_folder(state, wh, ch);
    return;
}
if h.btn == ids::RESCAN {
    // 扫描中这个键就是"取消"，扫完才恢复成"重新扫描"
    let scanning = s.scan_running();
    drop(s);
    if scanning {
        state.borrow_mut().cancel_scan();
        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    } else {
        rescan_library(state, ch);
    }
    return;
}
if let Some(i) = h.folder {
    if i < s.cfg.folders.len() {
        s.cfg.folders.remove(i);
        s.cfg.save();
    }
    drop(s);
    reload_library(state, audio, ch);
    return;
}
if h.btn == ids::FOLDERS_FOLD {
    s.cfg.folders_open = !s.cfg.folders_open;
    s.cfg.save();
    redraw_main = true;
    // the sidebar sits left of main_panel, so invalidating main
    // never repaints it - that is why folding seemed one-way
    redraw_side = true;
} else if let Some(fi) = h.nav_folder {
    let groups = s.folder_groups();
    if let Some((dir, _, _)) = groups.get(fi) {
        let dir = dir.clone();
        let next = if s.folder_filter.as_deref() == Some(dir.as_str()) {
            None // clicking the active folder clears the filter
        } else {
            Some(dir)
        };
        s.clear_search();
        s.set_folder_filter(next);
        s.set_view(View::Library);
    }
    redraw_main = true;
    redraw_side = true;
} else if (ids::SEL_NEXT..=ids::SEL_CANCEL).contains(&h.btn) {
    // 多选浮动条：下一首播放 / 加入队列 / 取消（收藏已移除）
    let tracks = s.sel_tracks();
    match h.btn {
        ids::SEL_NEXT => {
            // 倒序插入，最终顺序与列表一致（每一首都被插到 current 之后）
            for &t in tracks.iter().rev() { s.insert_next(t); }
        }
        ids::SEL_QUEUE => {
            s.queue_append_unique(&tracks);
        }
        _ => {}
    }
    s.sel_clear();
    redraw_main = true; redraw_side = true; redraw_bar = true;
} else if h.btn == ids::PLAY_ALL {
    // play-all for the visible list, in the mode shown on screen
    let first = s.play_all();
    drop(s);
    if let Some(ti) = first {
        play_at(state, audio, ti);
    }
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
} else if h.btn == ids::DETAIL_SHUFFLE {
    // 详情页「随机播放全部」：整组洗牌进队列并切到随机模式
    let first = s.shuffle_visible();
    drop(s);
    if let Some(ti) = first {
        play_at(state, audio, ti);
    }
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
} else if h.btn == ids::LOCATE {
    locate_current(&mut s, &l);
    redraw_main = true;
} else if h.nav == 4 {
    // 播放队列页
    s.queue_open = false;
    s.set_view(View::Queue);
    redraw_main = true; redraw_bar = true; redraw_side = true;
}
else if h.nav == 1 {
    // 首页
    s.clear_search();
    s.set_folder_filter(None);
    s.set_view(View::Library);
    redraw_main = true;
    redraw_side = true;
}
else if h.nav == 2 {
    s.clear_search(); s.set_view(View::Artists);
    redraw_main = true; redraw_side = true;
}
else if h.nav == 3 {
    s.clear_search(); s.set_view(View::Albums);
    redraw_main = true; redraw_side = true;
}
else if h.btn == ids::PL_SHUFFLE {
    if let View::Playlist(pi) = s.view {
        let first = s.shuffle_playlist(pi);
        drop(s);
        if let Some(ti) = first {
            play_at(state, audio, ti);
        } else {
            s = state.borrow_mut();
            s.notify("这个歌单还没有歌曲");
        }
        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
        return;
    }
}
else if (ids::PL_NEW..=ids::PL_BACK).contains(&h.btn) {
    // 歌单：40 新建 / 41 播放全部 / 42 添加歌曲 / 43 重命名
    //       44 删除歌单 / 45 完成添加 / 46 返回总览
    match h.btn {
        ids::PL_NEW => {
            let pi = s.new_playlist();
            s.set_view(View::Playlist(pi));
            s.scroll_list = 0.0;
        }
        ids::PL_PLAY_ALL => {
            let first = if let View::Playlist(pi) = s.view {
                s.play_playlist(pi)
            } else {
                s.play_all()
            };
            drop(s);
            if let Some(ti) = first {
                play_at(state, audio, ti);
            } else {
                s = state.borrow_mut();
                s.notify("这个歌单还没有歌曲");
            }
            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
            return;
        }
        ids::PL_ADD => {
            if let View::Playlist(pi) = s.view {
                s.set_view(View::PlaylistAdd(pi));
                s.scroll_list = 0.0;
            }
        }
        ids::PL_RENAME => {
            if let View::Playlist(pi) = s.view {
                let name = s.playlist_name(pi).to_string();
                s.renaming = Some(pi);
                unsafe {
                    let saved = edit_text();
                    *EDIT_SAVED.lock()
                        .unwrap_or_else(|e| e.into_inner()) = Some(saved);
                    let e = EDIT_HWND as HWND;
                    if !e.is_null() {
                        // 借用真的 EDIT：输入法 / 选区 / 粘贴全都现成
                        let b = l.pl_title_box();
                        SendMessageW(e, WM_SETFONT, font_for(18, 700), 1);
                        SetWindowPos(e, HWND_TOP, b.left, b.top + 4,
                                     (b.right - b.left).max(80), 28, SWP_NOACTIVATE);
                        edit_set_text(&name);
                        edit_show(true);
                        SetFocus(e);
                        SendMessageW(e, 0x00B1, 0, -1); // EM_SETSEL：全选
                        RENAME_DONE.store(0, Ordering::Relaxed);
                        RENAME_ACTIVE.store(true, Ordering::Relaxed);
                    }
                }
            }
        }
        ids::PL_DELETE => {
            if let Some(pi) = s.hover_pl {
                s.pl_delete_ask = Some(pi);
                s.hover_btn = 0;
                s.anim_pop_at = crate::anim::now_ms();
            }
            drop(s);
            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
            return;
        }
        ids::PL_DONE => {
            if let View::PlaylistAdd(pi) = s.view {
                s.set_view(View::Playlist(pi));
            }
        }
        ids::PL_BACK => {
            if matches!(s.view, View::Playlist(_) | View::PlaylistAdd(_)) {
                s.set_view(View::Playlists);
                s.scroll_list = 0.0;
            }
        }
        _ => {}
    }
    redraw_main = true;
    redraw_side = true;
}
else if h.btn == ids::PLAY {
    // 还没选中过曲目：播放当前列表的第一首，而不是无声地翻转播放态
    if s.current.is_none() {
        let first = s.order.first().copied().or_else(|| s.queue.first().copied());
        drop(s);
        if let Some(ti) = first {
            play_at(state, audio, ti);
            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
        }
        return;
    }
    // 与空格键共用同一套恢复/暂停语义，避免鼠标暂停漏记续播点。
    // `s` 仍被后续分支使用，因此在这里只记标志，统一在函数尾部释放后执行。
    toggle_now = true;
    redraw_bar = true;
} else if h.btn == ids::PREV || h.btn == ids::NEXT {
    let target = step_track(&mut s, h.btn == ids::NEXT);
    if let Some(t) = target {
        drop(s);
        play_at(state, audio, t);
        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
        return;
    }
} else if h.btn == ids::ALBUM_PLAY_ALL {
    if let View::Album(ai) = s.view {
        if let Some(&ti) = s.albums.get(ai).and_then(|a| a.tracks.first()) {
            drop(s);
            play_at(state, audio, ti);
            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
            return;
        }
    }
} else if h.btn == ids::QUEUE_POPUP {
    // 右下角列表按钮：打开 / 关闭播放队列弹窗
    s.queue_open = !s.queue_open;
    if s.queue_open {
        // 队列弹窗弹出的动画起点
        s.anim_pop_at = crate::anim::now_ms();
    }
    s.queue_scroll = 0.0;
    redraw_main = true; redraw_bar = true;
} else if h.btn == ids::QUEUE_CLEAR_POPUP || h.btn == ids::QUEUE_CLEAR_PAGE {
    // 清空队列：弹窗与独立页同一个动作
    s.queue_clear();
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
} else if let Some(qi) = h.queue_remove {
    // 行尾移除：正在播的那首不受影响，只是不再属于待播序列
    s.queue_remove(qi);
    drop(s);
    unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
    return;
} else if h.btn == ids::QUEUE_DISMISS || h.btn == ids::QUEUE_CLOSE {
    // 点弹窗外或点关闭：只收起弹窗
    s.queue_open = false;
    redraw_main = true; redraw_bar = true;
} else if h.btn == ids::PLAY_MODE {
    // 模式**单键**轮换三态：列表循环 → 单曲循环 → 随机 → 列表循环。
    // 旧版把随机与循环拆成两颗独立开关，挤在一起看不清，已合并。
    let next = s.play_mode.next();
    s.set_play_mode(next);
    s.cfg.play_mode = s.play_mode.as_str().to_string();
    s.cfg.save_soon();
    s.queue_scroll = 0.0;
    redraw_main = true; redraw_bar = true; redraw_side = true;
} else if h.btn == ids::VOL_BTN {
    // 喇叭键：静音 / 恢复，滑轨本身常驻可拖
    let v = if s.cfg.volume > 0.001 {
        s.vol_before_mute = s.cfg.volume;
        0.0
    } else {
        if s.vol_before_mute <= 0.001 { s.vol_before_mute = 0.5; }
        s.vol_before_mute
    };
    s.cfg.volume = v;
    s.cfg.save_soon();
    drop(s);
    audio.shared.set_volume(v);
    unsafe { crate::render::invalidate_logical(ch, &l.bar_panel(), 0); }
    return;
} else if let Some(qi) = h.queue_row {
    // 单击只选中高亮，双击才播放（和主列表一致）
    if queue_row_is_double(qi) {
        let list = s.queue_display();
        if let Some(&ti) = list.get(qi) {
            s.sync_shuffle_pos(ti);
            drop(s);
            play_at(state, audio, ti);
            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
            return;
        }
    } else {
        s.queue_selected = Some(qi);
        redraw_main = true;
    }
} else {
    if let Some(hi) = h.heart {
        // 歌单详情：行尾叉 = 移出；添加页：行尾 ＋/✓ = 加入 / 移出
        if let View::Playlist(pi) = s.view {
            if let Some(ti) = s.track_at_row(hi) {
                s.remove_from_playlist(pi, ti);
            }
            redraw_main = true;
        } else if let View::PlaylistAdd(pi) = s.view {
            if let Some(ti) = s.track_at_row(hi) {
                s.toggle_playlist(pi, ti);
            }
            redraw_main = true;
        }
    } else if let Some(ri) = h.row {
        // 歌单总览：点行进详情
        if s.view == View::Playlists {
            s.set_view(View::Playlist(ri));
            s.scroll_list = 0.0;
            redraw_main = true;
            redraw_side = true;
        } else if let View::PlaylistAdd(pi) = s.view {
            // 添加页：整行单击也能加 / 移出，不必非去点那个小图标
            if let Some(ti) = s.track_at_row(ri) {
                s.toggle_playlist(pi, ti);
            }
            redraw_main = true;
        } else {

        let target = if s.view == View::Queue {
            s.queue_display().get(ri).copied()
        } else if s.search_query.is_empty() {
            s.track_at_row(ri)
        } else {
            s.search_results().get(ri).copied()
        };
        if let Some(ti) = target {
            // Ctrl / Shift = 多选：只改选区，不改当前播放、不触发双击播放
            let ctrl = unsafe { GetKeyState(VK_CONTROL) } < 0;
            let shift = unsafe { GetKeyState(VK_SHIFT) } < 0;
            if ctrl || shift {
                if ctrl { s.sel_toggle(ti); } else { s.sel_range_to(ti); }
                s.last_click = None;
                drop(s);
                unsafe { crate::render::invalidate_logical(ch, &l.main_panel(), 0); }
                return;
            }
            s.sel_clear();
            let now = now_ms();
            let window = unsafe { GetDoubleClickTime() } as u64;
            let dbl = s.last_click
                .is_some_and(|(t, ms)| t == ti
                    && now.saturating_sub(ms) <= window);
            s.selected = Some(ti);
            if dbl {
                s.last_click = None;
                drop(s);
                play_at(state, audio, ti);
                unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
                return;
            }
            s.last_click = Some((ti, now));
            redraw_main = true;
        }
        }
    }
}
drop(s);
if toggle_now {
    toggle_play(state, audio);
}
unsafe {
    if redraw_main { crate::render::invalidate_logical(ch, &l.main_panel(), 0); }
    if redraw_bar { crate::render::invalidate_logical(ch, &l.bar_panel(), 0); }
    if redraw_side { crate::render::invalidate_logical(ch, &l.side_panel(), 0); }
}
}
