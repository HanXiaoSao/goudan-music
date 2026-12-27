//! 控制层：扫描/重扫/选目录、播放与上一首下一首、队列辅助。
use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use winapi::ctypes::c_void;
use winapi::shared::windef::{HWND, RECT};
use winapi::um::libloaderapi::{GetProcAddress, LoadLibraryW};
use winapi::um::winuser::{GetWindowRect, InvalidateRect};
use crate::config;
use crate::audio::Audio;
use crate::lyrics::load_lrc;
use crate::state::{PlayMode, State, View, rebuild_albums};

// 目录遍历搬到 `scan.rs`（纯逻辑、可在后台线程跑），这里不再重复一份。

/// 启动后台扫描：后台线程枚举 + 解析，UI 线程每帧 `State::poll_scan` 收结果。
/// 已经在扫时忽略重复触发（重扫键 / 拖入 / 启动可能同时发生）。
pub(crate) fn begin_scan(state: &Rc<RefCell<State>>, paths: &[String]) {
    begin_scan_with_cache(state, paths, None);
}

pub(crate) fn begin_scan_with_cache(state: &Rc<RefCell<State>>, paths: &[String],
    seed: Option<crate::scan_cache::CacheMap>) {
    if paths.is_empty() {
        return;
    }
    let mut s = state.borrow_mut();
    if s.scan.is_some() {
        // 已经在扫：排队，等本轮结束后 apply_scan 自动补跑（不能丢这次请求）
        s.queue_scan(paths);
        return;
    }
    let known: Vec<String> = s
        .alive
        .iter()
        .zip(s.tracks.iter())
        .filter(|(a, _)| **a)
        .map(|(_, t)| t.path.clone())
        .collect();
    let (progress, rx) = crate::scan::spawn_opts_with_cache(
        paths.to_vec(), known, s.cfg.scan_recursive, seed);
    s.scan = Some(crate::state::ScanJob { rx, progress });
    crate::log::info(&format!("启动后台扫描：{} 个目录/文件", paths.len()));
}

/// 同步扫描：只给命令行启动用（必须在 `play_at(start_index)` 之前把曲库备好）。
pub(crate) fn scan_now(state: &Rc<RefCell<State>>, audio: &Audio, paths: &[String]) {
    if paths.is_empty() {
        return;
    }
    let (known, recursive): (Vec<String>, bool) = {
        let s = state.borrow();
        (s.tracks.iter().map(|t| t.path.clone()).collect(), s.cfg.scan_recursive)
    };
    let progress = std::sync::Arc::new(crate::scan::Progress::default());
    let out = crate::scan::run_opts(paths, &known, &progress, recursive);
    let mut s = state.borrow_mut();
    apply_scan(&mut s, audio, out);
}

/// 把扫描结果合进曲库。**必须在 UI 线程、持有 `&mut State` 时调用**；
/// 这一阶段只有内存操作，不做任何磁盘 IO，所以不会卡界面。
pub(crate) fn apply_scan(s: &mut State, audio: &Audio, out: crate::scan::Outcome) {
    let mut changed = false;

    if !out.added.is_empty() {
        // 只登记活槽位：死槽位的 path 已清空，混进来会让空字符串成为键
        let mut by: HashMap<String, usize> = s
            .tracks
            .iter()
            .enumerate()
            .filter(|(i, _)| s.is_alive(*i))
            .map(|(i, t)| (t.path.clone(), i))
            .collect();
        for t in out.added {
            // 扫描期间可能已经被别的路径加进来了
            if by.contains_key(&t.path) {
                continue;
            }
            by.insert(t.path.clone(), s.tracks.len());
            s.push_track(t);
            changed = true;
        }
    }

    for t in out.updated {
        if let Some(i) = s.tracks.iter().position(|x| x.path == t.path) {
            s.tracks[i] = t;
            changed = true;
        }
    }

    if !out.removed.is_empty() {
        let lost = s.kill_tracks_by_path(&out.removed);
        changed = true;
        if lost {
            // 正在播的歌被删了：停掉，别出现"界面没当前曲、声音还在放"
            audio.shared.playing.store(false, Ordering::Relaxed);
            audio.shared.gen.fetch_add(1, Ordering::Relaxed);
            audio.shared.reset_for_track();
        }
    }

    if changed {
        rebuild_albums(s);
        s.refresh_order();
    }
    // 只做一次启动恢复：托盘隐藏时 persist_queue 写下的快照只是退出备份，
    // 后续扫描完成不能再拿它覆盖用户刚改过的实时队列。
            if s.restore_queue_pending {
                if !s.cfg.queue.is_empty() { s.restore_queue(); }
                s.restore_queue_pending = false;
            }

    // 本轮扫描期间被排队的新请求（加文件夹 / 拖入）：立刻补跑一轮
    if let Some(paths) = s.pending_scan.take() {
        let known: Vec<String> = s
            .alive
            .iter()
            .zip(s.tracks.iter())
            .filter(|(a, _)| **a)
            .map(|(_, t)| t.path.clone())
            .collect();
        let (progress, rx) = crate::scan::spawn_opts(paths, known, s.cfg.scan_recursive);
        s.scan = Some(crate::state::ScanJob { rx, progress });
    }
}

/// 开屏先用 `scan.bin` 把曲库秒填出来（纯读一个文件，不遍历目录），
/// 后台扫描随后校准增删改。这样既不白等，也不会先看到空库闪一下。
pub(crate) fn load_cached_tracks(state: &Rc<RefCell<State>>) -> Option<crate::scan_cache::CacheMap> {
    let cache = crate::scan_cache::load();
    if cache.is_empty() {
        return None;
    }
    let mut s = state.borrow_mut();
    if !s.tracks.is_empty() {
        return None;
    }
    // 从借用的缓存构造曲目，再把同一份缓存交给扫描线程，避免启动扫两次盘。
    let mut tracks: Vec<crate::flac::Track> =
        cache.iter().map(|(p, e)| e.to_track(p)).collect();
    tracks.sort_by(|a, b| a.path.cmp(&b.path));
    s.alive = vec![true; tracks.len()];
    s.tracks = tracks;
    rebuild_albums(&mut s);
    s.refresh_order();
    drop(s);
    Some(cache)
}

// ---------------------------------------------------------------------------
// Folder picker
//
// winapi 0.3 ships no SHBrowseForFolderW binding, so the two shell entry points
// are resolved at runtime. No new crate, no COM apartment to initialise: the
// plain dialog (BIF_EDITBOX, not BIF_NEWDIALOGSTYLE) needs neither.
// ---------------------------------------------------------------------------
#[repr(C)]
pub(crate) struct BrowseInfoW {
    pub(crate) hwnd_owner: HWND,
    pub(crate) pidl_root: *mut c_void,
    pub(crate) psz_display_name: *mut u16,
    pub(crate) lpsz_title: *const u16,
    pub(crate) ul_flags: u32,
    pub(crate) lpfn: *mut c_void,
    pub(crate) l_param: isize,
    pub(crate) i_image: i32,
}

pub(crate) const BIF_RETURNONLYFSDIRS: u32 = 0x0000_0001;

pub(crate) const BIF_EDITBOX: u32 = 0x0000_0010;

pub(crate) fn wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

pub(crate) unsafe fn pick_folder(owner: HWND) -> Option<String> {
    let shell = LoadLibraryW(wide("shell32.dll").as_ptr());
    if shell.is_null() {
        return None;
    }
    let p_browse = GetProcAddress(shell, c"SHBrowseForFolderW".as_ptr());
    let p_path = GetProcAddress(shell, c"SHGetPathFromIDListW".as_ptr());
    if p_browse.is_null() || p_path.is_null() {
        return None;
    }
    let browse: unsafe extern "system" fn(*mut BrowseInfoW) -> *mut c_void =
        std::mem::transmute(p_browse);
    let get_path: unsafe extern "system" fn(*mut c_void, *mut u16) -> i32 =
        std::mem::transmute(p_path);

    let title = wide("选择一个音乐文件夹");
    let mut display = [0u16; 260];
    let mut bi = BrowseInfoW {
        hwnd_owner: owner,
        pidl_root: ptr::null_mut(),
        psz_display_name: display.as_mut_ptr(),
        lpsz_title: title.as_ptr(),
        ul_flags: BIF_RETURNONLYFSDIRS | BIF_EDITBOX,
        lpfn: ptr::null_mut(),
        l_param: 0,
        i_image: 0,
    };
    let pidl = browse(&mut bi);
    if pidl.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let ok = get_path(pidl, buf.as_mut_ptr());

    // the PIDL belongs to the shell task allocator
    let ole = LoadLibraryW(wide("ole32.dll").as_ptr());
    if !ole.is_null() {
        let p_free = GetProcAddress(ole, c"CoTaskMemFree".as_ptr());
        if !p_free.is_null() {
            let free: unsafe extern "system" fn(*mut c_void) = std::mem::transmute(p_free);
            free(pidl);
        }
    }

    if ok == 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
    if len == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len]))
}

/// Pick a folder, remember it, scan it, and show the result. `owner` is only
/// the dialog parent; repaints must go to the canvas, which covers the client.
pub(crate) fn add_folder(state: &Rc<RefCell<State>>, owner: HWND, canvas: HWND) {
    let Some(dir) = (unsafe { pick_folder(owner) }) else { return };
    {
        let mut s = state.borrow_mut();
        if !s.cfg.folders.iter().any(|x| x.eq_ignore_ascii_case(&dir)) {
            s.cfg.folders.push(dir.clone());
            if !s.cfg.save() {
                crate::log::error("配置保存失败，已保留旧配置");
                s.notify("配置保存失败，已保留旧配置（歌单/队列未受影响）");
            }
        }
    }
    // 扫描放后台：大目录不会再卡住窗口
    begin_scan(state, &[dir]);
    unsafe { InvalidateRect(canvas, ptr::null(), 0); }
}

/// 重扫：新增 / 修改 / 删除都同步（后台执行，进度显示在标题条）。
pub(crate) fn rescan_library(state: &Rc<RefCell<State>>, canvas: HWND) {
    let folders = state.borrow().cfg.folders.clone();
    if folders.is_empty() {
        return;
    }
    begin_scan(state, &folders);
    unsafe { InvalidateRect(canvas, ptr::null(), 0); }
}

/// Drop the whole index and rebuild it from the configured folders. Album
/// indices are the key of the cover cache, so everything has to go together.
pub(crate) fn reload_library(state: &Rc<RefCell<State>>, audio: &Audio, canvas: HWND) {
    audio.shared.playing.store(false, Ordering::Relaxed);
    audio.shared.gen.fetch_add(1, Ordering::Relaxed);
    audio.shared.reset_for_track();
    {
        let mut s = state.borrow_mut();
        // 丢弃旧扫描及排队请求：旧任务稍后返回的结果不能把刚清空的曲库重新灌回来。
        if let Some(job) = s.scan.take() { job.progress.cancel(); }
        s.pending_scan = None;
        crate::scan::ACTIVE.store(false, Ordering::Relaxed);
        s.restore_queue_pending = false;
        s.dispose_all();
        s.tracks.clear();
        s.alive.clear();
        s.albums.clear();
        s.current = None;
        s.queue.clear();
        s.sel.clear();
        s.selected = None;
        s.ctx = None;
        s.order.clear();
        s.album_order.clear();
        s.shuffle.clear();
        s.shuffle_pos = 0;
        s.cache.failed.clear();
        s.lrc.clear();
        s.lrc_idx = -1;
        s.scroll_list = 0.0;
        s.hover_folder = None;
        s.hover_row = None;
        s.cache.cover_gen += 1; // in-flight decodes belong to the old index space
        // an album page would point at an album that no longer exists
        if matches!(s.view, View::Album(_) | View::Artist(_)) {
            s.view = View::Library;
        }
        s.refresh_order();
    }
    let folders = state.borrow().cfg.folders.clone();
    if !folders.is_empty() {
        begin_scan(state, &folders);
    }
    unsafe { InvalidateRect(canvas, ptr::null(), 0); }
}

pub(crate) fn play_at(state: &Rc<RefCell<State>>, audio: &Audio, idx: usize) {
    let mut s = state.borrow_mut();
    if !s.is_alive(idx) { return; }
    // 按曲目续播：切走前把上一首的当前进度记进路径表；下一首只有换了曲目才取续播点
    let old_current = s.current;
    let live = audio.shared.elapsed_ms();
    if let Some(old) = old_current {
        if old != idx {
            if let Some(t) = s.tracks.get(old) {
                let (path, dur) = (t.path.clone(), t.duration);
                let ms = s.shown_elapsed_ms(live);
                s.remember_position(&path, ms, dur);
            }
        }
    }
    let saved_ms = if s.cfg.resume_position && old_current != Some(idx) {
        s.tracks.get(idx)
            .map(|t| s.saved_position(&t.path, t.duration))
            .unwrap_or(0)
    } else {
        0
    };
    // 队列只跟着「从哪个列表开始播放」走：点到的歌已经在队列里（自动续播、
    // 上一首/下一首、在队列页点行）就不动它；点的是队列外的歌，才按当前列表重建。
    // 以前用 queue_key != context_key 判断，导致切视图后下一首自动播放就把队列
    // 换成了新视图的整库（搜索 32 首 → 点全部歌曲 → 队列变 241 首）。
    if !s.queue.contains(&idx) {
        s.play_all();
    }
    s.current = Some(idx);
    s.sync_shuffle_pos(idx);
    let path = s.tracks[idx].path.clone();
    // 播放计数与最近播放：只改内存，落盘交给退出时已有的 `cfg.save()`。
    s.note_play(idx);
    {
        let path = s.tracks[idx].path.clone();
        s.cfg.recent.retain(|p| p != &path);
        s.cfg.recent.insert(0, path);
        s.cfg.recent.truncate(100);
        s.refresh_play_stats();
    }
    // 真正开播了：恢复位置作废，界面改看音频时钟；上一次的设备错误提示也一笔勾销
    s.resume_ms = 0;
    s.notice = None;
    // 托盘悬浮提示跟着当前曲目走（切歌即更新，不必等用户hover）
    let tip = {
        let t = &s.tracks[idx];
        if t.artist.is_empty() { t.title.clone() }
        else { format!("{} - {}", t.artist, t.title) }
    };
    s.lrc = load_lrc(&path);
    s.lrc_idx = -1;
    // 把当前行滚进视口：用真实视口高度 + 分组行位置，不再按假窗口 1280×800 猜
    s.ensure_visible(idx);
    // ReplayGain：开着就按标签衰减到统一响度。上限 1.0 —— 只衰减不放大，
    // 任何标签值都不会让样本越界削波。
    let rg = if s.cfg.replay_gain {
        let db = s.tracks.get(idx).map(|t| t.gain).unwrap_or(0.0);
        if db == 0.0 { 1.0 } else { 10f32.powf(db / 20.0).min(1.0) }
    } else {
        1.0
    };
    drop(s);
    // 先递增 gen（让旧曲目的解码立刻退出），再清时钟/缓冲，避免新曲目从旧进度开始。
    // gen 要跟 path 一起投递：解码线程若自己读 shared.gen，快速连切时会拿到更新的值，
    // 把中间那首当成当前曲目完整播完。
    let gen = audio.shared.gen.fetch_add(1, Ordering::Relaxed) + 1;
    audio.shared.reset_for_track();
    audio.shared.set_rg(rg);
    audio.shared.playing.store(true, Ordering::Relaxed);
    let _ = audio.tx.send(crate::audio::DecodeTask { gen, path, start_ms: saved_ms });
    unsafe { crate::tray::set_tip(crate::l_hwnd(), &tip); }
    }

/// 是否从保存位置起播：必须已暂停、开关打开、有当前位置且进度非零。
fn resume_target(playing: bool, enabled: bool, resume_ms: u64, current: Option<usize>)
    -> Option<(usize, u64)> {
    if playing || !enabled || resume_ms == 0 { return None; }
    current.map(|ti| (ti, resume_ms))
}

/// 播放 / 暂停。若刚从配置恢复、音频线程还没加载过曲目，先按**恢复位置**起播，
/// 否则只翻转 `playing`（普通暂停 / 继续）。
/// 调用方必须不持有 `State` 借用。
pub(crate) fn toggle_play(state: &Rc<RefCell<State>>, audio: &Audio) {
    let playing = audio.shared.playing.load(Ordering::Relaxed);
    if !playing {
        let (resume, cur, resume_enabled) = {
            let s = state.borrow();
            (s.resume_ms, s.current, s.cfg.resume_position)
        };
        if let Some((ti, ms)) = resume_target(playing, resume_enabled, resume, cur) {
            play_at(state, audio, ti);
            audio.shared.seek(ms);
            return;
        }
    } else {
        // 暂停时记住当前曲目的播放进度（按曲目续播）
        let live = audio.shared.elapsed_ms();
        let mut s = state.borrow_mut();
        if let Some(t) = s.current.and_then(|i| s.tracks.get(i)) {
            let (path, dur) = (t.path.clone(), t.duration);
            let ms = s.shown_elapsed_ms(live);
            s.remember_position(&path, ms, dur);
            s.cfg.save();
        }
    }
    audio.shared.playing.store(!playing, Ordering::Relaxed);
}

pub(crate) fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// next / previous track: the shuffled queue when shuffle is on, otherwise the
/// visible rows in order - never the whole library behind a folder filter.
pub(crate) fn step_track(s: &mut State, forward: bool) -> Option<usize> {
    // 单曲循环：上一首/下一首都重播当前曲
    if s.play_mode == PlayMode::Single {
        return s.current;
    }
    if let Some(i) = s.shuffle_step(forward) {
        return Some(i);
    }
    // 有显式队列快照就按它走：点过「播放全部」之后，下一首不该因为
    // 搜索被清空或视图切换而跳回别的列表
    let list = if s.queue.is_empty() { s.visible_tracks() } else { s.queue.clone() };
    let n = list.len();
    if n == 0 {
        return None;
    }
    let pos = s.current.and_then(|c| list.iter().position(|&x| x == c));
    let next = match pos {
        Some(p) => {
            let i = if forward { p + 1 } else { p + n - 1 };
            // 三种模式都是回环：列表循环到尾部回到第一首继续播
            i % n
        }
        None => 0,
    };
    Some(list[next])
}

pub(crate) unsafe fn window_box(h: HWND) -> Option<config::WindowBox> {
    let mut r: RECT = std::mem::zeroed();
    if GetWindowRect(h, &mut r) == 0 {
        return None;
    }
    // 配置统一存逻辑像素（96 DPI 基准），高分屏还原时再乘以当前缩放
    let sc = crate::platform::ui_scale();
    Some(config::WindowBox {
        x: (r.left as f32 / sc).round() as i32,
        y: (r.top as f32 / sc).round() as i32,
        w: ((r.right - r.left) as f32 / sc).round() as i32,
        h: ((r.bottom - r.top) as f32 / sc).round() as i32,
    })
}

/// 影响可见封面集合的输入签名。计时进度刷新、Toast 变化等不包含在内。
pub(crate) fn want_signature(s: &State, l: &crate::layout::Layout) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.cache.cover_gen.hash(&mut h);
    s.cache.queue_rev.hash(&mut h);
    s.current.hash(&mut h);
    (s.scroll_list.round() as i32).hash(&mut h);
    (s.queue_scroll.round() as i32).hash(&mut h);
    s.queue_open.hash(&mut h);
    s.cfg.show_covers.hash(&mut h);
    s.grid_filter.hash(&mut h);
    s.artist_grid.hash(&mut h);
    s.album_grid.hash(&mut h);
    s.search_query.hash(&mut h);
    s.folder_filter.hash(&mut h);
    s.order.len().hash(&mut h);
    (l.w.to_bits(), l.h.to_bits()).hash(&mut h);
    let view = match s.view {
        View::Library => 0usize, View::AllSongs => 1, View::Artists => 2,
        View::Albums => 3, View::Artist(i) => 10 + i, View::Album(i) => 100 + i,
        View::Playlists => 4, View::Playlist(i) => 1000 + i,
        View::PlaylistAdd(i) => 2000 + i, View::Queue => 5, View::Settings => 6,
    };
    view.hash(&mut h);
    h.finish()
}

/// 可见行窗口：返回 `(first, end)`，`end` 含底部半行与余量。
fn list_window(len: usize, scroll: f32, row_h: f32, view_h: f32) -> (usize, usize) {
    if len == 0 || row_h <= 0.0 {
        return (0, 0);
    }
    let first = (scroll.max(0.0) / row_h).floor() as usize;
    let count = (view_h.max(0.0) / row_h) as usize + 2;
    (first.min(len), (first + count).min(len))
}

/// 收集当前屏幕需要的 256px 封面：当前播放与详情主图、当前可见列表与网格行，
/// 再在容量允许时预取前后几行。总张数上限 24（18 张屏幕可见 + 当前曲 + 预取余量），
/// 最坏约 6.3MB，实测常态与峰值均 < 20MB。
pub(crate) fn want_set(s: &State, l: &crate::layout::Layout, want: &mut Vec<u64>) {
    const COVER_CAP: usize = 24;
    want.clear();
    if !s.cfg.show_covers {
        return;
    }
    let mut add = |key: Option<u64>| {
        if let Some(k) = key {
            if want.len() < COVER_CAP && !want.contains(&k) {
                want.push(k);
            }
        }
    };
    let track_key = |ti: usize| -> Option<u64> { s.cover_key_for_track(ti) };

    // 1) 底栏 / 沉浸页 / 首页 Hero 共用当前曲目封面；详情页主封面
    add(s.current.and_then(track_key));
    match s.view {
        View::Album(ai) => add(s.album_key_of_idx(ai)),
        View::Artist(ai) => add(s.artist_cover_key(ai)),
        _ => {}
    }

    // 2) 当前页面的可见封面（优先级高于队列小窗与预取）
    if !s.search_query.trim().is_empty() {
        let sl = l.search_layout(s.search_artist_hits.len(),
                                 s.search_album_hits.len(), s.search_hits.len());
        let view_bottom = l.main_y + l.main_h;
        for (i, &ai) in s.search_artists().iter().take(sl.artist_cols).enumerate() {
            let r = sl.artist_card(l, i);
            let y = r.top as f32 - s.scroll_list;
            let h = (r.bottom - r.top) as f32;
            if y + h >= l.main_y && y <= view_bottom {
                add(s.artist_cover_key(ai));
            }
        }
        for (i, &ai) in s.search_albums().iter().take(sl.album_cols).enumerate() {
            let r = sl.album_card(l, i);
            let y = r.top as f32 - s.scroll_list;
            let h = (r.bottom - r.top) as f32;
            if y + h >= l.main_y && y <= view_bottom {
                add(s.album_key_of_idx(ai));
            }
        }
        let list = s.search_results();
        let vh = (view_bottom - 12.0 - sl.list_top).max(0.0);
        let (first, end) = list_window(list.len(), s.scroll_list, crate::layout::list_row_h(), vh);
        for &ti in &list[first..end] {
            add(track_key(ti));
        }
        // 前后预取：滚轮滚一次时封面已经在路上了
        for &ti in list.iter().skip(end).take(4) {
            add(track_key(ti));
        }
        let back = first.saturating_sub(2);
        for &ti in list.iter().skip(back).take(first - back) {
            add(track_key(ti));
        }
    } else {
        match s.view {
            View::Library => {
                let (first, end) = list_window(s.order.len(), s.scroll_list,
                                               crate::layout::list_row_h(), l.home_list_h());
                for &ti in &s.order[first..end] {
                    add(track_key(ti));
                }
                for &ti in s.order.iter().skip(end).take(6) {
                    add(track_key(ti));
                }
                let back = first.saturating_sub(4);
                for &ti in s.order.iter().skip(back).take(first - back) {
                    add(track_key(ti));
                }
            }
            View::AllSongs | View::Playlist(_) | View::PlaylistAdd(_) => {
                let (first, end) = list_window(s.order.len(), s.scroll_list,
                                               crate::layout::list_row_h(), l.list_view_h(s.view));
                for &ti in &s.order[first..end] {
                    add(track_key(ti));
                }
                for &ti in s.order.iter().skip(end).take(4) {
                    add(track_key(ti));
                }
                let back = first.saturating_sub(2);
                for &ti in s.order.iter().skip(back).take(first - back) {
                    add(track_key(ti));
                }
            }
            View::Artist(_) | View::Album(_) => {
                let (first, end) = list_window(s.order.len(), s.scroll_list,
                                               crate::layout::list_row_h(), l.detail_list_h());
                for &ti in &s.order[first..end] {
                    add(track_key(ti));
                }
                for &ti in s.order.iter().skip(end).take(4) {
                    add(track_key(ti));
                }
                let back = first.saturating_sub(2);
                for &ti in s.order.iter().skip(back).take(first - back) {
                    add(track_key(ti));
                }
            }
            View::Queue => {
                let list = s.queue_display();
                let (first, end) = list_window(list.len(), s.scroll_list,
                                               crate::layout::queue_row_h(), l.list_view_h(View::Queue));
                for &ti in &list[first..end] {
                    add(track_key(ti));
                }
                for &ti in list.iter().skip(end).take(4) {
                    add(track_key(ti));
                }
                let back = first.saturating_sub(2);
                for &ti in list.iter().skip(back).take(first - back) {
                    add(track_key(ti));
                }
            }
            View::Albums => {
                let order = s.visible_album_order();
                if s.album_grid {
                    let cols = l.grid_cols(150.0).max(1);
                    let cell_h = l.grid_cell_h(cols, false);
                    let step = cell_h + 20.0;
                    let scroll = s.scroll_list;
                    let first_row = (scroll / step).floor().max(0.0) as usize;
                    let last_row = ((scroll + l.grid_view_h()) / step).ceil().max(0.0) as usize;
                    let start = (first_row * cols).min(order.len());
                    let end = ((last_row + 1) * cols).min(order.len());
                    for &ai in &order[start..end] {
                        add(s.album_key_of_idx(ai));
                    }
                    // 预取下一行与上一行
                    let next_end = (end + cols).min(order.len());
                    for &ai in order.iter().take(next_end).skip(end) {
                        add(s.album_key_of_idx(ai));
                    }
                    let prev_start = first_row.saturating_sub(1) * cols;
                    for &ai in order.iter().take(start).skip(prev_start) {
                        add(s.album_key_of_idx(ai));
                    }
                } else {
                    let rh = crate::layout::card_row_h();
                    let (first, end) = list_window(order.len(), s.scroll_list, rh, l.grid_view_h());
                    for &ai in &order[first..end] {
                        add(s.album_key_of_idx(ai));
                    }
                    for &ai in order.iter().skip(end).take(4) {
                        add(s.album_key_of_idx(ai));
                    }
                    let back = first.saturating_sub(2);
                    for &ai in order.iter().skip(back).take(first - back) {
                        add(s.album_key_of_idx(ai));
                    }
                }
            }
            View::Artists => {
                let order = s.visible_artist_order();
                if s.artist_grid {
                    let cols = l.grid_cols(130.0).max(1);
                    let cell_h = l.grid_cell_h(cols, true);
                    let step = cell_h + 20.0;
                    let scroll = s.scroll_list;
                    let first_row = (scroll / step).floor().max(0.0) as usize;
                    let last_row = ((scroll + l.grid_view_h()) / step).ceil().max(0.0) as usize;
                    let start = (first_row * cols).min(order.len());
                    let end = ((last_row + 1) * cols).min(order.len());
                    for &ai in &order[start..end] {
                        add(s.artist_cover_key(ai));
                    }
                    let next_end = (end + cols).min(order.len());
                    for &ai in order.iter().take(next_end).skip(end) {
                        add(s.artist_cover_key(ai));
                    }
                    let prev_start = first_row.saturating_sub(1) * cols;
                    for &ai in order.iter().take(start).skip(prev_start) {
                        add(s.artist_cover_key(ai));
                    }
                } else {
                    let rh = crate::layout::card_row_h();
                    let (first, end) = list_window(order.len(), s.scroll_list, rh, l.grid_view_h());
                    for &ai in &order[first..end] {
                        add(s.artist_cover_key(ai));
                    }
                    for &ai in order.iter().skip(end).take(4) {
                        add(s.artist_cover_key(ai));
                    }
                    let back = first.saturating_sub(2);
                    for &ai in order.iter().skip(back).take(first - back) {
                        add(s.artist_cover_key(ai));
                    }
                }
            }
            _ => {}
        }
    }

    // 3) 右下角队列小窗里的可见行（在容量剩余时补充）
    if s.queue_open {
        let list = s.queue_display();
        let (first, end) = list_window(list.len(), s.queue_scroll,
                                       l.queue_row_h(), l.queue_list_h());
        for &ti in &list[first..end] {
            add(track_key(ti));
        }
    }
}

// 扫描相关的单测在 `scan.rs`（纯逻辑模块），这里只做动作编排。

#[cfg(test)]
mod tests {
    use super::{list_window, resume_target};

    #[test]
    fn resume_only_when_paused_enabled_and_positioned() {
        assert_eq!(resume_target(false, true, 500, Some(3)), Some((3, 500)));
        assert_eq!(resume_target(true, true, 500, Some(3)), None);
        assert_eq!(resume_target(false, false, 500, Some(3)), None);
        assert_eq!(resume_target(false, true, 0, Some(3)), None);
        assert_eq!(resume_target(false, true, 500, None), None);
    }

    /// 可见行窗口：空表安全、含底部半行余量、滚动越界时钳到末尾。
    #[test]
    fn cover_window_covers_visible_rows_with_headroom() {
        assert_eq!(list_window(0, 0.0, 54.0, 600.0), (0, 0));
        assert_eq!(list_window(100, 0.0, 54.0, 540.0), (0, 12));
        assert_eq!(list_window(30, 270.0, 54.0, 540.0), (5, 17));
        assert_eq!(list_window(30, 99999.0, 54.0, 540.0), (30, 30));
        assert_eq!(list_window(100, 10.0, 0.0, 600.0), (0, 0));
    }
}
