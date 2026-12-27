//! 阴影唯一出口：预渲染九宫格阴影贴图 + 拉伸绘制。
//!
//! 旧实现 `gfx::soft_shadow` 用 3~6 层实心圆角矩形叠出"阴影"，每层都有硬边界，
//! 浅色底上就是一圈一圈的脏灰台阶。这里改成启动时生成一张带 alpha 的贴图：
//! 像素强度按到圆角矩形的有符号距离计算，再用 smoothstep 渐隐；绘制时九宫格
//! 拉伸，四个角保持原尺寸，所以任何长宽比（细长底栏 / 方形封面 / 圆形按钮）
//! 的阴影厚度和圆角都一致。
//!
//! 内存：每张 72×72×4 ≈ 20KB，按 (主题, 级别, 圆角[, 强调投影颜色/强度]) 懒生成。
//! 黑色阴影组合不超过约 12 张；强调色投影只用于 Logo 与播放键（5 色 × 2 主题 = 10 张），
//! 缓存硬上限 64 张（理论最大约 1.3MB），命中上限后不再生成而不是逐出正在被 GDI+ 引用的位图。

use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr;
use winapi::ctypes::c_void;
use crate::render::gfx::{GdipCreateBitmapFromScan0, GdipDrawImageRectRect};
use crate::theme::{is_dark, shadow_col, th};

/// 与 GDI+ 的 PixelFormat32bppARGB 对应（10 | 32<<8）
const PF_ARGB: i32 = 0x200A;
const TEX: usize = 72;
const PAD: f32 = 20.0;
const INNER: f32 = 32.0; // TEX - 2 * PAD
const UNIT_PIXEL: i32 = 2;
/// 缓存硬上限：正常情况下最多约 22 张（黑阴影 + 5 色强调投影），留足余量。
const CACHE_MAX: usize = 64;

/// 阴影级别。Card 用于卡片 / 按钮 / 菜单，Raised 用于底栏 / 沉浸页大封面。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    Card,
    Raised,
}

/// 缓存键：(dark, level, radius, r, g, b, a_max)
type CacheKey = (u8, u8, u8, u8, u8, u8, u8);

thread_local! {
    /// key = (dark, level, radius, r, g, b, a_max)，value = GDI+ Bitmap*
    static CACHE: RefCell<HashMap<CacheKey, *mut c_void>> =
        RefCell::new(HashMap::new());
}

/// 强调色投影：`((r,g,b), 峰值 alpha)`；`None` 走主题黑色阴影。
type Tint = Option<((u8, u8, u8), u8)>;

/// 圆角矩形的 signed distance：内部为负，边界为 0，向外为正。
#[inline]
fn rounded_sdf(px: f32, py: f32, half: f32, r: f32) -> f32 {
    let qx = px.abs() - (half - r);
    let qy = py.abs() - (half - r);
    let outside = (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// 生成一张阴影贴图。缓冲区交给 GDI+ 直接持有（进程级缓存，不释放）。
unsafe fn make_texture(radius: f32, level: Level, tint: Tint) -> *mut c_void {
    let dark = is_dark();
    let theme = th();
    let (cr, cg, cb, a_max) = if let Some((c, a)) = tint {
        (c.0, c.1, c.2, a)
    } else {
        // 主题里已有的 shadow_a / shadow_rgb 是唯一的黑色阴影颜色来源
        let theme_a = (shadow_col() >> 24) as u8;
        let (tr, tg, tb) = theme.shadow_rgb;
        // 浅色底上纯黑会发青脏，往暖灰拉一半；深色底保持纯黑
        let (cr, cg, cb) = if dark {
            (tr, tg, tb)
        } else {
            (
                ((tr as u16 + 56) / 2) as u8,
                ((tg as u16 + 50) / 2) as u8,
                ((tb as u16 + 46) / 2) as u8,
            )
        };
        let a_max = (theme_a as u16 * if level == Level::Raised { 3 } else { 2 }).min(255) as u8;
        (cr, cg, cb, a_max)
    };
    let r = radius.clamp(0.0, INNER * 0.5);
    let half = INNER * 0.5;

    // 用 u32 缓冲保证 4 字节对齐（32bpp 位图），一个像素一次写入
    let mut buf = vec![0u32; TEX * TEX];
    for y in 0..TEX {
        let py = y as f32 + 0.5 - TEX as f32 * 0.5;
        for x in 0..TEX {
            let px = x as f32 + 0.5 - TEX as f32 * 0.5;
            let d = rounded_sdf(px, py, half, r);
            let t = (1.0 - d / PAD).clamp(0.0, 1.0);
            // smoothstep：边界处导数为 0，不会出现硬切边
            let a = (a_max as f32 * t * t * (3.0 - 2.0 * t)).round() as u8;
            buf[y * TEX + x] = ((a as u32) << 24)
                | ((cr as u32) << 16) | ((cg as u32) << 8) | (cb as u32);
        }
    }
    let pixels = Box::into_raw(buf.into_boxed_slice());
    let mut bmp: *mut c_void = ptr::null_mut();
    if GdipCreateBitmapFromScan0(
        TEX as i32,
        TEX as i32,
        (TEX * 4) as i32,
        PF_ARGB,
        pixels as *mut u8,
        &mut bmp,
    ) != 0 || bmp.is_null()
    {
        // 构造失败时 GDI+ 不会接管缓冲区，交还给 Box 释放，避免每次失败泄漏一块像素。
        drop(Box::from_raw(pixels));
        return ptr::null_mut();
    }
    bmp
}

unsafe fn texture(radius: f32, level: Level, tint: Tint) -> *mut c_void {
    let (tr, tg, tb, ta) = tint.map(|(c, a)| (c.0, c.1, c.2, a)).unwrap_or((0, 0, 0, 0));
    let key = (
        if is_dark() { 1 } else { 0 },
        if level == Level::Raised { 1 } else { 0 },
        radius.round().clamp(0.0, 255.0) as u8,
        tr, tg, tb, ta,
    );
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(&b) = c.get(&key) {
            return b;
        }
        if c.len() >= CACHE_MAX {
            return ptr::null_mut();
        }
        let b = make_texture(radius, level, tint);
        c.insert(key, b);
        b
    })
}

/// 在 `rect` 周围画主题色（黑 / 暖灰）阴影。四个角按原尺寸贴图，四条边拉伸；
/// 中心块完全被内容覆盖，直接跳过（少一次 blit）。
pub(crate) unsafe fn elevate(
    g: *mut c_void,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    level: Level,
) {
    elevate_impl(g, x, y, w, h, radius, level, None);
}

/// 强调色投影：只给小面积的 Logo 与播放键用（设计稿 `rgba(124,92,255,.3/.35)`）。
/// 颜色跟随当前强调色（`theme::shadow_accent`），不写死紫色。
pub(crate) unsafe fn elevate_accent(
    g: *mut c_void,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    max_a: u8,
) {
    elevate_impl(g, x, y, w, h, radius, Level::Card,
                 Some((th().shadow_accent, max_a)));
}

#[allow(clippy::too_many_arguments)]
unsafe fn elevate_impl(
    g: *mut c_void,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    level: Level,
    tint: Tint,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let bmp = texture(radius, level, tint);
    if bmp.is_null() {
        return;
    }
    let dx = x - PAD;
    let dy = y - PAD;
    let tx = [dx, dx + PAD, dx + PAD + w, dx + PAD + w + PAD];
    let ty = [dy, dy + PAD, dy + PAD + h, dy + PAD + h + PAD];
    let s = [0.0f32, PAD, TEX as f32 - PAD, TEX as f32];
    for i in 0..3 {
        for j in 0..3 {
            if i == 1 && j == 1 {
                continue;
            }
            let dw = tx[i + 1] - tx[i];
            let dh = ty[j + 1] - ty[j];
            if dw <= 0.0 || dh <= 0.0 {
                continue;
            }
            GdipDrawImageRectRect(
                g, bmp, tx[i], ty[j], dw, dh, s[i], s[j],
                s[i + 1] - s[i], s[j + 1] - s[j], UNIT_PIXEL,
                ptr::null_mut(), ptr::null_mut(), ptr::null_mut(),
            );
        }
    }
    // 阴影属于 GDI+ 内容：由下一次画文字时的 flush_gp 统一落盘，不在这里逐个 flush
}
