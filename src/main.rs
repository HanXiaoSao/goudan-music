//! 入口：GDI+ 启动、窗口与 WNDPROC、搜索框子控件、事件循环。
//! 绘制委托给 `render` / `ui`，业务委托给 `app`，状态在 `state`。
pub(crate) mod anim;
pub(crate) mod app;
pub(crate) mod audio;
pub(crate) mod audio_ring;
mod config;
pub(crate) mod event;
pub(crate) mod hotkeys;
pub(crate) mod log;
pub(crate) mod mem;
pub(crate) mod flac;
pub(crate) mod layout;
pub(crate) mod lyrics;
pub(crate) mod pinyin;
pub(crate) mod pinyin_search;
pub(crate) mod platform;
mod search_edit;
mod window_proc;
use crate::window_proc::{canvas_proc, frame_proc};
use crate::search_edit::{create_search_edit, create_playlist_edit, edit_pending_take, edit_place, edit_set_text, edit_show,
    pl_edit_pending_take, pl_edit_place, pl_edit_show};
pub(crate) mod render;
pub(crate) mod scan;
pub(crate) mod scan_cache;
/// 滑块轨道几何与命中（音量 / 底栏进度 / 沉浸页进度）
pub(crate) mod slider;
pub(crate) mod state;
pub(crate) mod theme;
pub(crate) mod ticker;
pub(crate) mod tray;
pub(crate) mod ui;
use native_windows_gui as nwg;
use std::cell::RefCell;

use std::collections::HashSet;
use std::path::Path;
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;
use winapi::shared::windef::{HWND, POINT, RECT};
use winapi::um::processthreadsapi::{GetCurrentThread, SetThreadPriority};
use winapi::um::winbase::THREAD_PRIORITY_ABOVE_NORMAL;

use winapi::um::winuser::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN};
use winapi::um::shellapi::DragAcceptFiles;
use winapi::um::winuser::ShowWindow;
use winapi::um::wingdi::{BitBlt, SRCCOPY};
use winapi::um::winuser::{GetCursorPos, GetSystemMetrics, PostMessageW, IsIconic, IsZoomed, ScreenToClient, SetClassLongPtrW, SetWindowLongPtrW, GetWindowLongPtrW, SetWindowPos, GCLP_HBRBACKGROUND, GWLP_WNDPROC, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOZORDER, SWP_NOMOVE, SWP_NOSIZE, WS_EX_ACCEPTFILES, SetTimer, KillTimer, WS_CLIPSIBLINGS, WS_CLIPCHILDREN, GetDoubleClickTime, SW_MAXIMIZE, SW_MINIMIZE, WM_CLOSE, WS_CAPTION, WS_THICKFRAME, WS_SYSMENU, WS_MINIMIZEBOX, WS_MAXIMIZEBOX, GWL_STYLE, GWL_EXSTYLE, WS_EX_CLIENTEDGE, WS_EX_STATICEDGE, WS_EX_WINDOWEDGE, WS_EX_DLGMODALFRAME};

// ---------------------------------------------------------------------------
// Frameless window plumbing
//
// Keep the captioned thick frame (WS_CAPTION | WS_THICKFRAME) on purpose: DWM
// only draws the native drop shadow / rounded frame for a window that still
// owns a caption frame. `frame_proc`'s WM_NCCALCSIZE gives the client the whole
// window rect, so the caption itself is never visible; WM_NCACTIVATE and
// WM_NCPAINT are passed through to DefWindowProc so DWM keeps updating the
// frame and its shadow on activation changes.
// ---------------------------------------------------------------------------
use crate::app::{begin_scan, load_cached_tracks, now_ms, play_at, scan_now, step_track, want_set, window_box};
use crate::audio::start_audio;
use crate::render::cover::{CoverDone, CoverJob, WantedKeys, cover_worker};
use crate::render::gfx::{GdiplusShutdown, GdiplusStartup, GpStartupInput};
use crate::layout::Layout;
use crate::lyrics::lyric_index;
use crate::render::{BackBuffer, client_size, logical_size, logical_xy, paint_all, paint_panels};
use crate::state::{PlayMode, State, View};
use crate::theme::{set_accent, set_dark};
use crate::ui::immersive::ImmBg;
use crate::ui::hit_test;
use crate::platform::{disable_power_throttling, enable_dpi_awareness, install_panic_hook, install_window_icon, set_dwm_border};

static mut VOL_LAST_MS: u64 = 0;

/// Toast / OSD 到期定时器：窗口过程置位，绘制线程消费并清掉提示。
pub(crate) static TOAST_FIRE: AtomicBool = AtomicBool::new(false);
pub(crate) const TOAST_TIMER: usize = 12;
pub(crate) const CONFIG_TIMER: usize = 13;
/// 设置页切换输出设备/缓冲大小后请求重建输出流
pub(crate) static OUTPUT_REBUILD: AtomicBool = AtomicBool::new(false);
/// 封面线程已送回结果；ticker 见到才失效主面板，不再每 30ms 空刷。
pub(crate) static COVER_READY: AtomicBool = AtomicBool::new(false);
/// 系统主题发生变化（WM_SETTINGCHANGE）
pub(crate) static THEME_CHANGED: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// 上一次画出的悬浮提示外框；下次位置/内容变化时先擦这里再画新处。
    /// 用 `Cell` 避免 `static mut` 的别名风险，界面线程单线程访问。
    static TIP_LAST: std::cell::Cell<Option<RECT>> = const { std::cell::Cell::new(None) };
}

fn same_rect(a: Option<RECT>, b: Option<RECT>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.left == b.left && a.top == b.top
            && a.right == b.right && a.bottom == b.bottom,
        _ => false,
    }
}

/// 重算当前提示外框并失效新旧两处；无提示时只擦旧处。
pub(crate) unsafe fn refresh_tip(ch: HWND, s: &crate::state::State, l: &Layout) {
    let next = crate::ui::tip::dirty_rect(s, l);
    TIP_LAST.with(|cell| {
        let prev = cell.get();
        if !same_rect(prev, next) {
            if let Some(r) = prev { crate::render::invalidate_logical(ch, &r, 0); }
            if let Some(r) = next { crate::render::invalidate_logical(ch, &r, 0); }
            cell.set(next);
        }
    });
}

static mut OLD_FRAME_PROC: usize = 0;

pub(crate) static mut MAIN_HWND: usize = 0;

static mut CANVAS_HWND: usize = 0;

/// 右键点击的客户区坐标，由 `canvas_proc` 写、paint 消费（和 EDIT_PENDING 同一套路：
/// 原始 wndproc 里不能借 State，只能先记下来）。
static RIGHT_CLICK: Mutex<Option<(i32, i32)>> = Mutex::new(None);
/// 弹窗队列行的双击判定：(槽位, 时间戳)，和主列表一样用系统双击时间
static QUEUE_LAST_CLICK: Mutex<Option<(usize, u64)>> = Mutex::new(None);


// 搜索框 / 改名的共享状态住在 `search_edit`，这里重导出让 `crate::EDIT_HWND`
// 这类旧路径继续有效（window_proc / click 都按 crate 根引用）。
pub(crate) use crate::search_edit::{
    EDIT_HWND, EDIT_PRESSED, EDIT_SAVED, EN_CHANGE_CODE,
    HOVER_LEAVE, RENAME_ACTIVE, RENAME_DONE, RENAME_TEXT, SEARCH_FIRE, SEARCH_TIMER,
};

pub(crate) fn l_hwnd() -> HWND { unsafe { MAIN_HWND as HWND } }

static mut OLD_CANVAS_PROC: usize = 0;

const RESIZE_BAND: i32 = 6;









/// 弹窗队列行：返回 true 表示这一击构成双击（同一行、系统双击时间内）
pub(crate) fn queue_row_is_double(slot: usize) -> bool {
    let now = now_ms();
    let window = unsafe { GetDoubleClickTime() } as u64;
    let mut g = QUEUE_LAST_CLICK.lock().unwrap_or_else(|e| e.into_inner());
    let dbl = (*g).is_some_and(|(s, ms)| s == slot && now.saturating_sub(ms) <= window);
    *g = if dbl { None } else { Some((slot, now)) };
    dbl
}








/// Hook both window procs, keep the captioned thick frame for DWM shadow, and
/// make WM_NCCALCSIZE hand the entire window rect to the client.
unsafe fn make_frameless(wh: HWND, canvas: HWND) {
    // Hooks go on FIRST. The FRAMECHANGED below has to be answered by
    // frame_proc; if it runs while the default proc is still installed the
    // client keeps the inset of the old caption frame, and Windows paints that
    // 8 px band in the system border colour - the white strip on top and sides.
    OLD_FRAME_PROC = SetWindowLongPtrW(wh, GWLP_WNDPROC, frame_proc as *const () as isize) as usize;
    OLD_CANVAS_PROC = SetWindowLongPtrW(canvas, GWLP_WNDPROC, canvas_proc as *const () as isize) as usize;

    // Keep WS_CAPTION on purpose: DWM derives the native drop shadow and the
    // Win11 rounded silhouette from the caption/thick frame styles. Removing
    // WS_CAPTION (the previous implementation) left the window with no DWM
    // shadow at all. WM_NCCALCSIZE still hides the caption completely.
    let style = GetWindowLongPtrW(wh, GWL_STYLE);
    let keep = (WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU) as isize;
    SetWindowLongPtrW(wh, GWL_STYLE, (style | keep) | WS_CLIPCHILDREN as isize);
    // the search field is a real child control: the canvas must leave its
    // rectangle alone
    SetWindowLongPtrW(canvas, GWL_STYLE,
        GetWindowLongPtrW(canvas, GWL_STYLE) | WS_CLIPSIBLINGS as isize);
    // any *edge* style left over draws a 1 px system-coloured rim inside the
    // window rect, which is exactly the white line we are getting rid of
    let ex = GetWindowLongPtrW(wh, GWL_EXSTYLE);
    let edges = (WS_EX_CLIENTEDGE | WS_EX_STATICEDGE | WS_EX_WINDOWEDGE | WS_EX_DLGMODALFRAME) as isize;
    SetWindowLongPtrW(wh, GWL_EXSTYLE, ex & !edges);

    // drop the class background brush: with it, Windows erases the window white
    // before anything is drawn
    SetClassLongPtrW(wh, GCLP_HBRBACKGROUND, 0);

    SetWindowPos(wh, ptr::null_mut(), 0, 0, 0, 0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | 0x0020 /*FRAMECHANGED*/);

    set_dwm_border(wh);
}

fn main() {
    install_panic_hook();
    unsafe { enable_dpi_awareness(); crate::platform::init_ui_scale(); }
    let input = GpStartupInput { version: 1, debug_event_callback: ptr::null_mut(),
        suppress_background_thread: 0, suppress_external_codecs: 0 };
    let mut token = 0usize;
    assert_eq!(unsafe { GdiplusStartup(&mut token, &input, ptr::null_mut()) }, 0);

    // settings first: theme and volume have to be right before the first paint
    let mut cfg = config::Config::load();
    crate::layout::set_density(cfg.density);
    crate::platform::set_round_enabled(cfg.window_rounded);
    if cfg.theme_follow {
        if let Some(d) = crate::platform::system_prefers_dark() { cfg.dark = d; }
    }
    if !cfg.remember_volume {
        cfg.volume = 0.8;
    }
    let effective_mode = if cfg.remember_mode { cfg.play_mode.as_str() } else { "loop" };
    log::info(&format!("启动狗蛋音乐：主题={} 密度={} 自动扫描={}",
        if cfg.dark { "深色" } else { "浅色" }, cfg.density, cfg.auto_scan));
    // 配色方案先落到位：主题一改，标题条 / 侧栏 / 底栏立刻是新配色
    set_dark(cfg.dark);
    set_accent(cfg.accent);
    let start_box = cfg.window;
    let start_max = cfg.maximized;

    // 后台播放不许被系统降频（Win11 EcoQoS）；Win10 上是空操作
    unsafe { disable_power_throttling(); }

    // `audio_out` 持有 cpal Stream：drop 即停止输出，所以必须活到 main 结束。
    // 它同时负责设备丢失后的重建（拔耳机 / 驱动重置）。
    // 解码线程提到 AboveNormal：磁盘抖动时也能及时把环填满（平台调用留在 main）。
    let (audio_core, audio_out) = start_audio(|| unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL as i32);
    }, cfg.buffer_size);
    let audio = Arc::new(audio_core);
    audio.shared.set_volume(cfg.volume);
    audio.shared.set_fade_ms(cfg.fade_ms);

    // cover decoding lives on its own thread: a 1500px JPEG is 10-30 ms and the
    // grid would stutter while scrolling if that ran on the UI thread
    let (job_tx, job_rx) = channel::<CoverJob>();
    let (done_tx, done_rx) = channel::<CoverDone>();
    let wanted: WantedKeys = Arc::new(Mutex::new(HashSet::new()));
    let wanted_t = wanted.clone();
    thread::spawn(move || cover_worker(job_rx, done_tx, wanted_t));

    let state = Rc::new(RefCell::new(State {
        tracks: Vec::new(), alive: Vec::new(), albums: Vec::new(), folders: Vec::new(), current: None,
        view: View::Library, order: Vec::new(),
        artist_groups: Vec::new(), artist_grid: true, album_grid: true, hover_card: None,
        hist_back: Vec::new(), hist_fwd: Vec::new(),
        accent_idx: cfg.accent, device_rate: 0, device_ch: 0, playing: false,
        rows: Vec::new(), row_y: Vec::new(), row_ord: Vec::new(), rows_h: 0.0,
        hover_folder: None, hover_nav_folder: None,
        album_order: Vec::new(),
        scroll_list: 0.0,
        scroll_fade: 0.0, scroll_hold: 0, scroll_hover: false, scroll_drag: None, hover_prog: false,
        tip_x: 0.0, tip_y: 0.0,
        hover_row: None, hover_nav: 0, hover_btn: 0,
        hover_search_artist: None, hover_search_album: None,
        hover_pl: None, hover_side_pl: None, renaming: None,
        ctx: None, ctx_kind: Default::default(), ctx_target: None, hover_ctx: None,
        queue: Vec::new(), shuffle: Vec::new(), shuffle_pos: 0,
        play_mode: PlayMode::from_str(effective_mode),
        folder_filter: None,
        search_input: String::new(), search_query: String::new(), search_terms: Vec::new(), search_hits: Vec::new(),
        search_artist_hits: Vec::new(), search_album_hits: Vec::new(),
        selected: None, last_click: None,
        close_ask: false, close_remember: false, resume_ms: 0,
        sel: std::collections::BTreeSet::new(), sel_anchor: None,
        drag_slider: None, vol_before_mute: cfg.volume, pressed_btn: 0, pressed_row: None,
        prog_prev: None, prog_hold_until: 0, list_view_h: 0.0, list_top_offset: 0.0,
        cfg,
        // 缓存组：可重建、不落盘（`Caches::default` 全零，`cover_gen/seq` 这里给 1）
        cache: crate::state::Caches { cover_gen: 1, seq: 1, ..Default::default() },
        lrc: Vec::new(), lrc_idx: -1, pl_filter: String::new(),
        pl_delete_ask: None, hotkey_record: None, lyric_menu: false, grid_filter: 0,
        toast: None, toast_at: 0, toast_ms: 0,
        lrc_prev: -1, lrc_seen: -1, lrc_anim_at: 0, hover_at: 0, hover_scope: 0,
        immersive: false, lrc_y: 0.0, anim: false,
        queue_open: false, queue_scroll: 0.0,
        queue_hover: None, queue_pressed: None, queue_selected: None,
        queue_drag: None, queue_drop: 0,
        scan: None, pending_scan: None, restore_queue_pending: true, notice: None, settings_page: 0,
        anim_page_at: 0, anim_pop_at: 0,
        press_scale: 1.0, press_from: 1.0, press_at: 0, press_target: 1.0,
    }));
    // Usage: goudan-music.exe <folder-or-flac> [start_index]
    let mut paths: Vec<String> = Vec::new();
    let mut start_index = 0usize;
    for a in std::env::args().skip(1) {
        if let Ok(i) = a.parse::<usize>() { start_index = i; } else { paths.push(a); }
    }

    nwg::init().expect("nwg init");
    let ui_sc = crate::platform::ui_scale();
    let mut window = nwg::Window::default();
    nwg::Window::builder()
        .size(((1200.0 * ui_sc) as i32, (800.0 * ui_sc) as i32))
        .title("狗蛋音乐 — GoudanMusic")
        .flags(nwg::WindowFlags::MAIN_WINDOW | nwg::WindowFlags::VISIBLE)
        .ex_flags(WS_EX_ACCEPTFILES)
        .build(&mut window).expect("window failed");

    let mut canvas = nwg::ExternCanvas::default();
    nwg::ExternCanvas::builder().parent(Some(&window)).build(&mut canvas).expect("canvas failed");

    let wh = window.handle.hwnd().unwrap();
    let ch = canvas.handle.hwnd().unwrap();
    unsafe {
        make_frameless(wh, ch);
        MAIN_HWND = wh as usize;
        CANVAS_HWND = ch as usize;
        install_window_icon(wh);
        crate::hotkeys::register_all(wh, &state.borrow().cfg);
    }
    unsafe { DragAcceptFiles(wh, 1); }
    // 托盘 + 全局媒体键。Notice 的发送端存在 thread_local 里，窗口过程用它唤醒事件循环。
    let mut tray_notice = nwg::Notice::default();
    if nwg::Notice::builder().parent(&window).build(&mut tray_notice).is_ok() {
        tray::set_notice(tray_notice.sender());
    }
    // 托盘建不起来时点 × 会正常退出（而不是藏起来找不到）
    let tray_ok = unsafe { tray::init(wh) };
    if !tray_ok {
        // 只提示、不阻止使用：关闭时降级为最小化到任务栏
        state.borrow_mut().notify("系统托盘不可用（权限不匹配），关闭将最小化到任务栏");
    }
    let (w, h) = client_size(wh);
    let (lw, lh) = logical_size(wh);
    unsafe {
        SetWindowPos(ch, ptr::null_mut(), 0, 0, w as i32, h as i32,
            SWP_NOZORDER | SWP_NOACTIVATE);
        create_search_edit(wh);
        create_playlist_edit(wh);
        edit_place(&Layout::new(lw as f32, lh as f32));
    }

    let pending = Arc::new(AtomicUsize::new(0));
    let anim = Arc::new(AtomicBool::new(false));
    let anim_scope = Arc::new(AtomicU8::new(0xFF));
    // 节拍器（ticker.rs）：动画 16ms、等封面 30ms、扫描 120ms、播放 100ms，
    // 其余情况**无限期等待**，由事件循环的 wake() 唤醒。隐藏 / 最小化时一律空闲。
    let ticker = Arc::new(crate::ticker::Ticker::new());
    {
        let sh = audio.shared.clone();
        let win = wh as usize;
        let cv = ch as usize;
        let pend = pending.clone();
        let anim_t = anim.clone();
        let scope_t = anim_scope.clone();
        let tk = ticker.clone();
        thread::spawn(move || {
            use crate::ticker::{classify, interval, Frame};
            let mut last_ms = u64::MAX;
            loop {
                let busy = anim_t.load(Ordering::Relaxed);
                let visible = unsafe { IsIconic(win as HWND) } == 0 && !crate::tray::is_hidden();
                let scanning = crate::scan::ACTIVE.load(Ordering::Relaxed);
                let waiting = pend.load(Ordering::Relaxed) > 0;
                let playing = sh.playing.load(Ordering::Relaxed);
                let frame = classify(visible, busy, waiting, scanning, playing);
                if frame == Frame::Idle {
                    // 没有东西会变：只留 250ms 兜底（防止动作改状态时刚好错过 wake）
                    tk.wait(crate::ticker::IDLE_BACKSTOP_MS);
                    continue;
                }
                let (cw, chh) = logical_size(win as HWND);
                let l = Layout::new(cw as f32, chh as f32);
                if frame == Frame::Animating {
                    let mut scope = scope_t.load(Ordering::Relaxed);
                    // 滚动淡入淡出等局部动画期间若封面解完，仍要失效主区把封面画出来，
                    // 不能等动画结束才一次性补图。
                    if waiting && crate::COVER_READY.swap(false, Ordering::Relaxed) {
                        // 封面可能出现在首页 Hero / 列表 / 底栏 / 队列小窗 / 沉浸页任意一处，
                        // 局部失效会把其余位置留在旧的渐变占位上。
                        scope |= crate::ticker::DIRTY_IMM;
                    }
                    if scope == 0 || scope == 0xFF || scope & crate::ticker::DIRTY_IMM != 0 {
                        unsafe { crate::render::invalidate_logical(cv as HWND, ptr::null(), 0); }
                    } else {
                        unsafe {
                            use crate::ticker::*;
                            if scope & DIRTY_MAIN != 0 {
                                crate::render::invalidate_logical(cv as HWND, &l.main_panel(), 0);
                            }
                            if scope & DIRTY_SIDE != 0 {
                                crate::render::invalidate_logical(cv as HWND, &l.side_panel(), 0);
                            }
                            if scope & DIRTY_BAR != 0 {
                                crate::render::invalidate_logical(cv as HWND, &l.bar_panel(), 0);
                            }
                            if scope & DIRTY_TITLE != 0 {
                                crate::render::invalidate_logical(cv as HWND, &l.title_panel(), 0);
                            }
                            if scope & DIRTY_QUEUE != 0 {
                                let mut r = l.queue_rect();
                                r.left -= 28; r.top -= 28; r.right += 28; r.bottom += 28;
                                crate::render::invalidate_logical(cv as HWND, &r, 0);
                            }
                            if scope & DIRTY_SCROLL != 0 {
                                let r = crate::layout::rect(
                                    l.main_x + l.main_w - 12.0, l.main_y,
                                    12.0, l.main_h);
                                crate::render::invalidate_logical(cv as HWND, &r, 0);
                            }
                        }
                    }
                } else {
                    if waiting && crate::COVER_READY.swap(false, Ordering::Relaxed) {
                        // 新封面落地：整帧失效，保证主区 / 底栏 / 队列小窗 / 沉浸页同步更新
                        unsafe { crate::render::invalidate_logical(cv as HWND, ptr::null(), 0); }
                    }
                    // 扫描中只脏标题条（进度文字 + 进度线），不碰列表
                    if scanning {
                        unsafe { crate::render::invalidate_logical(cv as HWND, &l.title_panel(), 0); }
                    }
                    // 只脏底栏：整帧重绘是后台播放空转的根源
                    if playing {
                        // 进度条与时间文本的最小可见单位是 1 秒；原先 100ms 一次重画整条底栏，
                        // 每秒 10 次却只有最后一次看得出变化。按秒变化失效即可。
                        let secs = sh.elapsed_ms() / 1000;
                        if secs != last_ms {
                            last_ms = secs;
                            unsafe { crate::render::invalidate_logical(cv as HWND, &l.bar_panel(), 0); }
                        }
                    }
                }
                tk.wait(interval(frame).unwrap_or(crate::ticker::IDLE_BACKSTOP_MS));
            }
        });
    }

    // the library is whatever the config remembers, plus whatever was handed to
    // the exe on this run - there is no separate database to go stale
    {
        let saved = state.borrow().cfg.folders.clone();
        let mut all: Vec<String> = saved;
        for p in &paths {
            if !all.iter().any(|x| x.eq_ignore_ascii_case(p)) {
                all.push(p.clone());
            }
        }
        if !all.is_empty() {
            if paths.is_empty() {
                // 正常启动：先用 scan.bin 秒填曲库，再后台校准（窗口不再等扫描）
                let seed = load_cached_tracks(&state);
                if state.borrow().cfg.auto_scan {
                    crate::app::begin_scan_with_cache(&state, &all, seed);
                } else {
                    log::info("启动时自动扫描已关闭，跳过后台扫描");
                }
            } else {
                // 命令行给了目录 / 文件：同步扫完，保证 start_index 能立刻播
                scan_now(&state, &audio, &all);
            }
            // 曲库就绪后才能把上次的队列路径映射回曲目下标
            // 先用缓存秒填时，曲目已经在内存里，可以立即恢复；
            // 缓存为空时留给首次扫描完成后再恢复，避免把路径快照提前清掉。
            if !state.borrow().tracks.is_empty() {
                let mut s = state.borrow_mut();
                s.restore_queue();
                s.restore_queue_pending = false;
            }
            // 恢复态没有走 play_at，托盘提示要单独补一次
            if let Some(ti) = state.borrow().current {
                if let Some(t) = state.borrow().tracks.get(ti) {
                    let tip = if t.artist.is_empty() {
                        t.title.clone()
                    } else {
                        format!("{} - {}", t.artist, t.title)
                    };
                    unsafe { tray::set_tip(wh, &tip) };
                }
            }
        }
        // a folder given on the command line becomes part of the library
        let mut s = state.borrow_mut();
        let mut dirty = false;
        for p in &paths {
            if Path::new(p).is_dir()
                && !s.cfg.folders.iter().any(|x| x.eq_ignore_ascii_case(p)) {
                s.cfg.folders.push(p.clone());
                dirty = true;
            }
        }
        if dirty {
            s.cfg.save();
        }
    }
    if !paths.is_empty() && state.borrow().alive_count() > 0 {
        let n = state.borrow().alive_count();
        play_at(&state, &audio, start_index.min(n - 1));
    }

    let canvas_handle = canvas.handle;
    let window_handle = window.handle;
    let cb_state = state.clone();
    let cb_audio = audio.clone();
    let back = Rc::new(RefCell::new(BackBuffer::default()));
    let cb_back = back.clone();
    let imm = Rc::new(RefCell::new(ImmBg::default()));
    let cb_imm = imm.clone();
    let cb_anim = anim.clone();
    let cb_scope = anim_scope.clone();
    let ticker_ui = ticker.clone();
    let cb_jobs = job_tx.clone();
    let cb_done = done_rx;
    let cb_pending = pending.clone();
    let cb_wanted = wanted.clone();

    let _events = nwg::full_bind_event_handler(&window.handle, move |evt, data, handle| {
        // 任何输入 / 托盘 / 尺寸事件都先唤醒节拍器重新判定。
        // OnPaint 必须排除：否则"重绘 → 唤醒 → 再重绘"会自激成满帧空转。
        if !matches!(evt, nwg::Event::OnPaint) {
            ticker_ui.wake();
        }
        match evt {
            nwg::Event::OnPaint if handle == canvas_handle => {
                let paint = data.on_paint();
                let ps = paint.begin_paint();
                // 最小化 / 隐藏到托盘时坚决不画：否则任何一次误触发的 Invalidate 都会
                // 立刻重建 5MB 后备缓冲，把紧凑模式释放的内存又占回去。
                if unsafe { IsIconic(wh) } != 0 || tray::is_hidden() {
                    paint.end_paint(&ps);
                    return;
                }
                // 曲目放完自动续播。必须趁没有 RefCell 借用的时刻做（play_at 内部要 borrow_mut），
                // 判据是「已播时间 >= 总长」而不是解码线程读到 EOF —— 后者会提前切掉曲尾。
                if cb_audio.shared.finished() && cb_state.borrow().cfg.auto_next {
                    let next = { step_track(&mut cb_state.borrow_mut(), true) };
                    if let Some(i) = next {
                        play_at(&cb_state, &cb_audio, i);
                    }
                }
                let (cw, chh) = client_size(ch);
                let (lw, lh) = logical_size(ch);
                let l = Layout::new(lw as f32, lh as f32);
                unsafe {
                    let mut bb = cb_back.borrow_mut();
                    let recreated = bb.ensure(ps.hdc, cw as i32, chh as i32);
                    if bb.dc.is_null() { paint.end_paint(&ps); return; }
                    let g = bb.g;
                    if g.is_null() {
                        paint.end_paint(&ps);
                        return;
                    }
                    // 复用的 Graphics 可能留着上一帧的裁剪/变换，每帧先归零。
                    crate::render::gfx::GdipResetClip(g);
                    crate::render::gfx::GdipResetWorldTransform(g);
                    let mut s = cb_state.borrow_mut();
                    // 系统主题变化（跟随系统）
                    if crate::THEME_CHANGED.swap(false, Ordering::Relaxed)
                        && s.cfg.theme_follow {
                        if let Some(dark) = crate::platform::system_prefers_dark() {
                            if dark != crate::theme::is_dark() {
                                set_dark(dark);
                                s.cfg.dark = dark;
                                s.cfg.save();
                                set_dwm_border(wh);
                                let e = EDIT_HWND as HWND;
                                if !e.is_null() { crate::render::invalidate_logical(e, ptr::null(), 1); }
                            }
                        }
                    }
                    // 输出设备 / 缓冲大小变更
                    if crate::OUTPUT_REBUILD.swap(false, Ordering::Relaxed) {
                        let dev = s.cfg.output_device.clone();
                        let buf = s.cfg.buffer_size;
                        let name = if dev.is_empty() { None } else { Some(dev.as_str()) };
                        if !audio_out.rebuild_with(name, buf) {
                            s.notify("切换输出设备失败，已保留原设置");
                        }
                    }
                    s.device_rate = cb_audio.shared.out_rate.load(Ordering::Relaxed);
                    s.device_ch = cb_audio.shared.out_ch.load(Ordering::Relaxed);
                    cb_audio.shared.set_fade_ms(s.cfg.fade_ms);
                    // 后台扫描结果：纯内存合并，本帧就用新数据画。取到结果后
                    // 再排一次整帧重绘，避免增量路径只脏了标题条。
                    if let Some(out) = s.poll_scan() {
                        let (added, updated, removed, bad, cancelled, complete) = (
                            out.added.len(), out.updated.len(), out.removed.len(),
                            out.errors, out.cancelled, out.complete,
                        );
                        crate::app::apply_scan(&mut s, &cb_audio, out);
                        log::info(&format!("扫描结束：新增 {added} 更新 {updated} 移除 {removed} 错误 {bad} 完整={complete}"));
                        if s.cfg.scan_notify && !cancelled && !complete {
                            crate::log::warn("扫描不完整，已跳过删除同步");
                        }
                        if s.cfg.scan_notify && !cancelled && complete {
                            if bad > 0 {
                                s.notify(format!("扫描完成：新增 {added} 首，{bad} 个文件无法解析"));
                            } else if added > 0 || updated > 0 {
                                s.notify(format!("扫描完成：新增 {added} 首，更新 {updated} 首"));
                            }
                        }
                        crate::render::invalidate_logical(ch, ptr::null(), 0);
                    }
                    // 输出流死了（拔耳机 / 驱动重置）：就地重建。环与进度都保留，
                    // 用户最多听到一次极短断音；失败则保留错误提示，下一帧继续重试。
                    if audio_out.is_dead() && audio_out.rebuild() {
                        let _ = cb_audio.take_error();   // 恢复成功，清掉 ERR_STREAM
                        s.notice = None;
                    }
                    // 音频错误（拔设备 / 打不开设备）：报一次，成功起播时清除
                    let err = cb_audio.take_error();
                    if err != 0 {
                        let msg = match err {
                            crate::audio::ERR_NO_DEVICE => "未找到音频输出设备",
                            crate::audio::ERR_OPEN => "无法打开音频输出设备",
                            crate::audio::ERR_DECODE => "无法播放该文件（格式不支持或已损坏）",
                            _ => "音频输出中断，请检查播放设备",
                        };
                        s.notify(msg);
                        crate::log::error(&format!("音频输出错误 {err}：{msg}"));
                        crate::render::invalidate_logical(ch, ptr::null(), 0);
                    }
                    // 列表视口高度交给 State，`ensure_visible` 用它把当前行滚进视野
                    let (vh, off) = match s.view {
                        View::Library => (l.home_list_h(), 0.0),
                        View::Artist(_) | View::Album(_) => (l.detail_list_h(),
                            l.detail_list_top() - l.view_top()),
                        _ => (l.list_view_h(s.view), 0.0),
                    };
                    s.list_view_h = vh.max(0.0);
                    s.list_top_offset = off;
                    // 右键：落在歌曲行上就弹菜单，落在别处就收起
                    if let Some((rx, ry)) = RIGHT_CLICK.lock()
                        .unwrap_or_else(|e| e.into_inner()).take()
                    {
                        let (x, y) = logical_xy(rx, ry);
                        s.ctx = None;
                        s.ctx_kind = Default::default();
                        let h = hit_test(&s, &l, x, y);
                        if let Some(r) = h.row {
                            if let Some(ti) = s.track_at_row(r) {
                                s.ctx = Some((ti, x, y));
                                s.ctx_kind = crate::state::CtxKind::Track;
                        // 右键菜单弹出的动画起点
                        s.anim_pop_at = crate::anim::now_ms();
                            }
                        }
                        s.hover_row = None;
                        s.hover_side_pl = None;
                        s.hover_card = None;
                        s.hover_pl = None;
                        s.hover_ctx = None;
                        s.hover_search_artist = None;
                        s.hover_search_album = None;
                    }
                    // the cursor left the window: drop every hover, then paint
                    // one full frame so nothing stays lit
                    let stale = HOVER_LEAVE.swap(false, Ordering::Relaxed);
                    if stale {
                        s.hover_btn = 0;
                        s.hover_nav = 0;
                        s.hover_row = None;
                        s.hover_search_artist = None;
                        s.hover_search_album = None;
                        s.hover_folder = None;
                        s.hover_nav_folder = None;
                        s.scroll_hover = false;
                        s.hover_prog = false;
                        s.pressed_btn = 0;
                        s.pressed_row = None;
                        s.queue_pressed = None;
                        s.queue_hover = None;
                    }
                    // 改名结束（回车 / Esc / 失焦）：先落盘名字，再把 EDIT 还给搜索框
                    let done = RENAME_DONE.swap(0, Ordering::Relaxed);
                    if done != 0 {
                        let pi = s.renaming.take();
                        let mut keep_rename = false;
                        if done == 1 {
                            if let (Some(pi), Some(t)) =
                                (pi, RENAME_TEXT.lock().unwrap_or_else(|e| e.into_inner()).take())
                            {
                                match s.rename_playlist(pi, &t) {
                                    Ok(()) => s.notify("歌单已重命名"),
                                    Err(msg) => {
                                        s.notify(msg);
                                        // 校验失败：保留输入框与原文，方便直接修改后重试
                                        s.renaming = Some(pi);
                                        keep_rename = true;
                                    }
                                }
                            }
                        }
                        if keep_rename {
                            RENAME_ACTIVE.store(true, Ordering::Relaxed);
                        } else {
                            RENAME_ACTIVE.store(false, Ordering::Relaxed);
                            let saved = EDIT_SAVED.lock()
                                .unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
                            edit_set_text(&saved);
                            edit_place(&l);
                        }
                    }
                    if let Some(t) = edit_pending_take() {
                        // 改名期间 EDIT 里是歌单名，不能当搜索词吃进去
                        if RENAME_ACTIVE.load(Ordering::Relaxed) {
                            // 丢弃
                        } else if t != s.search_input {
                            s.search_input = t;
                            if s.search_input.is_empty() {
                                s.apply_search(String::new());
                                KillTimer(wh, SEARCH_TIMER);
                            } else {
                                // 300 ms after the last keystroke
                                SetTimer(wh, SEARCH_TIMER, 300, None);
                            }
                        }
                    }
                    if let Some(t) = pl_edit_pending_take() {
                        if matches!(s.view, View::Playlist(_)) {
                            s.set_pl_filter(t);
                        }
                    }
                    let show_pl_edit = matches!(s.view, View::Playlist(_))
                        && !RENAME_ACTIVE.load(Ordering::Relaxed)
                        && s.search_query.trim().is_empty();
                    pl_edit_show(show_pl_edit);
                    if show_pl_edit {
                        pl_edit_place(&l);
                    }
                    edit_show(!s.immersive && s.view != View::Settings);
                    if SEARCH_FIRE.swap(false, Ordering::Relaxed) {
                        let q = s.search_input.clone();
                        s.apply_search(q);
                    }
                    if TOAST_FIRE.swap(false, Ordering::Relaxed) {
                        s.toast = None;
                    }
                    if !s.lrc.is_empty() {
                        // 与底栏同一口径（已播毫秒）。原先按 /44_100 算，在 44.1k 下
                        // 恰好是 2 倍速，歌词整体提前一倍。
                        s.lrc_idx = lyric_index(&s.lrc, cb_audio.shared.elapsed_ms());
                    }

                    // 先推进缓动，这一帧用的就是新位置；返回 true 说明还要继续叫醒 ticker
                    let busy = s.step_anim();

                    // what this frame wants on screen, then sync the cache
                    let sig = crate::app::want_signature(&s, &l);
                    if s.cache.want_sig != sig {
                        let mut want = std::mem::take(&mut s.cache.want);
                        want_set(&s, &l, &mut want);
                        s.cache.want = want;
                        s.cache.want_sig = sig;
                    }
                    {
                        // 共享给封面线程：出队时跳过已经不在当前 want 里的过时任务
                        let mut w = cb_wanted.lock().unwrap_or_else(|e| e.into_inner());
                        w.clear();
                        w.extend(s.cache.want.iter().copied());
                    }
                    s.sync_covers(&cb_done, &cb_jobs);
                    cb_pending.store(s.cache.pending.len(), Ordering::Relaxed);
                    // 刚派了新封面任务：ticker 可能正睡在"无变化"上，叫醒它去等结果
                    if !s.cache.pending.is_empty() {
                        ticker_ui.wake();
                    }

                    cb_scope.store(s.anim_scope(crate::anim::now_ms()), Ordering::Relaxed);
                    cb_anim.store(s.anim || busy, Ordering::Relaxed);
                    let mut imm = cb_imm.borrow_mut();
                    let d = &ps.rcPaint;
                    // 队列弹窗跨底栏与内容区，增量分区重绘会留下残影，打开时走整帧。
                    // 关闭确认框同理：遮罩覆盖全窗，局部重绘会把它擦掉一半。
                    // 页面过渡与队列弹层进入动效必须每帧整帧走 paint_all，否则增量
                    // 路径没有位移/淡入蒙版，动画第一帧后直接跳回终态（看起来生硬）。
                    let anim_now = crate::anim::now_ms();
                    let page_anim = crate::anim::raw_progress(
                        s.anim_page_at, anim_now, crate::anim::D_PAGE) < 1.0;
                    let queue_pop = s.queue_open && crate::anim::raw_progress(
                        s.anim_pop_at, anim_now, crate::anim::D_POP) < 1.0;
                    let full = recreated || stale || s.close_ask
                        || s.pl_delete_ask.is_some()
                        || page_anim || queue_pop
                        || (d.left <= 0 && d.top <= 0
                            && d.right >= cw as i32 && d.bottom >= chh as i32);
                    if full {
                        paint_all(g, bb.dc, bb.dc, &mut s, &cb_audio, &l, &mut imm);
                        BitBlt(ps.hdc, 0, 0, cw as i32, chh as i32, bb.dc, 0, 0, SRCCOPY);
                    } else {
                        // 物理脏区 → 逻辑坐标交给面板分发，再把返回的逻辑外框换算回物理做 BitBlt
                        let sc = crate::platform::ui_scale();
                        let dl = RECT {
                            left: (d.left as f32 / sc).floor() as i32,
                            top: (d.top as f32 / sc).floor() as i32,
                            right: (d.right as f32 / sc).ceil() as i32,
                            bottom: (d.bottom as f32 / sc).ceil() as i32,
                        };
                        let r = paint_panels(g, bb.dc, bb.dc, &mut s, &cb_audio, &l, &mut imm, &dl);
                        if r.right > r.left && r.bottom > r.top {
                            let pl = (r.left as f32 * sc).floor() as i32;
                            let pt = (r.top as f32 * sc).floor() as i32;
                            let pr = (r.right as f32 * sc).ceil() as i32;
                            let pb = (r.bottom as f32 * sc).ceil() as i32;
                            BitBlt(ps.hdc, pl, pt, pr - pl, pb - pt, bb.dc, pl, pt, SRCCOPY);
                        }
                    }
                }
                paint.end_paint(&ps);
            }
            nwg::Event::OnMouseWheel
                if handle == canvas_handle || handle == window_handle => {
                let d = match data { nwg::EventData::OnMouseWheel(d) => d, _ => 0 };
                let (cw, chh) = logical_size(ch);
                let l = Layout::new(cw as f32, chh as f32);
                let step = d as f32 / 120.0;
                let mut s = cb_state.borrow_mut();
                // 队列弹窗打开且指针在其上时，滚轮只滚队列
                if s.queue_open {
                    let mut pt: POINT = unsafe { std::mem::zeroed() };
                    unsafe { GetCursorPos(&mut pt); ScreenToClient(ch, &mut pt); }
                    let (qx, qy) = logical_xy(pt.x, pt.y);
                    if crate::ui::queue::inside(&l, qx, qy) {
                        let n = s.queue_view().len();
                        let max = (n as f32 * l.queue_row_h() - l.queue_list_h()).max(0.0);
                        s.wheel_queue(-step * 48.0, max);
                        drop(s);
                        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
                        return;
                    }
                }
                // 音量区滚轮：指针停在底栏音量轨 / 喇叭附近时，滚轮直接调音量并弹 OSD
                if !s.immersive && s.view != View::Settings {
                    let mut pt: POINT = unsafe { std::mem::zeroed() };
                    unsafe { GetCursorPos(&mut pt); ScreenToClient(ch, &mut pt); }
                    let (x, y) = logical_xy(pt.x, pt.y);
                    let (tx, ty, tw, th) = l.volume(true);
                    let (bx, by) = l.vol_btn_c();
                    let near_btn = ((x - bx) * (x - bx) + (y - by) * (y - by)).sqrt() < 22.0;
                    let in_bar = s.view != View::Settings;
                    let in_track = in_bar
                        && x >= tx - 16.0 && x <= tx + tw + 16.0
                        && y >= ty - 16.0 && y <= ty + th + 16.0;
                    if in_track || (in_bar && near_btn) {
                        let v = (s.cfg.volume + step * 0.05).clamp(0.0, 1.0);
                        s.cfg.volume = v;
                        if v > 0.001 { s.vol_before_mute = v; }
                        s.cfg.save_soon();
                        s.osd(format!("音量 {}%", (v * 100.0).round() as u32));
                        drop(s);
                        cb_audio.shared.set_volume(v);
                        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
                        return;
                    }
                }
                let max = crate::ui::content::scroll_max(&s, &l);
                s.wheel_list(-step * 64.0, max);
                drop(s);
                let r = l.main_panel();
                unsafe { crate::render::invalidate_logical(ch, &r, 0); }
            }
            nwg::Event::OnMouseMove if handle == canvas_handle => {
                crate::event::motion::on_move(&cb_state, &cb_audio, ch);
            }
            nwg::Event::OnMousePress(nwg::MousePressEvent::MousePressLeftDown)
                if handle == canvas_handle => {
                crate::event::press::on_press(&cb_state, &cb_audio, ch, wh);
            }
            nwg::Event::OnMousePress(nwg::MousePressEvent::MousePressLeftUp)
                if handle == canvas_handle => {
                crate::event::click::on_left_up(&cb_state, &cb_audio, ch, wh);
            }
            nwg::Event::OnFileDrop if handle == window_handle || handle == canvas_handle => {
                let paths = data.on_file_drop().files();
                {
                    // a dropped folder is an added folder: remember it
                    let mut s = cb_state.borrow_mut();
                    let mut dirty = false;
                    for p in &paths {
                        if Path::new(p).is_dir()
                            && !s.cfg.folders.iter().any(|x| x.eq_ignore_ascii_case(p)) {
                            s.cfg.folders.push(p.clone());
                            dirty = true;
                        }
                    }
                    if dirty {
                        s.cfg.save();
                    }
                }
                // 后台扫描：结果在下一帧由 `poll_scan` 应用。
                // 行为变化：不再"拖入即播第一首"，等曲库出现后由用户点播。
                begin_scan(&cb_state, &paths);
                unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
            }
            nwg::Event::OnNotice => {
                // 托盘 / 媒体键 / 全局热键：窗口过程只记动作，这里统一执行
                let toggle_play = || {
                    app::toggle_play(&cb_state, &cb_audio);
                    let (cw, chh) = logical_size(ch);
                    let l = Layout::new(cw as f32, chh as f32);
                    unsafe { crate::render::invalidate_logical(ch, &l.bar_panel(), 0); }
                };
                let step = |forward: bool| {
                    let target = {
                        let mut s = cb_state.borrow_mut();
                        step_track(&mut s, forward)
                    };
                    if let Some(t) = target {
                        play_at(&cb_state, &cb_audio, t);
                        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
                    }
                };
                if let Some(hk) = crate::hotkeys::take_pending() {
                    match hk {
                        0 => toggle_play(),
                        1 => step(false),
                        2 => step(true),
                        3 | 4 => {
                            let total = cb_state.borrow().current
                                .and_then(|i| cb_state.borrow().tracks.get(i).map(|t| t.duration))
                                .unwrap_or(0);
                            if total > 0 {
                                let cur = cb_audio.shared.elapsed_ms();
                                let delta = 5_000u64.min(total as u64 * 1000 / 4);
                                let ms = if hk == 3 { cur.saturating_sub(delta) }
                                         else { (cur + delta).min(total as u64 * 1000) };
                                cb_audio.shared.seek(ms);
                                cb_state.borrow_mut().osd(format!("{}:{:02}", ms / 60_000, (ms / 1000) % 60));
                                unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
                            }
                        }
                        5 | 6 => {
                            let mut s = cb_state.borrow_mut();
                            let v = (s.cfg.volume + if hk == 5 { 0.05 } else { -0.05 }).clamp(0.0, 1.0);
                            s.cfg.volume = v;
                            if v > 0.001 { s.vol_before_mute = v; }
                            s.cfg.save();
                            s.osd(format!("音量 {}%", (v * 100.0).round() as u32));
                            drop(s);
                            cb_audio.shared.set_volume(v);
                            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
                        }
                        _ => {}
                    }
                    return;
                }
                let Some(act) = tray::take_action() else { return };
                match act {
                    tray::ACT_SHOW => unsafe {
                        tray::restore(wh);
                        crate::render::invalidate_logical(ch, ptr::null(), 0);
                    },
                    tray::ACT_HIDE => {
                        // 隐藏这个动作在 frame_proc 的 WM_HIDE_TRAY 里已经做完，
                        // 这里只负责省内存与落盘。
                        if tray::is_hidden() {
                            unsafe {
                                cb_back.borrow_mut().release();
                                cb_imm.borrow_mut().release();
                            }
                            {
                                let mut s = cb_state.borrow_mut();
                                // 隐藏不等于退出：趁这里落盘一次，统计 / 播放模式 / 队列
                                // 不会因为直接杀进程而丢失
                                let ms = s.shown_elapsed_ms(cb_audio.shared.elapsed_ms());
                                s.persist_queue(ms);
                                s.cfg.save();
                                s.compact_covers();
                            }
                            return;
                        }
                        // 托盘不可用：退化为最小化到任务栏，播放继续。
                        // 不再有迷你窗——「关掉窗口但还能控制」这件事托盘已经负责了。
                        unsafe { ShowWindow(wh, SW_MINIMIZE); }
                        cb_state.borrow_mut().notify("系统托盘不可用，已最小化到任务栏");
                        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
                    }
                    tray::ACT_MENU => {
                        let playing = cb_audio.shared.playing.load(Ordering::Relaxed);
                        let cmd = unsafe { tray::show_menu(wh, playing) };
                        match cmd {
                            tray::MENU_SHOW => unsafe {
                                tray::restore(wh);
                                crate::render::invalidate_logical(ch, ptr::null(), 0);
                            },
                            tray::MENU_PLAY_PAUSE => toggle_play(),
                            tray::MENU_PREV => step(false),
                            tray::MENU_NEXT => step(true),
                            tray::MENU_QUIT => {
                                tray::allow_quit();
                                unsafe { PostMessageW(wh, WM_CLOSE, 0, 0); }
                            }
                            _ => {}
                        }
                    }
                    tray::ACT_PLAY_PAUSE => toggle_play(),
                    tray::ACT_PREV => step(false),
                    tray::ACT_NEXT => step(true),
                    _ => {}
                }
            }
            nwg::Event::OnKeyPress if handle == canvas_handle || handle == window_handle => {
                let raw = data.on_key();
                let recording = cb_state.borrow().hotkey_record;
                if let Some(action) = recording {
                    if raw == 0x1B {
                        let mut s = cb_state.borrow_mut();
                        s.hotkey_record = None;
                        s.notify("已取消快捷键录制");
                        drop(s);
                        unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
                        return;
                    }
                    let vk = crate::hotkeys::vk_from_on_key(raw);
                    if let Some(vk) = vk {
                        let mut parts: Vec<String> = Vec::new();
                        unsafe {
                            if GetAsyncKeyState(VK_CONTROL) < 0 { parts.push("Ctrl".into()); }
                            if GetAsyncKeyState(VK_MENU) < 0 { parts.push("Alt".into()); }
                            if GetAsyncKeyState(VK_SHIFT) < 0 { parts.push("Shift".into()); }
                            if GetAsyncKeyState(VK_LWIN) < 0 { parts.push("Win".into()); }
                        }
                        let fkey = (0x70..=0x87).contains(&vk);
                        if parts.is_empty() && !fkey {
                            cb_state.borrow_mut().notify("请加上 Ctrl / Alt / Shift 后再按");
                            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
                            return;
                        }
                        if let Some(name) = crate::hotkeys::vk_name(vk) {
                            parts.push(name);
                            let binding = parts.join("+");
                            let mut s = cb_state.borrow_mut();
                            match crate::hotkeys::set_binding(&mut s.cfg, action as usize, &binding) {
                                Ok(()) => {
                                    s.cfg.save();
                                    s.hotkey_record = None;
                                    let label = crate::hotkeys::LABELS[action as usize];
                                    let b = crate::hotkeys::binding_of(&s.cfg, action as usize);
                                    s.notify(format!("已绑定 {label}：{b}"));
                                    unsafe { crate::hotkeys::register_all(wh, &s.cfg); }
                                }
                                Err(msg) => s.notify(msg),
                            }
                            drop(s);
                            unsafe { crate::render::invalidate_logical(ch, ptr::null(), 0); }
                        }
                    }
                    return;
                }
                crate::event::keys::on_key(&cb_state, &cb_audio, ch, raw);
            }
            nwg::Event::OnResize | nwg::Event::OnWindowMaximize if handle == window_handle => {
                // 最小化：进紧凑模式。UI 的全部位图都不可见，留着纯浪费；
                // 只保住音频缓冲、解码上下文和当前专辑封面，恢复时按需重建。
                if unsafe { IsIconic(wh) } != 0 {
                    unsafe {
                        cb_back.borrow_mut().release();
                        cb_imm.borrow_mut().release();
                    }
                    cb_state.borrow_mut().compact_covers();
                    crate::mem::trim_working_set();
                    return;
                }
                let (w, h) = client_size(wh);
                let (lw, lh) = logical_size(wh);
                unsafe {
                    SetWindowPos(ch, ptr::null_mut(), 0, 0, w as i32, h as i32,
                        SWP_NOZORDER | SWP_NOACTIVATE);
                    edit_place(&Layout::new(lw as f32, lh as f32));
                    crate::render::invalidate_logical(ch, ptr::null(), 0);
                }
            }
            nwg::Event::OnWindowClose if handle == window_handle => {
                let mut s = cb_state.borrow_mut();
                // a maximised window reports the maximised rect; keep the last
                // normal box so un-maximising after a restart lands where it did
                let zoomed = unsafe { IsZoomed(wh) } != 0;
                let iconic = unsafe { IsIconic(wh) } != 0;
                // a minimised window reports -32000,-32000; never store that
                if !zoomed && !iconic {
                    if let Some(b) = unsafe { window_box(wh) } {
                        s.cfg.window = Some(b);
                    }
                }
                s.cfg.maximized = zoomed;
                // 队列与播放位置：下次启动原样恢复（路径 + 队列下标 + 毫秒）
                let ms = s.shown_elapsed_ms(cb_audio.shared.elapsed_ms());
                s.persist_queue(ms);
                s.cfg.save();
                drop(s);
                nwg::stop_thread_dispatch();
            }
            _ => {}
        }
    });

    // geometry last: the resize handler is bound by now, so the canvas follows
    // the restored window instead of keeping its construction size
    unsafe {
        if let Some(b) = start_box {
            // 配置里保存的是逻辑像素（96 DPI 基准），还原时按当前缩放换算成物理像素
            let sc = crate::platform::ui_scale();
            let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let w = (b.w as f32 * sc).round() as i32;
            let h = (b.h as f32 * sc).round() as i32;
            let min_w = (960.0 * sc) as i32;
            let min_h = (640.0 * sc) as i32;
            let w = w.clamp(min_w, sw.max(min_w));
            let h = h.clamp(min_h, sh.max(min_h));
            let x = (b.x as f32 * sc).round() as i32;
            let y = (b.y as f32 * sc).round() as i32;
            let x = x.clamp(-8, (sw - 120).max(-8));
            let y = y.clamp(-8, (sh - 120).max(-8));
            SetWindowPos(wh, ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        if start_max {
            ShowWindow(wh, SW_MAXIMIZE);
        }
    }

    nwg::dispatch_thread_events();
    // 托盘图标必须在窗口销毁前移除，否则任务栏会留下一个死图标
    unsafe { tray::remove(wh); crate::hotkeys::unregister_all(wh); }
    log::info(&format!("退出狗蛋音乐：underruns={}", audio.shared.underruns()));
    eprintln!("[audio] underruns: {}", audio.shared.underruns());
    crate::mem::print_peak();
    state.borrow_mut().dispose_all();
    unsafe {
        back.borrow_mut().release();
        imm.borrow_mut().release();
        GdiplusShutdown(token);
    }
}
