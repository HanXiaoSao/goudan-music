//! 设计令牌唯一出口：色板 / 字号 / 圆角 / 阴影 / 透明度。
//!
//! 全部界面统一使用 `bg/side/panel/t1..t3/accent` 这组语义令牌，没有第二套颜色。
//! 文字色出口是 `c_*`（COLORREF），填充/描边出口是 `g_*`（ARGB）——两者不能混用。
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

// ARGB packer for GDI+ (alpha first).
pub(crate) const fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

// ---------------------------------------------------------------------------
// 设计标尺（Design tokens）
// ---------------------------------------------------------------------------

pub(crate) mod scale {
    // 圆角
    /// 34px 行封面
    pub(crate) const R_XS: f32 = 5.0;
    pub(crate) const R_SM: f32 = 6.0;
    /// 44px 列表缩略图 / 队列页 38px 封面
    pub(crate) const R_THUMB: f32 = 7.0;
    pub(crate) const R_MD: f32 = 8.0;
    /// 菜单 / 小方块封面（10px）
    pub(crate) const R_MENU: f32 = 10.0;
    pub(crate) const R_LG: f32 = 12.0;
    pub(crate) const R_XL: f32 = 14.0;
    pub(crate) const R_2XL: f32 = 16.0;

    // 字号阶梯（小于 11 在 ClearType 下会发虚；10 只留给等宽时间码与极弱角标）
    pub(crate) const F_10: i32 = 10;
    pub(crate) const F_XS: i32 = 11;
    pub(crate) const F_SM: i32 = 12;
    pub(crate) const F_MD: i32 = 13;
    pub(crate) const F_LG: i32 = 14;
    pub(crate) const F_XL: i32 = 16;
    pub(crate) const F_3XL: i32 = 20;
    pub(crate) const F_4XL: i32 = 23;
    pub(crate) const F_DETAIL: i32 = 34;
    /// 沉浸页：歌名 / 当前歌词 / 邻近歌词 / 其他歌词
    pub(crate) const F_IMM_TITLE: i32 = 21;
    pub(crate) const F_LYRIC_CUR: i32 = 23;
    pub(crate) const F_LYRIC_NEAR: i32 = 17;
    pub(crate) const F_LYRIC: i32 = 14;
    /// 封面 / 头像占位首字母（列表 44px / 网格头像 / 详情大图）
    pub(crate) const F_AVATAR_LIST: i32 = 18;
    pub(crate) const F_AVATAR_GRID: i32 = 34;
    pub(crate) const F_AVATAR_DETAIL: i32 = 48;

    // 字重
    pub(crate) const W_REG: i32 = 400;
    pub(crate) const W_MED: i32 = 500;
    pub(crate) const W_SEMI: i32 = 600;
    pub(crate) const W_BOLD: i32 = 700;
}

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------
#[derive(Clone, Copy)]
pub(crate) struct Theme {
    // ---- 新语义令牌 ----
    /// 整窗底
    pub(crate) bg: (u8, u8, u8),
    /// 侧栏 / 设置侧栏底
    pub(crate) side: (u8, u8, u8),
    /// 卡片 / 播放栏 / 搜索框底
    pub(crate) panel: (u8, u8, u8),
    /// 次级面板（分段控件底、内部卡片）
    pub(crate) panel2: (u8, u8, u8),
    /// 悬停叠层（ARGB）
    pub(crate) hover_a: u32,
    /// 选中 / 激活叠层（ARGB）
    pub(crate) active_a: u32,
    /// 1px 分割线（ARGB）
    pub(crate) line_a: u32,
    /// 强一档描边（ARGB）
    pub(crate) line2_a: u32,
    pub(crate) t1: (u8, u8, u8),
    pub(crate) t2: (u8, u8, u8),
    pub(crate) t3: (u8, u8, u8),
    pub(crate) accent: (u8, u8, u8),
    pub(crate) accent2: (u8, u8, u8),
    /// 强调色大色块（按钮 / 开关 / 分段激活）填充的两端
    pub(crate) accent_fill: (u8, u8, u8),
    pub(crate) accent_fill2: (u8, u8, u8),
    /// 强调色作为小文字 / 小图标时的可读变体（按深浅主题校正）
    pub(crate) accent_text: (u8, u8, u8),
    pub(crate) accent_soft: u32,
    pub(crate) on_accent: (u8, u8, u8),
    /// 卡片渐变两端（上亮下暗）
    pub(crate) card_top: (u8, u8, u8),
    pub(crate) card_bottom: (u8, u8, u8),
    /// 控件边界（开关关闭态轨道、分段外框、输入框）：比 `line` 强一档
    pub(crate) ctrl_line: (u8, u8, u8),
    /// 无封面占位统一底色（不再按索引取彩色渐变）
    pub(crate) cover_empty: (u8, u8, u8),
    /// 强调色投影（Logo / 播放键）
    pub(crate) shadow_accent: (u8, u8, u8),
    pub(crate) shadow_rgb: (u8, u8, u8),
    pub(crate) shadow_a: u8,
    pub(crate) scrim: u8,
    pub(crate) close_hover: (u8, u8, u8),
    pub(crate) chip_a: u8,

    // ---- 语义令牌之外仍然独立的几项 ----
    /// 滚动条滑块（空闲 / 悬停）：与任何文字色都不同，单独一组。
    pub(crate) scroll: (u8, u8, u8),
    pub(crate) scroll_hot: (u8, u8, u8),
    /// 叠层墨色：`hov()` 在底色上叠 hover / 分隔线时用（深色叠白、浅色叠黑）。
    pub(crate) ink: (u8, u8, u8),
    /// 沉浸页压暗底色（深色压黑、浅色压白）。
    pub(crate) scrim_rgb: (u8, u8, u8),
}

pub(crate) static DARK_T: Theme = Theme {
    bg: (0x0B, 0x0C, 0x11),
    side: (0x0D, 0x0F, 0x16),
    panel: (0x14, 0x17, 0x21),
    panel2: (0x1B, 0x1F, 0x2B),
    hover_a: argb(20, 255, 255, 255),
    active_a: argb(33, 255, 255, 255),
    line_a: argb(24, 255, 255, 255),
    line2_a: argb(44, 255, 255, 255),
    t1: (0xF6, 0xF7, 0xFB),
    t2: (0xB8, 0xBE, 0xCE),
    t3: (0x85, 0x8D, 0xA1),
    accent: (0x7C, 0x5C, 0xFF),
    accent2: (0x3E, 0xC8, 0xC4),
    accent_fill: (0x7E, 0x5F, 0xFF),
    accent_fill2: (0x3E, 0xC8, 0xC4),
    accent_text: (0x99, 0x80, 0xFF),
    accent_soft: argb(36, 0x7C, 0x5C, 0xFF),
    on_accent: (0x0B, 0x0C, 0x11),
    card_top: (0x19, 0x1D, 0x29),
    card_bottom: (0x12, 0x15, 0x1E),
    ctrl_line: (0x3A, 0x3F, 0x4F),
    cover_empty: (0x2A, 0x2F, 0x3B),
    shadow_accent: (0x7C, 0x5C, 0xFF),
    shadow_rgb: (0, 0, 0),
    shadow_a: 46,
    scrim: 160,
    close_hover: (0xE0, 0x48, 0x3C),
    chip_a: 12,

    scroll: (0x4A, 0x4D, 0x5C),
    scroll_hot: (0x6C, 0x70, 0x82),
    ink: (255, 255, 255),
    scrim_rgb: (0, 0, 0),
};

pub(crate) static LIGHT_T: Theme = Theme {
    bg: (0xF2, 0xF4, 0xF8),
    side: (0xFF, 0xFF, 0xFF),
    panel: (0xFF, 0xFF, 0xFF),
    panel2: (0xEC, 0xEF, 0xF5),
    hover_a: argb(15, 20, 22, 32),
    active_a: argb(27, 20, 22, 32),
    line_a: argb(24, 20, 22, 32),
    line2_a: argb(44, 20, 22, 32),
    t1: (0x14, 0x16, 0x1D),
    t2: (0x4E, 0x54, 0x66),
    t3: (0x60, 0x68, 0x7C),
    accent: (0x7C, 0x5C, 0xFF),
    accent2: (0x3E, 0xC8, 0xC4),
    accent_fill: (0x7E, 0x5F, 0xFF),
    accent_fill2: (0x3E, 0xC8, 0xC4),
    accent_text: (0x63, 0x49, 0xCB),
    accent_soft: argb(36, 0x7C, 0x5C, 0xFF),
    on_accent: (0x0B, 0x0C, 0x11),
    card_top: (0xFF, 0xFF, 0xFF),
    card_bottom: (0xFA, 0xFB, 0xFE),
    ctrl_line: (0xB4, 0xB9, 0xC4),
    cover_empty: (0xD8, 0xDD, 0xE5),
    shadow_accent: (0x7C, 0x5C, 0xFF),
    shadow_rgb: (0, 0, 0),
    shadow_a: 26,
    scrim: 184,
    close_hover: (0xE0, 0x48, 0x3C),
    chip_a: 8,

    scroll: (0xC4, 0xCA, 0xD2),
    scroll_hot: (0x9A, 0xA2, 0xB0),
    ink: (0, 0, 0),
    scrim_rgb: (255, 255, 255),
};

pub(crate) static DARK_MODE: AtomicBool = AtomicBool::new(true);
/// 强调色索引：0 星云紫（默认）/ 1 青 / 2 蓝 / 3 橙 / 4 粉
pub(crate) static ACCENT_IDX: AtomicU8 = AtomicU8::new(0);
/// 一组强调色的完整语义：
/// - `main` / `second`：品牌色（图标点缀、进度条、竖条、Hero 渐变）
/// - `fill` / `fill2`：大色块填充（主按钮、开关、分段激活），与 `on_fill` 保证 ≥ 4.5:1
/// - `text_dark` / `text_light`：作为小文字 / 小图标时的可读变体（已按深浅主题校正 ≥ 4.5:1）
#[derive(Clone, Copy)]
pub(crate) struct AccentSpec {
    pub(crate) main: (u8, u8, u8),
    pub(crate) second: (u8, u8, u8),
    pub(crate) fill: (u8, u8, u8),
    pub(crate) fill2: (u8, u8, u8),
    pub(crate) on_fill: (u8, u8, u8),
    pub(crate) text_dark: (u8, u8, u8),
    pub(crate) text_light: (u8, u8, u8),
}

/// 5 组强调色语义表：0 星云紫（默认）/ 1 青 / 2 蓝 / 3 橙 / 4 粉。
/// 所有亮色强调都用深墨色文字压在色块上（现代高分屏按钮的常见做法），
/// 小文字/图标则用按主题校正过的 `text_dark` / `text_light`。
pub(crate) const ACCENTS: [AccentSpec; 5] = [
    AccentSpec {
        main: (0x7C, 0x5C, 0xFF), second: (0x3E, 0xC8, 0xC4),
        fill: (0x7E, 0x5F, 0xFF), fill2: (0x3E, 0xC8, 0xC4),
        on_fill: (0x0B, 0x0C, 0x11),
        text_dark: (0x99, 0x80, 0xFF), text_light: (0x63, 0x49, 0xCB),
    },
    AccentSpec {
        main: (0x3E, 0xC8, 0xC4), second: (0x7C, 0x5C, 0xFF),
        fill: (0x3E, 0xC8, 0xC4), fill2: (0x7E, 0x5F, 0xFF),
        on_fill: (0x0B, 0x0C, 0x11),
        text_dark: (0x3E, 0xC8, 0xC4), text_light: (0x23, 0x70, 0x6E),
    },
    AccentSpec {
        main: (0x5B, 0x8D, 0xEF), second: (0x5C, 0xC8, 0xE8),
        fill: (0x5B, 0x8D, 0xEF), fill2: (0x5C, 0xC8, 0xE8),
        on_fill: (0x0B, 0x0C, 0x11),
        text_dark: (0x69, 0x97, 0xF0), text_light: (0x3F, 0x61, 0xA5),
    },
    AccentSpec {
        main: (0xE0, 0x79, 0x4E), second: (0xE8, 0xA2, 0x5C),
        fill: (0xE0, 0x79, 0x4E), fill2: (0xE8, 0xA2, 0x5C),
        on_fill: (0x0B, 0x0C, 0x11),
        text_dark: (0xE1, 0x7C, 0x51), text_light: (0x95, 0x50, 0x34),
    },
    AccentSpec {
        main: (0xE3, 0x6F, 0xA8), second: (0xA5, 0x6B, 0xFF),
        fill: (0xE3, 0x6F, 0xA8), fill2: (0xA5, 0x6B, 0xFF),
        on_fill: (0x0B, 0x0C, 0x11),
        text_dark: (0xE3, 0x71, 0xA9), text_light: (0x96, 0x49, 0x6F),
    },
];

/// 歌单 5 色主题色（与原型 `playlistToneList()` 一致），新建时按数量循环。
pub(crate) const PLAYLIST_TONES: [(u8, u8, u8); 5] = [
    (0xA8, 0xCB, 0xD7),
    (0xAF, 0xC4, 0x90),
    (0xDF, 0xB3, 0x91),
    (0xC2, 0xAE, 0xCD),
    (0xD9, 0xC9, 0x86),
];

/// 歌单粉彩色块上的前景（深墨色）：白图标在粉彩底上只有约 1.7:1，墨色约 8–10:1。
pub(crate) const PLAYLIST_INK: (u8, u8, u8) = (0x1B, 0x1F, 0x2B);

pub(crate) fn g_playlist_ink() -> u32 { ga(255, PLAYLIST_INK) }

pub(crate) fn playlist_tone(i: u8) -> (u8, u8, u8) {
    PLAYLIST_TONES[(i as usize) % PLAYLIST_TONES.len()]
}

pub(crate) fn g_playlist_tone(i: u8) -> u32 {
    ga(255, playlist_tone(i))
}

/// 按 (深浅主题, 强调色下标) 构造完整调色板：纯函数，th() 与单测共用。
pub(crate) fn themed(dark: bool, accent_idx: usize) -> Theme {
    let mut t = if dark { DARK_T } else { LIGHT_T };
    let sp = &ACCENTS[accent_idx.min(ACCENTS.len() - 1)];
    t.accent = sp.main;
    t.accent2 = sp.second;
    t.accent_fill = sp.fill;
    t.accent_fill2 = sp.fill2;
    t.on_accent = sp.on_fill;
    t.accent_text = if dark { sp.text_dark } else { sp.text_light };
    t.accent_soft = argb(36, sp.main.0, sp.main.1, sp.main.2);
    t.shadow_accent = sp.main;
    t
}

/// 当前调色板。按值返回，调用方照常用 `th().xxx`。
pub(crate) fn th() -> Theme {
    themed(DARK_MODE.load(Ordering::Relaxed), ACCENT_IDX.load(Ordering::Relaxed) as usize)
}

/// 两色混合（GDI 文字无 alpha，淡色只能混进底色）。
pub(crate) fn blend(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

pub(crate) fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

pub(crate) fn set_dark(v: bool) {
    DARK_MODE.store(v, Ordering::Relaxed);
}

pub(crate) fn set_accent(i: u8) {
    ACCENT_IDX.store(i.min((ACCENTS.len() - 1) as u8), Ordering::Relaxed);
}

/// 封面占位渐变：与设计稿的 8 组线性渐变一一对应。
type GradEnds = ((u8, u8, u8), (u8, u8, u8));
pub(crate) const COVER_GRADS: [GradEnds; 8] = [
    ((0xC8, 0x7A, 0x62), (0x5B, 0x33, 0x45)),
    ((0x5D, 0x86, 0xB8), (0x24, 0x36, 0x54)),
    ((0x8B, 0x6F, 0xD8), (0x36, 0x26, 0x5C)),
    ((0x4E, 0xAF, 0xA8), (0x1B, 0x40, 0x4A)),
    ((0xC8, 0xA5, 0x6A), (0x54, 0x3E, 0x2A)),
    ((0xBE, 0x69, 0x92), (0x4A, 0x25, 0x44)),
    ((0x6E, 0x8F, 0xD8), (0x26, 0x31, 0x58)),
    ((0x8E, 0x95, 0xAD), (0x32, 0x36, 0x49)),
];

/// GDI COLORREF (0x00BBGGRR).
pub(crate) fn rgb(c: (u8, u8, u8)) -> u32 {
    ((c.2 as u32) << 16) | ((c.1 as u32) << 8) | c.0 as u32
}

/// GDI+ ARGB.
pub(crate) fn ga(a: u8, c: (u8, u8, u8)) -> u32 {
    argb(a, c.0, c.1, c.2)
}

// ---- GDI+ 填充 / 描边出口（ARGB） ---------------------------------------------

pub(crate) fn g_side() -> u32 { ga(255, th().side) }
/// 整窗主区底色（设置页主区等）
pub(crate) fn g_bg() -> u32 { ga(255, th().bg) }
/// 面板底：卡片、底栏、搜索框、队列弹窗全部用它，不再区分 `g_menu`。
pub(crate) fn g_panel() -> u32 { ga(255, th().panel) }
pub(crate) fn g_panel2() -> u32 { ga(255, th().panel2) }
/// 卡片渐变的两端（上亮下暗），用于 `widgets::card` 给面板加一点体积感。
pub(crate) fn g_card_top() -> u32 { ga(255, th().card_top) }
pub(crate) fn g_card_bottom() -> u32 { ga(255, th().card_bottom) }
pub(crate) fn g_text() -> u32 { ga(255, th().t1) }
pub(crate) fn g_text2() -> u32 { ga(255, th().t2) }
pub(crate) fn g_mute() -> u32 { ga(255, th().t3) }
/// 品牌强调色：进度条、竖条、平衡器等装饰性图元。
pub(crate) fn g_accent() -> u32 { ga(255, th().accent) }
pub(crate) fn g_accent2() -> u32 { ga(255, th().accent2) }
/// 大色块填充（主按钮 / 开关 / 分段激活），与 `g_on_accent()` 保证对比度。
pub(crate) fn g_accent_fill() -> u32 { ga(255, th().accent_fill) }
pub(crate) fn g_accent_fill2() -> u32 { ga(255, th().accent_fill2) }
/// 中性表面上的强调色小图标 / 描边请用这个可读变体。
pub(crate) fn g_accent_text() -> u32 { ga(255, th().accent_text) }
pub(crate) fn g_ctrl_line() -> u32 { ga(255, th().ctrl_line) }

/// 无封面占位统一灰色底（GDI+ ARGB）；所有空封面一律用它，不再用彩色渐变。
pub(crate) fn g_cover_empty() -> u32 { ga(255, th().cover_empty) }
pub(crate) fn g_on_accent() -> u32 { ga(255, th().on_accent) }
pub(crate) fn g_line() -> u32 { th().line_a }
pub(crate) fn g_line2() -> u32 { th().line2_a }
pub(crate) fn g_hover_bg() -> u32 { th().hover_a }
pub(crate) fn g_sel_bg() -> u32 { th().active_a }

// ---- GDI 文字色出口（COLORREF） ----------------------------------------------

/// 整窗底色（COLORREF）：窗口擦背景、沉浸页铺底用。
pub(crate) fn c_bg() -> u32 { rgb(th().bg) }

pub(crate) fn c_text() -> u32 { rgb(th().t1) }

pub(crate) fn c_text2() -> u32 { rgb(th().t2) }

pub(crate) fn c_mute() -> u32 { rgb(th().t3) }

/// 中性表面上的强调色小文字请用可读变体（已按深浅主题校正 ≥ 4.5:1）。
pub(crate) fn c_accent_text() -> u32 { rgb(th().accent_text) }

/// GDI 文字用的主色上的前景（COLORREF）。
pub(crate) fn c_on_accent() -> u32 { rgb(th().on_accent) }

/// 渐变底（首页 Hero / 详情 Banner）上的主文字（COLORREF）。
///
/// **必须**用 COLORREF：这两处底色是渐变，文字只能纯白。
/// 传 `ga(255, (255,255,255))` 会被 `SetTextColor` 当成 `0xFFFFFF` BGR → 渲染成纯黑。
pub(crate) fn c_on_grad() -> u32 { rgb((255, 255, 255)) }

/// 渐变底上的次级文字（COLORREF）：白按 `keep` 比例与给定中点色预混。
/// GDI 文字没有 alpha，只能把白混进底色；中点必须传**实际绘制的渐变中点**，
/// 否则详情 Banner 用封面渐变时会拿到错误的底色（青色底上混出紫调灰字）。
pub(crate) fn on_grad_soft_rgb(mid: (u8, u8, u8), keep: f32) -> (u8, u8, u8) {
    blend(mid, (255, 255, 255), keep)
}

pub(crate) fn c_on_grad_soft_of(mid: (u8, u8, u8), keep: f32) -> u32 {
    rgb(on_grad_soft_rgb(mid, keep))
}

/// 图标版渐变底柔色（GDI+ ARGB，alpha 被图标字体忽略，只取 RGB）。
pub(crate) fn g_on_grad_soft_of(mid: (u8, u8, u8), keep: f32) -> u32 {
    ga(255, on_grad_soft_rgb(mid, keep))
}

/// 两色渐变的中间色：用于文字预混与压暗强度估算。
pub(crate) fn grad_mid(a: (u8, u8, u8), b: (u8, u8, u8)) -> (u8, u8, u8) {
    blend(a, b, 0.5)
}

/// translucent ink overlay (hover / pressed / dividers)
pub(crate) fn hov(a: u8) -> u32 {
    let ink = th().ink;
    argb(a, ink.0, ink.1, ink.2)
}

/// 通用控件底盘的唯一出口。
pub(crate) fn control_fill(hover: bool, press: bool) -> u32 {
    if press { th().active_a } else if hover { th().hover_a } else { 0 }
}

/// 关闭键专用红色（悬停 / 按下）。
pub(crate) fn close_fill(hover: bool, press: bool) -> u32 {
    if press || hover { ga(255, th().close_hover) } else { 0 }
}

pub(crate) fn shadow_col() -> u32 {
    argb(th().shadow_a, th().shadow_rgb.0, th().shadow_rgb.1, th().shadow_rgb.2)
}

/// 把带 alpha 的叠加色合成到不透明底色上，返回 ARGB（alpha=255）。
/// 封面遮罩环需要与所在行/卡片的实际底色完全一致，才能把锯齿边缘“盖干净”。
pub(crate) fn compose(base: (u8, u8, u8), over: u32) -> u32 {
    let a = (over >> 24) & 0xFF;
    if a == 0 {
        return ga(255, base);
    }
    let mix = |c: u8, o: u32| -> u8 {
        ((c as u32 * (255 - a) + o * a + 127) / 255) as u8
    };
    let r = mix(base.0, (over >> 16) & 0xFF);
    let g = mix(base.1, (over >> 8) & 0xFF);
    let b = mix(base.2, over & 0xFF);
    argb(255, r, g, b)
}

/// 列表行 / 卡片在悬停、选中后的实际表面色（用于封面遮罩环）。
/// `k` 是 hover 淡入进度：行底按 `hover_mix` 淡入时，环色必须同步缩放，
/// 否则过渡途中环比行底偏亮/偏暗。
pub(crate) fn g_row_surface_mix(hover: bool, picked: bool, held: bool, k: f32) -> u32 {
    let over = if held || picked {
        th().active_a
    } else if hover {
        let h = th().hover_a;
        let a = (((h >> 24) & 0xFF) as f32 * k.clamp(0.0, 1.0)) as u32;
        (h & 0x00FF_FFFF) | (a << 24)
    } else {
        0
    };
    compose(th().bg, over)
}

/// 面板内部行（队列小窗）的表面色。
pub(crate) fn g_panel_surface_mix(hover: bool, picked: bool, held: bool, k: f32) -> u32 {
    let over = if held || picked {
        th().active_a
    } else if hover {
        let h = th().hover_a;
        let a = (((h >> 24) & 0xFF) as f32 * k.clamp(0.0, 1.0)) as u32;
        (h & 0x00FF_FFFF) | (a << 24)
    } else {
        0
    };
    compose(th().panel, over)
}

/// 卡片渐变中点的表面色：搜索卡、底栏等渐变容器上的封面遮罩环用它。
pub(crate) fn g_card_mid() -> u32 {
    let t = th();
    ga(255, blend(t.card_top, t.card_bottom, 0.5))
}

/// 搜索框胶囊与原生 EDIT 必须共用同一个填充色，否则控件边缘会露出接缝。
pub(crate) fn search_bg() -> (u8, u8, u8) {
    th().panel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theming_is_consistent() {
        assert_ne!(DARK_T.bg, LIGHT_T.bg);
        assert_ne!(DARK_T.t1, LIGHT_T.t1);
        // 强调色在两种主题下都应可辨认
        assert!(DARK_T.accent.0 as u16 + DARK_T.accent.1 as u16 + DARK_T.accent.2 as u16 > 300);
    }

    #[test]
    fn text_contrast_meets_readability_targets() {
        fn lum(c: (u8, u8, u8)) -> f32 {
            let f = |v: u8| {
                let s = v as f32 / 255.0;
                if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
        }
        let ratio = |fg: (u8, u8, u8), bg: (u8, u8, u8)| {
            let (a, b) = (lum(fg), lum(bg));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        let unpack = |c: u32| -> (u8, u8, u8) {
            (((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8)
        };
        // 5 组强调色 × 深浅主题：正文、弱文字、强调色文字（含 accent_soft 叠层）、
        // 大色块上的前景都要达标；旧测试只覆盖默认主题的 t2/t3 对 bg/panel。
        for dark in [true, false] {
            for i in 0..ACCENTS.len() {
                let t = themed(dark, i);
                assert!(ratio(t.t2, t.bg) >= 5.0, "dark={dark} acc={i} t2 on bg");
                for surf in [t.bg, t.panel, t.panel2] {
                    assert!(ratio(t.t3, surf) >= 4.5,
                        "dark={dark} acc={i} t3 on {surf:?}: {}", ratio(t.t3, surf));
                    assert!(ratio(t.accent_text, surf) >= 4.5,
                        "dark={dark} acc={i} accent_text on {surf:?}: {}", ratio(t.accent_text, surf));
                    let soft = unpack(compose(surf, t.accent_soft));
                    assert!(ratio(t.accent_text, soft) >= 4.5,
                        "dark={dark} acc={i} accent_text on accent_soft/{surf:?}: {}",
                        ratio(t.accent_text, soft));
                }
                assert!(ratio(t.on_accent, t.accent_fill) >= 4.5,
                    "dark={dark} acc={i} on_accent on fill: {}", ratio(t.on_accent, t.accent_fill));
                assert!(ratio(t.on_accent, t.accent_fill2) >= 4.5,
                    "dark={dark} acc={i} on_accent on fill2: {}", ratio(t.on_accent, t.accent_fill2));
                // 控件边界与卡片表面至少可辨（不再淡到看不见）
                assert!(ratio(t.card_top, t.bg) >= 1.08,
                    "dark={dark} acc={i} card top blends into bg");
                assert!(ratio(t.ctrl_line, t.panel) >= 1.5,
                    "dark={dark} acc={i} ctrl_line too faint: {}",
                    ratio(t.ctrl_line, t.panel));
            }
        }
    }

    #[test]
    fn playlist_tone_ink_is_readable_on_every_tone() {
        fn lum(c: (u8, u8, u8)) -> f32 {
            let f = |v: u8| {
                let s = v as f32 / 255.0;
                if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
        }
        for tone in PLAYLIST_TONES {
            let (a, b) = (lum(PLAYLIST_INK), lum(tone));
            let r = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(r >= 4.5, "playlist ink on {tone:?}: {r}");
        }
    }
}
