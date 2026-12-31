//! 可点击元素的唯一编号表（`Hit.btn`）。
//!
//! 这些数字同时被 `ui/*`（产出命中）和 `main.rs`（消费命中）使用，**必须只有一个定义**。
//! 2026-12 的事故就是反例：底栏「更多」复用了歌单页的 40/41/43，点菜单项变成"新建歌单"，
//! 点菜单外又先被 `40..=46` 分支截住，菜单永远关不掉 —— 表现是"整窗点不动"。
//!
//! 规则：
//! 1. 新增可点击元素优先给 `Hit` 加专用字段（`Hit.menu` / `Hit.scheme` 就是这样）；
//! 2. 确实要占 `btn` 时在这里登记；
//! 3. 调用点禁止出现裸数字（`0` 表示"没命中"，可以直接写）。

// ---- 底栏 ---------------------------------------------------------------
pub(crate) const PLAY: u8 = 1;
pub(crate) const PREV: u8 = 2;
pub(crate) const NEXT: u8 = 3;
pub(crate) const BAR_ART: u8 = 14;
pub(crate) const PLAY_MODE: u8 = 36;
pub(crate) const VOL_BTN: u8 = 48;
/// 音量竖向滑轨本体（拖拽在 main 里处理）
pub(crate) const VOL_TRACK: u8 = 49;
/// 右下角播放队列弹窗开关
pub(crate) const QUEUE_POPUP: u8 = 5;

// ---- 标题条 -------------------------------------------------------------
pub(crate) const THEME: u8 = 8;
pub(crate) const WIN_MIN: u8 = 10;
pub(crate) const WIN_MAX: u8 = 11;
pub(crate) const WIN_CLOSE: u8 = 12;
/// 标题条空白处：拖动窗口
pub(crate) const CAPTION: u8 = 13;
pub(crate) const SEARCH_FIELD: u8 = 26;
/// 搜索框内清空按钮
pub(crate) const SEARCH_CLEAR: u8 = 165;
/// 顶栏齿轮：打开设置页（侧栏底部的设置入口已删除）
pub(crate) const SETTINGS_BTN: u8 = 15;

// ---- 内容区头部 / 列表 ---------------------------------------------------
pub(crate) const PLAY_ALL: u8 = 27;
pub(crate) const ADD_FOLDER: u8 = 20;
pub(crate) const PLAYLISTS_FOLD: u8 = 74;
/// 侧栏歌单折叠头右侧：查看全部歌单（进入歌单总览）
pub(crate) const PLAYLISTS_ALL: u8 = 166;
/// 侧栏歌单列表溢出时的「还有 N 个…」行（同样进入歌单总览）
pub(crate) const SIDEBAR_MORE: u8 = 167;
pub(crate) const LOCATE: u8 = 29;
pub(crate) const FOLDERS_FOLD: u8 = 28;
pub(crate) const ALBUM_PLAY_ALL: u8 = 4;
/// 顶栏返回 / 前进
pub(crate) const NAV_BACK: u8 = 78;
pub(crate) const NAV_FORWARD: u8 = 79;
/// 首页页头「歌手」次按钮：进入歌手页
pub(crate) const HOME_ARTISTS: u8 = 150;
/// 网格 / 列表切换
pub(crate) const ARTIST_GRID: u8 = 80;
pub(crate) const ARTIST_LIST: u8 = 81;
pub(crate) const ALBUM_GRID: u8 = 82;
pub(crate) const ALBUM_LIST: u8 = 83;
/// 队列页保存为歌单
pub(crate) const QUEUE_SAVE: u8 = 86;
/// 详情页（歌手 / 专辑）「整组加入歌单」
pub(crate) const DETAIL_ADD_PL: u8 = 107;
/// 详情页（歌手 / 专辑）「随机播放全部」
pub(crate) const DETAIL_SHUFFLE: u8 = 164;

// ---- 设置页 -------------------------------------------------------------
pub(crate) const SET_CLOSE: u8 = 21;
/// 设置分页切换基址：SET_PAGE_BASE + page（0..5）
/// 注意：不能放在 90..95（95 已是 SET_THEME_LIGHT，新增第 6 页时会撞号）。
pub(crate) const SET_PAGE_BASE: u8 = 170;
/// 设置 - 外观：主题分段（浅色 / 深色）
pub(crate) const SET_THEME_LIGHT: u8 = 95;
pub(crate) const SET_THEME_DARK: u8 = 96;
/// 设置 - 外观：强调色色板（基址 + 0..4）
pub(crate) const SET_ACCENT_BASE: u8 = 97;
/// 设置 - 播放：默认播放模式（基址 + 0..2）
pub(crate) const SET_MODE_BASE: u8 = 102;
/// 首页「全部歌曲」标题：进入完整歌曲页（A-Z / 播放全部 / 定位）
pub(crate) const ALL_SONGS_BTN: u8 = 105;
/// 设置 - 音量归一化（ReplayGain）开关
pub(crate) const SET_REPLAY: u8 = 106;
pub(crate) const RESCAN: u8 = 22;
/// 关闭行为三选一：0 询问 / 1 托盘 / 2 退出
pub(crate) const CLOSE_ASK: u8 = 56;
pub(crate) const CLOSE_TRAY: u8 = 57;
pub(crate) const CLOSE_QUIT: u8 = 58;

// ---- 歌单三页 -----------------------------------------------------------
pub(crate) const PL_NEW: u8 = 40;
pub(crate) const PL_PLAY_ALL: u8 = 41;
pub(crate) const PL_ADD: u8 = 42;
pub(crate) const PL_RENAME: u8 = 43;
pub(crate) const PL_DELETE: u8 = 44;
pub(crate) const PL_DONE: u8 = 45;
pub(crate) const PL_BACK: u8 = 46;
/// 歌单详情页：随机播放 / 页内筛选输入框
pub(crate) const PL_SHUFFLE: u8 = 109;
pub(crate) const PL_FILTER: u8 = 110;

// ---- 设置页新增开关 / 快捷键 ----
pub(crate) const SET_THEME_SYSTEM: u8 = 111;
pub(crate) const SET_DENSITY_BASE: u8 = 112;
pub(crate) const SET_OPT_BASE: u8 = 116;
pub(crate) const SET_SHOW_COVERS: u8 = 120;
pub(crate) const SET_ROUNDED: u8 = 122;
pub(crate) const SET_RESUME_POS: u8 = 123;
pub(crate) const SET_AUTO_NEXT: u8 = 124;
pub(crate) const SET_REMEMBER_MODE: u8 = 125;
pub(crate) const SET_REMEMBER_VOL: u8 = 126;
pub(crate) const SET_FADE_BASE: u8 = 127;
pub(crate) const HOTKEY_BASE: u8 = 130;
pub(crate) const HOTKEY_CLEAR: u8 = 137;
pub(crate) const SET_AUDIO_DEVICE: u8 = 138;
pub(crate) const SET_BUFFER_BASE: u8 = 139;
/// 歌单删除确认框按钮（复用 confirm 卡片）
pub(crate) const CONFIRM_PL_DELETE: u8 = 144;
pub(crate) const CONFIRM_PL_CANCEL: u8 = 145;
// ---- 沉浸页 -------------------------------------------------------------
pub(crate) const IMM_BACK: u8 = 47;
/// 播放栏右下角放大键：进入沉浸页
pub(crate) const IMM_EXPAND: u8 = 87;
pub(crate) const IMM_PROGRESS: u8 = 38;
/// 歌词行：命中后跳到该句
pub(crate) const IMM_LYRIC: u8 = 39;
/// 沉浸页歌词显示模式切换（右上图标键，点击展开选项列表）
pub(crate) const LYRIC_MODE: u8 = 108;
/// 歌词显示下拉：原文 / 双语 / 翻译（基址 + 0..2）
pub(crate) const LYRIC_OPT_BASE: u8 = 160;
/// 歌词显示下拉菜单内部空白：吞掉这一击
pub(crate) const LYRIC_MENU_INSIDE: u8 = 163;

// ---- 队列 ---------------------------------------------------------------
pub(crate) const QUEUE_CLOSE: u8 = 33;
/// 点弹窗外：只收起
pub(crate) const QUEUE_DISMISS: u8 = 34;
pub(crate) const QUEUE_CLEAR_POPUP: u8 = 64;
pub(crate) const QUEUE_CLEAR_PAGE: u8 = 65;

// ---- 右键菜单 -----------------------------------------------------------
pub(crate) const CTX_PLAY: u8 = 50;
pub(crate) const CTX_NEXT: u8 = 51;
pub(crate) const CTX_COPY: u8 = 52;
/// 歌曲右键「加入歌单」（切到歌单选择菜单）
pub(crate) const CTX_ADD_PL: u8 = 53;
/// 歌曲右键「在曲库中显示」
pub(crate) const CTX_LOCATE: u8 = 59;
/// 歌单选择菜单：「新建歌单」
pub(crate) const CTX_NEW_PL: u8 = 63;
/// 歌单选择菜单：点中某个歌单（下标在 `Hit::ctx_pl`）
pub(crate) const CTX_PICK_PL: u8 = 67;
/// 菜单内部空白：吞掉这一击
pub(crate) const CTX_INSIDE: u8 = 54;
/// 菜单外部：收起
pub(crate) const CTX_OUTSIDE: u8 = 55;

// ---- 多选浮动条 ---------------------------------------------------------
pub(crate) const SEL_NEXT: u8 = 60;
pub(crate) const SEL_QUEUE: u8 = 61;
pub(crate) const SEL_CANCEL: u8 = 62;

// ---- 关闭确认框 ---------------------------------------------------------
pub(crate) const CONFIRM_TRAY: u8 = 70;
pub(crate) const CONFIRM_QUIT: u8 = 71;
pub(crate) const CONFIRM_CHECK: u8 = 72;
pub(crate) const CONFIRM_OUTSIDE: u8 = 73;

/// 按钮所属的悬停面板。悬停淡入只应重绘实际拥有旧/新按钮的面板。
pub(crate) fn hover_panel(id: u8) -> u8 {
    use crate::ticker::{DIRTY_BAR, DIRTY_IMM, DIRTY_MAIN, DIRTY_SIDE, DIRTY_TITLE};
    if id == 0 { return 0; }
    if matches!(id, THEME | WIN_MIN | WIN_MAX | WIN_CLOSE | CAPTION
        | SEARCH_FIELD | SEARCH_CLEAR | SETTINGS_BTN | NAV_BACK | NAV_FORWARD) {
        DIRTY_TITLE
    } else if matches!(id, PLAY | PREV | NEXT | BAR_ART | PLAY_MODE | VOL_BTN
        | VOL_TRACK | QUEUE_POPUP | IMM_EXPAND) {
        DIRTY_BAR
    } else if matches!(id, IMM_BACK | IMM_PROGRESS | IMM_LYRIC | LYRIC_MODE
        | LYRIC_MENU_INSIDE)
        || (LYRIC_OPT_BASE..=LYRIC_OPT_BASE + 2).contains(&id) {
        DIRTY_IMM
    } else if matches!(id, PLAYLISTS_FOLD | FOLDERS_FOLD | PL_NEW
        | PLAYLISTS_ALL | SIDEBAR_MORE) {
        DIRTY_SIDE
    } else {
        DIRTY_MAIN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_panels_are_partitioned_by_owner() {
        use crate::ticker::{DIRTY_BAR, DIRTY_MAIN, DIRTY_SIDE, DIRTY_TITLE};
        assert_eq!(hover_panel(THEME), DIRTY_TITLE);
        assert_eq!(hover_panel(PLAY), DIRTY_BAR);
        assert_eq!(hover_panel(PLAY_ALL), DIRTY_MAIN);
        assert_eq!(hover_panel(PLAYLISTS_ALL), DIRTY_SIDE);
        assert_eq!(hover_panel(PLAYLISTS_FOLD), DIRTY_SIDE);
        assert_eq!(hover_panel(0), 0);
    }
}
