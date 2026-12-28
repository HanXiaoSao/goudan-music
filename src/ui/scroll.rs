//! 滚动：视口裁剪 + 滚动条的唯一出口。
//!
//! 页面只负责算「内容画在哪」，这里负责两件横切的事：
//! 1. 只让落在视口里的那部分显示出来（GDI 文字与 GDI+ 图形一起裁）；
//! 2. 右缘那根 6px 的比例滑块。
//!
//! 裁剪必须成对：`main_clip` 返回的 token 原样交给 `clip_end`。
use winapi::ctypes::c_void;
use winapi::shared::windef::HDC;
use crate::layout::Layout;
use crate::render::gfx::{clip_begin, fill_round};
use crate::theme::ga;

/// 滚动条热区宽度：滑块本体 6px，命中带向两侧各放宽，便于抓取。
pub(crate) const HIT_W: f32 = 10.0;

/// 滚动条几何：绘制、悬停判定与拖拽命中共用同一份。
#[derive(Clone, Copy)]
pub(crate) struct BarGeom {
    pub(crate) track_x: f32,
    pub(crate) top: f32,
    pub(crate) view_h: f32,
    pub(crate) thumb_y: f32,
    pub(crate) thumb_h: f32,
    pub(crate) max: f32,
}

/// 内容溢出时返回滑块几何；不溢出返回 None（此时不画、不命中）。
pub(crate) fn geom(track_x: f32, top: f32, view_h: f32,
                   scroll: f32, max: f32, content: f32) -> Option<BarGeom> {
    if max <= 0.5 || content <= view_h + 1.0 || view_h <= 0.0 {
        return None;
    }
    let ratio = (view_h / content).clamp(0.06, 1.0);
    let thumb = (view_h * ratio).max(36.0);
    let travel = (view_h - thumb).max(1.0);
    let y = top + travel * (scroll / max).clamp(0.0, 1.0);
    Some(BarGeom { track_x, top, view_h, thumb_y: y, thumb_h: thumb, max })
}

/// 命中带是否落在滚动条附近（`track_x` 是 8px 滑块左缘，中心 track_x + 4，
/// 左右各 5px 即 10px 热区；纵向在视口内）。
pub(crate) fn hit_zone(g: &BarGeom, x: f32, y: f32) -> bool {
    (x - (g.track_x + 4.0)).abs() <= HIT_W * 0.5
        && y >= g.top - 2.0 && y <= g.top + g.view_h + 2.0
}

/// 拖拽：把滑块中心放到 `y`，返回对应的滚动位置（已钳制 0..=max）。
pub(crate) fn scroll_for_y(g: &BarGeom, y: f32) -> f32 {
    let travel = (g.view_h - g.thumb_h).max(1.0);
    let p = ((y - g.top - g.thumb_h * 0.5) / travel).clamp(0.0, 1.0);
    p * g.max
}

/// 点轨道翻页：目标点落在滑块上方/下方一屏。
pub(crate) fn page_for_y(g: &BarGeom, y: f32, cur: f32) -> f32 {
    if y < g.thumb_y {
        (cur - g.view_h * 0.9).clamp(0.0, g.max)
    } else if y > g.thumb_y + g.thumb_h {
        (cur + g.view_h * 0.9).clamp(0.0, g.max)
    } else {
        scroll_for_y(g, y)
    }
}

/// 主区内容的视口裁剪：左右各留 4 / 8px，给行高亮与卡片光晕一点余量。
/// 少写一处，滚动时文字就会爬到表头上去（§8.2 / §8.3）。
pub(crate) unsafe fn main_clip(g: *mut c_void, hdc: HDC, l: &Layout,
                               top: f32, h: f32) -> (i32, u32) {
    clip_begin(g, hdc, l.main_x - 4.0, top, l.main_w + 8.0, h)
}

/// 8px 圆角滑块（原型 v2 `::-webkit-scrollbar{width:8px}`、thumb r4），贴内容区右缘。
/// 没有轨道底色；内容溢出才出现，悬停时加深（`hover` 由 mousemove 写进 State）。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn bar(g: *mut c_void, l: &Layout, top: f32, view_h: f32,
                         scroll: f32, max: f32, content: f32, fade: f32, hover: bool) {
    bar_at(g, l.main_x + l.main_w - 8.0, top, view_h, scroll, max, content, fade, hover);
}

/// 指定轨道 x 的滚动条（队列小窗等浮层画在自身面板内，不能贴整窗右缘）。
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn bar_at(g: *mut c_void, track_x: f32, top: f32, view_h: f32,
                            scroll: f32, max: f32, content: f32, fade: f32, hover: bool) {
    let Some(b) = geom(track_x, top, view_h, scroll, max, content) else { return };
    let f = fade.clamp(0.0, 1.0);
    // 空闲时也留一点存在感（alpha 160），滚动/悬停时拉满
    let a = 160 + (f * 95.0) as u8;
    let th = crate::theme::th();
    let col = if hover { ga(255, th.scroll_hot) } else { ga(a, th.scroll) };
    fill_round(g, b.track_x, b.thumb_y, 8.0, b.thumb_h, 4.0, col);
}
