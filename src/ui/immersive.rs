//! 沉浸播放页：模糊背景缓存 + 最新设计稿布局（左封面/控制/进度，右歌词）。
use std::ptr;
use std::sync::atomic::Ordering;
use winapi::ctypes::c_void;
use winapi::shared::windef::{HDC, HGDIOBJ, HBITMAP};
use winapi::um::wingdi::{CreateDIBSection, CreateCompatibleDC, DeleteDC, DeleteObject, SelectObject, SetStretchBltMode, StretchBlt, HALFTONE, BITMAPINFO, BI_RGB, DIB_RGB_COLORS, SRCCOPY};
use crate::audio::Audio;
use crate::layout::{rect_hit, Layout, LYR_SLOT};
use crate::render::cover::Cover;
use crate::render::elevate::{elevate, Level};
use crate::render::gfx::{COVER_PX, GdipCreateFromHDC, GdipDeleteGraphics, GdipDrawImageRectRect, GdipSetInterpolationMode, ellipsize, fill_rect_gdi_raw, fill_round, fill_round_grad, fill_round_grad_v, draw_icon, clip_begin, clip_end, label, text_center_y, text_w};
use crate::state::State;
use crate::theme::scale::*;
use crate::theme::{argb, blend, ga, rgb, th};
use crate::ui::icons::Icon;
use crate::ui::ids;
use crate::ui::Hit;

// ---------------------------------------------------------------------------
// Immersive background: the cover at 1/6 resolution, box-blurred three times
// and stretched over the window. A full-size artwork would cost megabytes; at
// 1/6 it is a fraction of that and, being blurred, indistinguishable.
// ---------------------------------------------------------------------------
pub(crate) struct ImmBg {
    pub(crate) dc: HDC,
    pub(crate) bmp: HBITMAP,
    pub(crate) old: HGDIOBJ,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) key: usize,
    /// 模糊后的封面主色（用于很淡的色调叠加）
    pub(crate) tint: (u8, u8, u8),
}

impl Default for ImmBg {
    fn default() -> Self {
        Self { dc: ptr::null_mut(), bmp: ptr::null_mut(), old: ptr::null_mut(), w: 0, h: 0, key: 0,
               tint: (0, 0, 0) }
    }
}

pub(crate) fn box_blur(src: &[u32], dst: &mut [u32], w: usize, h: usize, r: i32, horizontal: bool) {
    let n = (r * 2 + 1) as u32;
    if horizontal {
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let (mut a, mut rr, mut gg, mut bb) = (0u32, 0u32, 0u32, 0u32);
                for k in -r..=r {
                    let sx = (x as i32 + k).clamp(0, w as i32 - 1) as usize;
                    let c = src[row + sx];
                    bb += c & 0xFF;
                    gg += (c >> 8) & 0xFF;
                    rr += (c >> 16) & 0xFF;
                    a += (c >> 24) & 0xFF;
                }
                dst[row + x] = ((a / n) << 24) | ((rr / n) << 16) | ((gg / n) << 8) | (bb / n);
            }
        }
    } else {
        for y in 0..h {
            for x in 0..w {
                let (mut a, mut rr, mut gg, mut bb) = (0u32, 0u32, 0u32, 0u32);
                for k in -r..=r {
                    let sy = (y as i32 + k).clamp(0, h as i32 - 1) as usize;
                    let c = src[sy * w + x];
                    bb += c & 0xFF;
                    gg += (c >> 8) & 0xFF;
                    rr += (c >> 16) & 0xFF;
                    a += (c >> 24) & 0xFF;
                }
                dst[y * w + x] = ((a / n) << 24) | ((rr / n) << 16) | ((gg / n) << 8) | (bb / n);
            }
        }
    }
}

impl ImmBg {
    pub(crate) unsafe fn release(&mut self) {
        if !self.dc.is_null() {
            if !self.old.is_null() { SelectObject(self.dc, self.old); }
            if !self.bmp.is_null() { DeleteObject(self.bmp as HGDIOBJ); }
            DeleteDC(self.dc);
        }
        *self = Self::default();
    }

    pub(crate) unsafe fn ensure(&mut self, ref_dc: HDC, w: i32, h: i32, cover: Option<&Cover>) {
        let key = cover.map(|c| c.id).unwrap_or(0);
        if !self.dc.is_null() && self.w == w && self.h == h && self.key == key { return; }
        self.release();
        if w <= 0 || h <= 0 { return; }
        let dc = CreateCompatibleDC(ref_dc);
        if dc.is_null() { return; }
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of_val(&bmi.bmiHeader) as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut c_void = ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() { DeleteDC(dc); return; }
        let old = SelectObject(dc, bmp as HGDIOBJ);
        *self = ImmBg { dc, bmp, old, w, h, key, tint: (0, 0, 0) };

        // paint the cover into the small surface, then blur it in place
        if let Some(c) = cover {
            let mut g: *mut c_void = ptr::null_mut();
            if GdipCreateFromHDC(dc, &mut g) == 0 && !g.is_null() {
                GdipSetInterpolationMode(g, 7);
                let src = c.img;
                if !src.is_null() {
                    GdipDrawImageRectRect(g, src, 0.0, 0.0, w as f32, h as f32,
                        0.0, 0.0, COVER_PX as f32, COVER_PX as f32, 2,
                        ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
                }
                GdipDeleteGraphics(g);
            }
        } else {
            fill_rect_gdi_raw(dc, 0, 0, w, h, crate::theme::c_bg());
        }

        let n = (w as usize) * (h as usize);
        let mut buf: Vec<u32> = Vec::with_capacity(n);
        ptr::copy_nonoverlapping(bits as *const u32, buf.as_mut_ptr(), n);
        buf.set_len(n);
        let mut tmp = vec![0u32; n];
        let r = ((w as f32 * 0.07) as i32).clamp(6, 24);
        for _ in 0..3 {
            box_blur(&buf, &mut tmp, w as usize, h as usize, r, true);
            box_blur(&tmp, &mut buf, w as usize, h as usize, r, false);
        }
        ptr::copy_nonoverlapping(buf.as_ptr() as *const u8, bits as *mut u8, n * 4);
        // 统计平均色作为淡色调（BGRA 小端）
        if n > 0 {
            let (mut tr, mut tg, mut tb) = (0u64, 0u64, 0u64);
            for &c in &buf {
                tb += (c & 0xFF) as u64;
                tg += ((c >> 8) & 0xFF) as u64;
                tr += ((c >> 16) & 0xFF) as u64;
            }
            self.tint = ((tr / n as u64) as u8, (tg / n as u64) as u8, (tb / n as u64) as u8);
        }
    }

    pub(crate) unsafe fn paint(&self, dst: HDC, w: i32, h: i32) {
        if self.dc.is_null() { return; }
        // HALFTONE 双线性插值放大：比 COLORONCOLOR（最近邻）平滑，配合强模糊看不到像素块
        SetStretchBltMode(dst, HALFTONE);
        StretchBlt(dst, 0, 0, w, h, self.dc, 0, 0, self.w, self.h, SRCCOPY);
    }
}

// ---------------------------------------------------------------------------
// Immersive now-playing page
// ---------------------------------------------------------------------------
/// 字色：深色主题用纯白，浅色主题用 t1；再按「不透明度」混向页面底色。
fn ink(alpha: f32) -> u32 {
    let th = th();
    let fg = if crate::theme::is_dark() { (255u8, 255u8, 255u8) } else { th.t1 };
    let c = blend(th.bg, fg, alpha.clamp(0.0, 1.0));
    rgb(c)
}

/// 图标版本：`draw_icon` 要 GDI+ ARGB，不能传 `rgb()` 的 COLORREF（alpha 会是 0）。
fn ink_icon(alpha: f32) -> u32 {
    let th = th();
    let fg = if crate::theme::is_dark() { (255u8, 255u8, 255u8) } else { th.t1 };
    ga(255, blend(th.bg, fg, alpha.clamp(0.0, 1.0)))
}

pub(crate) unsafe fn draw_immersive(g: *mut c_void, hdc: HDC, bb: HDC, s: &State, a: &Audio,
                         l: &Layout, imm: &mut ImmBg) {
    let (w, h) = (l.w, l.h);
    let dark = crate::theme::is_dark();
    let cover = s.current.and_then(|ti| s.track_cover(ti));
    imm.ensure(bb, (w / 4.0) as i32, (h / 4.0) as i32, cover);
    let sc = crate::platform::ui_scale();
    imm.paint(bb, (w * sc).round() as i32, (h * sc).round() as i32);
    let th = th();
    fill_round(g, 0.0, 0.0, w, h, 0.0, argb(th.scrim, th.scrim_rgb.0, th.scrim_rgb.1, th.scrim_rgb.2));
    // 上下暗角：让中间歌词区更透气、顶栏与底部控件区更稳
    if dark {
        fill_round_grad_v(g, 0.0, 0.0, w, h * 0.34, 0.0, argb(86, 0, 0, 0), argb(0, 0, 0, 0));
        fill_round_grad_v(g, 0.0, h * 0.66, w, h * 0.34, 0.0, argb(0, 0, 0, 0), argb(96, 0, 0, 0));
    } else {
        fill_round_grad_v(g, 0.0, h * 0.66, w, h * 0.34, 0.0, argb(0, 255, 255, 255), argb(40, 255, 255, 255));
    }
    // 封面主色淡色调：避免强模糊后背景发灰发闷
    let (tr, tg, tb) = imm.tint;
    fill_round_grad(g, 0.0, 0.0, w, h, 0.0, argb(if dark { 30 } else { 18 }, tr, tg, tb),
                    argb(0, tr, tg, tb));

    // 左上返回（原型 v2 `.imm-close{left:18;top:16;34×34;radius:50%;border:1px solid rgba(255,255,255,.18)}`）
    let b = l.imm_back_btn();
    let bhot = s.hover_btn == ids::IMM_BACK;
    let (bfill, bborder, bicon) = if dark {
        (ga(if bhot { 51 } else { 26 }, (255, 255, 255)),
         ga(46, (255, 255, 255)), ink_icon(0.98))
    } else {
        (ga(if bhot { 150 } else { 140 }, (255, 255, 255)),
         ga(38, (20, 22, 32)), ga(255, th.t2))
    };
    fill_round(g, b.left as f32, b.top as f32, (b.right - b.left) as f32,
               (b.bottom - b.top) as f32, 17.0, bfill);
    crate::ui::widgets::stroke_round(g, b.left as f32, b.top as f32,
                                     (b.right - b.left) as f32, (b.bottom - b.top) as f32,
                                     17.0, bborder);
    draw_icon(g, hdc, Icon::ChevronLeft, (b.left + b.right) as f32 * 0.5,
              (b.top + b.bottom) as f32 * 0.5, 17.0, bicon);

    // 右下：歌词显示模式（圆形图标键，向上展开「原文 / 双语 / 翻译」列表）
    {
        let mb = l.imm_lyric_mode_btn();
        let mhot = s.hover_btn == ids::LYRIC_MODE || s.lyric_menu;
        let (mx, my) = (mb.left as f32, mb.top as f32);
        let (mw, mh) = ((mb.right - mb.left) as f32, (mb.bottom - mb.top) as f32);
        let (mfill, mborder, micon) = if dark {
            (ga(if mhot { 51 } else { 26 }, (255, 255, 255)),
             ga(46, (255, 255, 255)), ink_icon(0.98))
        } else {
            (ga(if mhot { 150 } else { 140 }, (255, 255, 255)),
             ga(38, (20, 22, 32)), ga(255, th.t2))
        };
        fill_round(g, mx, my, mw, mh, mw * 0.5, mfill);
        crate::ui::widgets::stroke_round(g, mx, my, mw, mh, mw * 0.5, mborder);
        draw_icon(g, hdc, Icon::Lyric, mx + mw * 0.5, my + mh * 0.5, 17.0, micon);
    }

    // 封面（边缘只保留一圈几乎看不见的暗线，深/浅背景都不突兀）
    let (cx, cy, cs) = l.imm_cover();
    elevate(g, cx, cy, cs, cs, R_XL, Level::Raised);
    if let Some(c) = cover {
        c.paint_on(g, cx, cy, cs, R_XL, crate::theme::argb(16, 0, 0, 0));
    } else {
        fill_round(g, cx, cy, cs, cs, R_XL, crate::theme::g_cover_empty());
    }

    // 歌名 / 歌手 · 专辑
    if let Some(t) = s.current.and_then(|i| s.tracks.get(i)) {
        let max_w = (w * 0.42) as i32;
        let title = ellipsize(hdc, &t.title, F_IMM_TITLE, W_BOLD, max_w);
        let tw = text_w(hdc, &title, F_IMM_TITLE, W_BOLD) as f32;
        text_center_y(hdc, &title, l.imm_left_cx() - tw * 0.5, l.imm_title_y(),
                      ink(0.96), F_IMM_TITLE, W_BOLD);
        let artist = if t.artist.is_empty() { "未知艺术家".to_string() } else { t.artist.clone() };
        let sub = if t.album.is_empty() { artist } else { format!("{artist} · {}", t.album) };
        let sub = ellipsize(hdc, &sub, F_SM, W_REG, max_w);
        text_center_y(hdc, &sub, l.imm_left_cx() - text_w(hdc, &sub, F_SM, W_REG) as f32 * 0.5,
                      l.imm_sub_y(), ink(0.66), F_SM, W_REG);
    }

    // 传输
    let playing = a.shared.playing.load(Ordering::Relaxed);
    let (pcx, pcy) = l.imm_play_c();
    let (pvx, pvy) = l.imm_prev_c();
    let (nx, ny) = l.imm_next_c();
    draw_icon(g, hdc, Icon::Prev, pvx, pvy, 21.0, ink_icon(0.95));
    draw_icon(g, hdc, Icon::Next, nx, ny, 21.0, ink_icon(0.95));
    let ps = if s.pressed_btn == ids::PLAY { s.press_scale.clamp(0.9, 1.0) } else { 1.0 };
    let pr = 26.0 * ps;
    fill_round(g, pcx - pr, pcy - pr, pr * 2.0, pr * 2.0, pr, ga(255, (255, 255, 255)));
    draw_icon(g, hdc, if playing { Icon::Pause } else { Icon::Play },
              pcx + if playing { 0.0 } else { 1.0 }, pcy, 22.0 * ps,
              ga(255, (0x15, 0x12, 0x1F)));

    // 进度
    let total = s.current.and_then(|i| s.tracks.get(i)).map(|t| t.duration).unwrap_or(0);
    let elapsed = s.progress_secs(a.shared.elapsed_ms());
    let pct = if total > 0 { (elapsed as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
    let (px, py, pw, ph) = l.imm_progress();
    let hot = s.hover_btn == ids::IMM_PROGRESS || s.dragging_immersive_progress();
    let trk_h = if hot { 4.0 } else { ph };
    let ty = py + (ph - trk_h) * 0.5;
    let track_bg = if dark { ga(71, (255, 255, 255)) } else { ga(56, (30, 32, 44)) };
    let track_fg = if dark { ga(255, (255, 255, 255)) } else { ga(255, th.t1) };
    fill_round(g, px, ty, pw, trk_h, trk_h * 0.5, track_bg);
    if pct > 0.0 {
        fill_round(g, px, ty, pw * pct, trk_h, trk_h * 0.5, track_fg);
    }
    // 原型 `.track .k{opacity:0}`：仅悬停 / 拖动显示 9px 旋钮
    if hot {
        let kx = px + pw * pct;
        let kr = 4.5;
        fill_round(g, kx - kr, py + ph * 0.5 - kr, kr * 2.0, kr * 2.0, kr, track_fg);
    }
    crate::render::gfx::label_num_center(hdc, &format!("{}:{:02}", elapsed / 60, elapsed % 60),
                  px - 26.0, py + 1.5, ink(0.72), F_10, W_REG);
    crate::render::gfx::label_num_center(hdc, &format!("{}:{:02}", total / 60, total % 60),
                        px + pw + 26.0, py + 1.5, ink(0.72), F_10, W_REG);

    // 歌词列（顶部比原来多留 200px 空白，整体垂直中心随之下移）
    let lx = l.imm_lyric_x();
    let lw = l.imm_lyric_w();
    let top = l.imm_lyric_top();
    let bottom = l.imm_lyric_bottom();
    let mid_y = l.imm_lyric_mid();
    if s.lrc.is_empty() {
        let txt = "暂无歌词";
        let tw = text_w(hdc, txt, F_LYRIC_NEAR, W_REG) as f32;
        text_center_y(hdc, txt, lx + lw * 0.5 - tw * 0.5, mid_y, ink(0.5), F_LYRIC_NEAR, W_REG);
    } else {
        let clip = clip_begin(g, hdc, lx - 20.0, top, lw + 40.0, (bottom - top).max(0.0));
        let top_i = (((top - mid_y - s.lrc_y) / LYR_SLOT).floor() as i32).max(0);
        let bot_i = ((((bottom - mid_y - s.lrc_y) / LYR_SLOT).ceil() as i32) + 1)
            .min(s.lrc.len() as i32 - 1);
        let display = s.cfg.lyrics_display;
        let now = crate::anim::now_ms();
        let anim_p = crate::anim::progress(s.lrc_anim_at, now, crate::anim::D_LYRIC);
        for i in top_i..=bot_i {
            let y = mid_y + i as f32 * LYR_SLOT + s.lrc_y;
            if y < top || y > bottom { continue; }
            let diff = (i - s.lrc_idx).abs();
            // 原型 v2：当前 23/700 不透明；邻近 16/80%；其余 14/58%
            let (mut size, weight, mut alpha) = match diff {
                0 => (F_LYRIC_CUR, W_BOLD, 1.0),
                1 => (F_LYRIC_NEAR, W_REG, 0.80),
                _ => (F_LYRIC, W_REG, 0.58),
            };
            // 当前句切换时：新句由 16px 放大到 23px，旧句缩小回落
            if s.lrc_prev != s.lrc_idx && anim_p < 1.0 {
                if i == s.lrc_idx {
                    let from = F_LYRIC_NEAR as f32;
                    size = (from + (F_LYRIC_CUR as f32 - from) * anim_p).round() as i32;
                    alpha = 0.80 + 0.20 * anim_p;
                } else if i == s.lrc_prev {
                    let to = F_LYRIC_NEAR as f32;
                    size = (F_LYRIC_CUR as f32 + (to - F_LYRIC_CUR as f32) * anim_p).round() as i32;
                    alpha = 1.0 - 0.20 * anim_p;
                }
            }
            // 歌词区上下边缘渐隐，避免滚动时文字被硬切断
            let edge = ((y - top).min(bottom - y) / 56.0).clamp(0.0, 1.0);
            let edge = edge * edge * (3.0 - 2.0 * edge);
            alpha *= edge;
            if alpha <= 0.02 { continue; }
            let item = &s.lrc[i as usize];
            // 0 原文 / 1 双语 / 2 翻译：译文缺失时退回原文，不会空行
            let (main, sub) = match display {
                2 => (item.sub.as_deref().unwrap_or(item.text.as_str()), None),
                1 => (item.text.as_str(), item.sub.as_deref()),
                _ => (item.text.as_str(), None),
            };
            let main = ellipsize(hdc, main, size, weight, lw.max(80.0) as i32);
            if let Some(sub) = sub {
                // 双语固定两排：上排原文、下排翻译（`.sub` 12/t3 mt6；当前句 13/.72）
                let tw = text_w(hdc, &main, size, weight) as f32;
                text_center_y(hdc, &main, lx + lw * 0.5 - tw * 0.5, y - 12.0,
                              ink(alpha), size, weight);
                let sub_size = if diff == 0 { F_MD } else { F_SM };
                let sub_alpha = if diff == 0 { 0.72 * edge } else { 0.42 * edge };
                let sub = ellipsize(hdc, sub, sub_size, W_REG, lw.max(80.0) as i32);
                let sw = text_w(hdc, &sub, sub_size, W_REG) as f32;
                text_center_y(hdc, &sub, lx + lw * 0.5 - sw * 0.5, y + 14.0,
                              ink(sub_alpha.max(0.02)), sub_size, W_REG);
            } else {
                let tw = text_w(hdc, &main, size, weight) as f32;
                text_center_y(hdc, &main, lx + lw * 0.5 - tw * 0.5, y,
                              ink(alpha), size, weight);
            }
        }
        clip_end(g, hdc, clip);
    }

    // 歌词显示模式下拉菜单（压在最上层）
    if s.lyric_menu {
        draw_lyric_menu(g, hdc, s, l);
    }
}

/// 歌词显示模式下拉菜单：原文 / 双语 / 翻译，当前项以强调色标记。
unsafe fn draw_lyric_menu(g: *mut c_void, hdc: HDC, s: &State, l: &Layout) {
    // 弹入：6px 位移（GDI+ 世界变换与 GDI 文字偏移同步）
    let p = crate::anim::progress(s.anim_pop_at, crate::anim::now_ms(), crate::anim::D_POP);
    let dy = (1.0 - p) * 6.0;
    let mut st: u32 = 0;
    let saved = dy > 0.01 && crate::render::gfx::GdipSaveGraphics(g, &mut st) == 0;
    if dy > 0.01 {
        crate::render::gfx::GdipTranslateWorldTransform(g, 0.0, dy, 0);
        crate::render::gfx::set_offset(0.0, dy);
    }
    let r = l.imm_lyric_menu();
    let (x, y) = (r.left as f32, r.top as f32);
    let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    elevate(g, x, y, w, h, R_MENU, Level::Card);
    fill_round(g, x, y, w, h, R_MENU, crate::theme::g_panel());
    crate::ui::widgets::stroke_round(g, x, y, w, h, R_MENU, crate::theme::g_line2());
    let labels = ["原文", "双语", "翻译"];
    for (i, txt) in labels.iter().enumerate() {
        let it = l.imm_lyric_menu_item(i);
        let (ix, iy) = (it.left as f32, it.top as f32);
        let (iw, ih) = ((it.right - it.left) as f32, (it.bottom - it.top) as f32);
        let cy = iy + ih * 0.5;
        let on = s.cfg.lyrics_display as usize == i;
        let hot = s.hover_btn == ids::LYRIC_OPT_BASE + i as u8;
        if hot {
            let fill = crate::ui::widgets::hover_fill(true);
            if fill != 0 { fill_round(g, ix, iy, iw, ih, R_SM, fill); }
        }
        // 当前项：5px 强调色圆点 + accent_text 600（无整行强调底）
        let tx = if on {
            fill_round(g, ix + 9.0, cy - 2.5, 5.0, 5.0, 2.5, crate::theme::g_accent());
            ix + 9.0 + 5.0 + 8.0
        } else {
            ix + 9.0
        };
        let tc = if on {
            crate::theme::c_accent_text()
        } else if hot {
            crate::theme::c_text()
        } else {
            crate::theme::c_text2()
        };
        label(hdc, txt, tx, cy, (ix + iw - tx).max(20.0), tc, F_SM,
              if on { W_SEMI } else { W_REG });
    }
    if dy > 0.01 {
        crate::render::gfx::set_offset(0.0, 0.0);
        if saved {
            crate::render::gfx::GdipRestoreGraphics(g, st);
        } else {
            crate::render::gfx::GdipResetWorldTransform(g);
        }
    }
}

/// 沉浸页命中：几何全部来自 `Layout::imm_*`，与绘制同源。
pub(crate) fn hit(s: &State, l: &Layout, x: f32, y: f32, hit: &mut Hit) {
    if rect_hit(&l.imm_back_btn(), x, y) {
        hit.btn = ids::IMM_BACK;
        return;
    }
    if rect_hit(&l.imm_lyric_mode_btn(), x, y) {
        hit.btn = ids::LYRIC_MODE;
        return;
    }
    if s.lyric_menu {
        for i in 0..3 {
            if rect_hit(&l.imm_lyric_menu_item(i), x, y) {
                hit.btn = ids::LYRIC_OPT_BASE + i as u8;
                return;
            }
        }
        if rect_hit(&l.imm_lyric_menu(), x, y) {
            hit.btn = ids::LYRIC_MENU_INSIDE;
            return;
        }
    }
    let (px, py, pw, _) = l.imm_progress();
    if x >= px - 8.0 && x <= px + pw + 8.0 && y >= py - 12.0 && y <= py + 12.0 {
        hit.btn = ids::IMM_PROGRESS;
        if pw > 0.0 { hit.prog = Some(((x - px) / pw).clamp(0.0, 1.0)); }
        return;
    }
    let dist = |ax: f32, ay: f32| ((x - ax) * (x - ax) + (y - ay) * (y - ay)).sqrt();
    let (pcx, pcy) = l.imm_play_c();
    let (pvx, pvy) = l.imm_prev_c();
    let (nx, ny) = l.imm_next_c();
    if dist(pcx, pcy) < 28.0 { hit.btn = ids::PLAY; return; }
    if dist(pvx, pvy) < 24.0 { hit.btn = ids::PREV; return; }
    if dist(nx, ny) < 24.0 { hit.btn = ids::NEXT; return; }

    // 歌词列：点哪句跳到哪句（区域与绘制同源）
    let lx = l.imm_lyric_x();
    let lw = l.imm_lyric_w();
    let top = l.imm_lyric_top();
    let bottom = l.imm_lyric_bottom();
    if !s.lrc.is_empty() && x >= lx - 16.0 && x <= lx + lw + 16.0 && y >= top && y <= bottom {
        let mid_y = l.imm_lyric_mid();
        let i = ((y - mid_y - s.lrc_y) / LYR_SLOT).round() as i32;
        if i >= 0 && (i as usize) < s.lrc.len() {
            hit.btn = ids::IMM_LYRIC;
            hit.row = Some(i as usize);
        }
    }
}
