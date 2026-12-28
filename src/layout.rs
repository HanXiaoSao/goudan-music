//! 纯几何：全部矩形与锚点都从这里取，绘制与命中读同一份。
//!
//! 布局对齐设计稿：
//! - 侧栏贯穿整窗高度（宽 clamp 180..244，1200 宽时为 244）
//! - 主区顶栏 64、播放栏 104、内容区自适应
//! - 列表行高：歌曲 54、队列 60、卡片列表 62
//! - 内容区左右留白 28、顶 26
use winapi::shared::windef::RECT;
use std::sync::atomic::{AtomicU8, Ordering};
use crate::state::View;

// ---------------------------------------------------------------------------
// 界面密度（设置页可切换）：紧凑 / 标准 / 宽松
// ---------------------------------------------------------------------------
static DENSITY: AtomicU8 = AtomicU8::new(1);

pub(crate) fn set_density(d: u8) { DENSITY.store(d.min(2), Ordering::Relaxed); }
pub(crate) fn density() -> u8 { DENSITY.load(Ordering::Relaxed) }
/// 歌曲行高
pub(crate) fn list_row_h() -> f32 { match density() { 0 => 46.0, 2 => 64.0, _ => 54.0 } }
/// 队列行高
pub(crate) fn queue_row_h() -> f32 { match density() { 0 => 52.0, 2 => 68.0, _ => 60.0 } }
/// 卡片列表行高（歌手/专辑/歌单）
pub(crate) fn card_row_h() -> f32 { match density() { 0 => 54.0, 2 => 72.0, _ => 62.0 } }

// ---------------------------------------------------------------------------
// 尺寸常量
// ---------------------------------------------------------------------------
/// 顶栏高度
pub(crate) const TOPBAR_H: f32 = 64.0;
/// 播放栏高度
pub(crate) const BAR_H: f32 = 104.0;
/// 表头高度（设计稿 `.thead / .queue-head{height:32px}`）
pub(crate) const THEAD_H: f32 = 32.0;
/// 内容区左右留白
pub(crate) const PAD_X: f32 = 28.0;
/// 内容区顶部留白
pub(crate) const PAD_TOP: f32 = 26.0;
/// 页头：标题行最小高（`.view-head{min-height:32}`）
pub(crate) const VIEW_HEAD_H: f32 = 32.0;
/// 引导语行高（12px * line-height 1.6）
pub(crate) const VIEW_LEAD_H: f32 = 19.0;
/// 页头到引导语的间距（上下 margin 6 折叠）
pub(crate) const VIEW_LEAD_GAP: f32 = 6.0;
/// 引导语到表格的间距（`.table{margin-top:16px}`）
pub(crate) const VIEW_TABLE_GAP: f32 = 16.0;
/// 引导语到网格/列表内容的间距（原型 v2：无分组标题，留 18px）
pub(crate) const GRID_GAP_TOP: f32 = 18.0;
/// 页头总高：标题行 + 间距 + 引导语 + 表格间距
pub(crate) const HEAD_H: f32 = VIEW_HEAD_H + VIEW_LEAD_GAP + VIEW_LEAD_H + VIEW_TABLE_GAP;
/// 沉浸页歌词行距
pub(crate) const LYR_SLOT: f32 = 52.0;
/// 右键菜单（原型 v2 `.ctx-menu{min-width:212px;padding:6px}`）
pub(crate) const CTX_W: f32 = 212.0;
pub(crate) const CTX_ITEM_H: f32 = 34.0;
/// 分隔线：1px 线 + 上下各 5px 间距
pub(crate) const CTX_SEP_H: f32 = 11.0;
/// 表格列宽：序号 / 时长
pub(crate) const COL_IDX: f32 = 36.0;
pub(crate) const COL_DUR: f32 = 50.0;
/// 表格行内边距（设计稿 `.thead,.trow{padding:0 10px}`）
pub(crate) const COL_PAD: f32 = 10.0;
/// 表格列间距（设计稿 `gap:12px`）
pub(crate) const COL_GAP: f32 = 12.0;
/// 侧栏
pub(crate) const SIDE_MAX: f32 = 244.0;
pub(crate) const SIDE_MIN: f32 = 180.0;

/// 顶栏高度别名：`render::mod::bg_fill` 按整窗铺标题带时用这个名字。
pub(crate) const TITLE_H: f32 = TOPBAR_H;

#[derive(Clone, Copy)]
pub(crate) struct Layout {
    pub(crate) w: f32,
    pub(crate) h: f32,
    // 侧栏
    pub(crate) side_x: f32,
    pub(crate) side_y: f32,
    pub(crate) side_w: f32,
    pub(crate) side_h: f32,
    // 主区
    pub(crate) main_x: f32,
    pub(crate) main_y: f32,
    pub(crate) main_w: f32,
    pub(crate) main_h: f32,
    // 播放栏
    pub(crate) bar_x: f32,
    pub(crate) bar_y: f32,
    pub(crate) bar_w: f32,
    pub(crate) bar_h: f32,
    pub(crate) row_h: f32,
}

/// 搜索结果页分组几何：歌手卡片行 → 专辑卡片行 → 歌曲表。
#[derive(Clone, Copy)]
pub(crate) struct SearchLayout {
    pub(crate) artists_title_y: f32,
    pub(crate) artist_cards_top: f32,
    pub(crate) artist_cols: usize,
    pub(crate) albums_title_y: f32,
    pub(crate) album_cards_top: f32,
    pub(crate) album_cols: usize,
    pub(crate) songs_title_y: f32,
    pub(crate) table_top: f32,
    pub(crate) list_top: f32,
    pub(crate) end_y: f32,
}

pub(crate) const SEARCH_CARD_GAP: f32 = 12.0;
/// 原型 v2 `.sg-card`：padding 8 + 42 头像 + 8 = 58（歌手与专辑同高）
pub(crate) const SEARCH_ARTIST_CARD_H: f32 = 58.0;
pub(crate) const SEARCH_ALBUM_CARD_H: f32 = 58.0;
/// 分组小标题区：上间距 18（由上层推进）+ h3 约 20 + margin-bottom 10
pub(crate) const SEARCH_SECTION_TITLE_H: f32 = 30.0;

impl SearchLayout {
    pub(crate) fn artist_card(&self, l: &Layout, i: usize) -> RECT {
        let cols = self.artist_cols.max(1);
        let w = l.search_card_w(cols);
        let col = i % cols;
        let row = i / cols;
        let x = l.content_left() + col as f32 * (w + SEARCH_CARD_GAP);
        let y = self.artist_cards_top + row as f32 * (SEARCH_ARTIST_CARD_H + SEARCH_CARD_GAP);
        rect(x, y, w, SEARCH_ARTIST_CARD_H)
    }
    pub(crate) fn album_card(&self, l: &Layout, i: usize) -> RECT {
        let cols = self.album_cols.max(1);
        let w = l.search_card_w(cols);
        let col = i % cols;
        let row = i / cols;
        let x = l.content_left() + col as f32 * (w + SEARCH_CARD_GAP);
        let y = self.album_cards_top + row as f32 * (SEARCH_ALBUM_CARD_H + SEARCH_CARD_GAP);
        rect(x, y, w, SEARCH_ALBUM_CARD_H)
    }
}

impl Layout {
    pub(crate) fn new(w: f32, h: f32) -> Layout {
        let side_w = (w * 0.2).clamp(SIDE_MIN, SIDE_MAX).round();
        let side_h = h;
        let main_x = side_w;
        let main_w = (w - side_w).max(200.0);
        let bar_h = BAR_H.min((h * 0.3).max(80.0));
        let bar_y = (h - bar_h).max(TOPBAR_H + 120.0);
        let main_h = (bar_y - TOPBAR_H).max(120.0);
        Layout {
            w,
            h,
            side_x: 0.0,
            side_y: 0.0,
            side_w,
            side_h,
            main_x,
            main_y: TOPBAR_H,
            main_w,
            main_h,
            bar_x: main_x,
            bar_y,
            bar_w: main_w,
            bar_h,
            row_h: list_row_h(),
        }
    }

    /// 内容区左内缘
    pub(crate) fn content_left(&self) -> f32 { self.main_x + PAD_X }
    /// 内容区右内缘
    pub(crate) fn content_right(&self) -> f32 { self.main_x + self.main_w - PAD_X }
    /// 内容区内部宽度
    pub(crate) fn content_w(&self) -> f32 { (self.main_w - PAD_X * 2.0).max(80.0) }

    // -----------------------------------------------------------------------
    // 侧栏
    // -----------------------------------------------------------------------
    pub(crate) fn side_brand(&self) -> RECT {
        // 设计稿 `.side{padding:22px 14px}` + `.brand{padding:0 10px 22px}` → 左 24
        rect(self.side_x + 24.0, self.side_y + 22.0, self.side_w - 38.0, 34.0)
    }
    /// 导航项：侧栏 padding-top 22 + brand 56 + navgroup(14+13+8) ≈ 113；行高 36
    pub(crate) fn nav_rect(&self, i: usize) -> RECT {
        rect(self.side_x + 14.0, self.side_y + 113.0 + i as f32 * 36.0,
             self.side_w - 28.0, 36.0)
    }
    /// 侧栏歌单折叠标题（发现 4 项之后）
    pub(crate) fn playlist_head_rect(&self) -> RECT {
        // 4 个 nav 结束于 113+144=257；fold-head margin-top 10、高 26
        rect(self.side_x + 14.0, self.side_y + 113.0 + 36.0 * 4.0 + 10.0,
             self.side_w - 28.0, 26.0)
    }
    /// 侧栏歌单行（`.pl` 高 34、折叠头 margin-bottom 4）
    pub(crate) fn playlist_row(&self, i: usize) -> RECT {
        let y = self.playlist_head_rect().bottom as f32 + 4.0 + i as f32 * 34.0;
        rect(self.side_x + 14.0, y, self.side_w - 28.0, 34.0)
    }
    /// 歌单区固定 6 行（设计稿），折叠不影响几何
    pub(crate) fn playlist_rows_capacity(&self) -> usize { 6 }
    /// 歌单列表当前显示的行数（折叠 / 不足 6 行时带动下方分组上移）
    pub(crate) fn playlist_visible_rows(&self, open: bool, count: usize) -> usize {
        if open { count.min(self.playlist_rows_capacity()) } else { 0 }
    }
    /// 侧栏文件夹折叠标题（歌单区之后，随歌单显示行数移动）
    pub(crate) fn folder_head_rect_at(&self, pl_open: bool, pl_count: usize) -> RECT {
        let rows = self.playlist_visible_rows(pl_open, pl_count);
        // 折叠头 bottom + 4 + 行高 + pl-list margin-bottom 8 + fold-head margin-top 10
        let y = self.playlist_head_rect().bottom as f32 + 4.0 + rows as f32 * 34.0 + 18.0;
        rect(self.side_x + 14.0, y, self.side_w - 28.0, 26.0)
    }
    /// 文件夹行（`.pl` 高 34）
    pub(crate) fn folder_row_at(&self, head: RECT, i: usize) -> RECT {
        let y = head.bottom as f32 + 4.0 + i as f32 * 34.0;
        rect(self.side_x + 14.0, y, self.side_w - 28.0, 34.0)
    }
    pub(crate) fn folder_rows_capacity_at(&self, head: RECT) -> usize {
        let top = head.bottom as f32 + 4.0;
        let bottom = self.side_y + self.side_h - 16.0;
        (((bottom - top) / 34.0).floor().max(0.0)) as usize
    }

    // -----------------------------------------------------------------------
    // 顶栏（主区）
    // -----------------------------------------------------------------------
    /// 顶栏按钮：0 返回 / 1 前进（左），2 主题 / 3 设置 / 4 最小化 / 5 最大化 / 6 关闭（右）
    ///
    /// 设计稿 `.topbar{padding:0 28px;gap:12px}` + `.rnd{30x30}`：
    /// 返回 28–58、前进 70–100。`.top-right{gap:4px}` + `.winsep{margin:0 6px}` 表示
    /// 设置与最小化之间是 `4 + 1 + 4 + 6 + 6 = 21`，不是 14。
    pub(crate) fn topbar_btn(&self, i: usize) -> RECT {
        let size = 30.0;
        let y = (TOPBAR_H - size) * 0.5;
        if i < 2 {
            return rect(self.main_x + 28.0 + i as f32 * (size + 12.0), y, size, size);
        }
        // 右侧 5 键：主题 / 设置 |(21px)| 最小化 / 最大化 / 关闭
        let sep = 21.0;
        let total = 5.0 * size + 4.0 * 4.0 + (sep - 4.0);
        let x0 = self.main_x + self.main_w - 28.0 - total;
        let k = i - 2;
        let mut x = x0;
        for j in 0..k {
            x += size + if j == 1 { sep } else { 4.0 };
        }
        rect(x, y, size, size)
    }
    /// 搜索框：主区左侧两个导航键之后，居中可伸缩（高度 34）
    ///
    /// 设计稿 `.search{flex:0 1 300px;margin-left:6px}`：左缘 = 前进键右缘 100 + 12(gap) + 6 = 118。
    pub(crate) fn search_box(&self) -> RECT {
        let left = self.main_x + 28.0 + 30.0 + 12.0 + 30.0 + 12.0 + 6.0;
        let right_limit = self.topbar_btn(2).left as f32 - 12.0;
        let w = (right_limit - left).clamp(120.0, 300.0);
        rect(left, (TOPBAR_H - 34.0) * 0.5, w, 34.0)
    }
    /// 搜索框右侧清空键（20×20 圆形，右内边距 12）
    pub(crate) fn search_clear_btn(&self) -> RECT {
        let b = self.search_box();
        let cy = (b.top + b.bottom) as f32 * 0.5;
        rect(b.right as f32 - 12.0 - 20.0, cy - 10.0, 20.0, 20.0)
    }

    // -----------------------------------------------------------------------
    // 页头 / 表格
    // -----------------------------------------------------------------------
    /// 页面内容起点 y（滚动视口顶）
    pub(crate) fn view_top(&self) -> f32 { self.main_y }
    /// 内容区页头标题中心 y（`.view-title` 23/700，行高 1.3、页头最小高 32）
    pub(crate) fn view_title_y(&self) -> f32 { self.view_top() + PAD_TOP + VIEW_HEAD_H * 0.5 }
    /// 引导语中心 y（`.view-lead` 12/t3，margin-top 6，行高 1.6）
    pub(crate) fn view_lead_y(&self) -> f32 {
        self.view_title_y() + VIEW_HEAD_H * 0.5 + VIEW_LEAD_GAP + VIEW_LEAD_H * 0.5
    }
    /// 页头总高度（从 PAD_TOP 顶到表格头）
    pub(crate) const fn head_h(&self) -> f32 { HEAD_H }
    /// 页头右侧操作按钮顶边：30 高按钮在 32 高的标题行里垂直居中
    fn head_actions_y(&self) -> f32 { self.view_top() + PAD_TOP + 1.0 }
    /// 页头结束 y（表格头起点）
    pub(crate) fn table_top(&self, view: View) -> f32 {
        if view == View::Queue {
            return self.queue_table_top();
        }
        if matches!(view, View::Playlist(_) | View::PlaylistAdd(_)) {
            return self.view_top() + PAD_TOP + self.pl_head_h();
        }
        self.view_top() + PAD_TOP + self.head_h()
    }
    /// 表头下方行起点（表头 32 高）
    pub(crate) fn list_top(&self, view: View) -> f32 { self.table_top(view) + THEAD_H }
    /// 列表视口高度
    pub(crate) fn list_view_h(&self, view: View) -> f32 {
        (self.main_y + self.main_h - 12.0 - self.list_top(view)).max(0.0)
    }
    /// 页头「播放全部」主按钮（右侧，小号 `.btn.sm`）
    pub(crate) fn play_all_btn(&self) -> RECT {
        let w = sm_btn_w("播放全部", true, true);
        rect(self.content_right() - w, self.head_actions_y(), w, 30.0)
    }
    /// 首页页头「歌手」次按钮（在「播放全部」左侧 8px）
    pub(crate) fn home_artists_btn(&self) -> RECT {
        let p = self.play_all_btn();
        let w = sm_btn_w("歌手", false, true);
        rect(p.left as f32 - 8.0 - w, p.top as f32, w, 30.0)
    }
    /// 表格列：序号 + 歌曲 + 歌手 + 专辑 + 时长。
    ///
    /// 严格按设计稿 `grid-template-columns:36px 2fr 1fr 1fr 50px; gap:12px;
    /// padding:0 10px` 推导：可伸缩列平分剩余宽度，与窗口宽度无关地保持
    /// 「歌曲 : 歌手 : 专辑 = 2 : 1 : 1」。百分比 + clamp 的旧算法会让窄窗下
    /// 歌手列被挤到歌名上，也会让时长列和行底右端错位。
    ///
    /// 返回 `(歌曲列起点 = 行封面 x, 歌手列 x, 专辑列 x, 时长右缘)`。
    pub(crate) fn cols(&self) -> (f32, f32, f32, f32) {
        let inner = (self.content_w() - COL_PAD * 2.0).max(220.0);
        let flex = (inner - COL_IDX - COL_DUR - COL_GAP * 4.0).max(150.0);
        let wide = flex * 0.5;      // 2fr
        let narrow = flex * 0.25;   // 1fr
        let tx = self.content_left() + COL_PAD + COL_IDX + COL_GAP;
        let ax = tx + wide + COL_GAP;
        let alx = ax + narrow + COL_GAP;
        (tx, ax, alx, self.content_right() - COL_PAD)
    }
    /// 首页标题中心 y（与其它列表页一致：不再有问候语 / Hero）
    pub(crate) fn home_hello_y(&self) -> f32 { self.view_title_y() }
    /// 首页「全部歌曲」标题（与 `home_hello_y` 同一位置，点击进入完整歌曲页）
    pub(crate) fn home_section_cy(&self) -> f32 { self.home_hello_y() }
    /// 首页歌曲表头 y（页头之下，与全部歌曲页同构）
    pub(crate) fn home_table_top(&self) -> f32 {
        self.view_top() + PAD_TOP + self.head_h()
    }
    /// 首页歌曲行起点（表头之下）
    pub(crate) fn home_list_top(&self) -> f32 { self.home_table_top() + THEAD_H }
    /// 首页歌曲列表视口高度（只滚列表，标题与表头固定）
    pub(crate) fn home_list_h(&self) -> f32 {
        (self.main_y + self.main_h - 12.0 - self.home_list_top()).max(0.0)
    }
    /// 首页列表滚动上限（一页全是歌曲行）
    pub(crate) fn home_max_scroll(&self, rows: usize) -> f32 {
        (rows as f32 * list_row_h() - self.home_list_h()).max(0.0)
    }

    // -----------------------------------------------------------------------
    // 播放栏
    // -----------------------------------------------------------------------
    pub(crate) fn bar_ctrl_y(&self) -> f32 { self.bar_y + self.bar_h * 0.5 }
    /// 播放栏左右内边距：`clamp(14px, 2.5vw, 28px)`（原型 v2 `.playbar padding`）
    pub(crate) fn bar_pad(&self) -> f32 { (self.w * 0.025).clamp(14.0, 28.0).round() }
    /// 播放栏三栏列间距：`clamp(12px, 2vw, 28px)`
    pub(crate) fn bar_gap(&self) -> f32 { (self.w * 0.02).clamp(12.0, 28.0).round() }
    /// 三栏 `1fr / 1.5fr / 1fr` 的列宽
    fn bar_col(&self, weight: f32) -> f32 {
        let avail = (self.bar_w - self.bar_pad() * 2.0 - self.bar_gap() * 2.0).max(240.0);
        avail * weight / 3.5
    }
    /// 左区封面 (x, y, size)
    pub(crate) fn bar_cover(&self) -> (f32, f32, f32) {
        let cs = 60.0;
        (self.bar_x + self.bar_pad(), self.bar_y + (self.bar_h - cs) * 0.5, cs)
    }
    pub(crate) fn bar_text_x(&self) -> f32 {
        let (cx, _, cs) = self.bar_cover();
        cx + cs + 14.0
    }
    pub(crate) fn bar_text_right(&self) -> f32 {
        self.bar_x + self.bar_pad() + self.bar_col(1.0)
    }
    pub(crate) fn bar_title_y(&self) -> f32 { self.bar_ctrl_y() - 11.0 }
    pub(crate) fn bar_sub_y(&self) -> f32 { self.bar_ctrl_y() + 9.5 }

    /// 传输组中心 x
    pub(crate) fn transport_cx(&self) -> f32 { self.bar_x + self.bar_w * 0.5 }
    /// 播放钮中心。
    ///
    /// 原型 v2 `.ctr{flex-direction:column;gap:8px}`：按钮行 46 高 + 8 + 进度/时间行 14，
    /// 整组 68 居中后按钮行中心 = bar 中心 - 11。
    pub(crate) fn play_c(&self) -> (f32, f32) {
        (self.transport_cx(), self.bar_ctrl_y() - 11.0)
    }
    /// `.ctr .buttons{gap:24px}`：32/32/46/32 宽 → 上一/下一中心距 63，模式键距播放键 63+16+24+16 = 119
    pub(crate) fn prev_c(&self) -> (f32, f32) { (self.play_c().0 - 63.0, self.play_c().1) }
    pub(crate) fn next_c(&self) -> (f32, f32) { (self.play_c().0 + 63.0, self.play_c().1) }
    /// 模式键在传输组最左
    pub(crate) fn mode_c(&self) -> (f32, f32) { (self.play_c().0 - 119.0, self.play_c().1) }

    /// 进度条（播放钮下方）：返回 (x, y, w, h)
    ///
    /// 原型 v2 `.pg-line{max-width:520px;gap:12px}`，宽度撑满中栏（1.5fr），
    /// 两侧时间各 34 宽。这里返回的是**轨道**矩形，时间锚点见 `progress_time_x`。
    pub(crate) fn progress(&self) -> (f32, f32, f32, f32) {
        // 窄窗（900 宽）下右区固定宽度的音量/队列/展开键会挤到中栏：
        // 中栏总宽同时受「到左栏右缘 / 到右区左缘」的最小距离约束，保证三段不重叠。
        let left_edge = self.bar_text_right();
        let (vx, _, _, _) = self.volume(true);
        let (vbx, _) = self.vol_btn_c();
        let right_edge = vx.min(vbx - 15.0);
        let cx = self.transport_cx();
        let half = (cx - left_edge).min(right_edge - cx).max(0.0);
        let fit = (2.0 * (half - self.bar_gap())).max(180.0);
        let total = self.bar_col(1.5).clamp(180.0, 520.0).min(fit);
        // 轨道两侧各让出 34（时间）+ 12（gap）
        let w = (total - 2.0 * (34.0 + 12.0)).max(120.0);
        let x = cx - total * 0.5 + 34.0 + 12.0;
        // 按钮行底（play_c + 23）+ gap 8 + 进度行半高 7 - 轨道半高 1.5
        let y = self.play_c().1 + 23.0 + 8.0 + 7.0 - 1.5;
        (x, y, w, 3.0)
    }
    /// 进度条两侧时间码的锚点：`(left_right_align_x, right_right_align_x)`。
    /// 左侧时间右对齐到轨道左缘 - 12；右侧时间右对齐到 34 宽时间盒的右缘。
    pub(crate) fn progress_time_x(&self) -> (f32, f32) {
        let (px, _, pw, _) = self.progress();
        (px - 12.0, px + pw + 12.0 + 34.0)
    }
    pub(crate) fn bar_right(&self) -> f32 { self.bar_x + self.bar_w }
    /// 右下角：展开（沉浸）键（右内边距 + 半按钮 15）
    pub(crate) fn expand_btn_c(&self) -> (f32, f32) {
        (self.bar_right() - self.bar_pad() - 15.0, self.bar_ctrl_y())
    }
    /// 播放队列键（`.bar-right{gap:6px}`：30 宽按钮中心距 36）
    pub(crate) fn list_btn_c(&self) -> (f32, f32) {
        let (ex, ey) = self.expand_btn_c();
        (ex - 36.0, ey)
    }
    /// 音量轨：返回 (x, y, w, h)。队列键左 6 + 30 宽按钮 + 6 + 音量轨右 margin 8。
    pub(crate) fn volume(&self, _open: bool) -> (f32, f32, f32, f32) {
        let w = 96.0;
        let (lx, ly) = self.list_btn_c();
        let right = (lx - 15.0) - 6.0 - 8.0;
        (right - w, ly - 1.5, w, 3.0)
    }
    /// 喇叭键（音量轨左 gap 6 + 半按钮 15）
    pub(crate) fn vol_btn_c(&self) -> (f32, f32) {
        let (tx, ty, _, _) = self.volume(true);
        (tx - 6.0 - 15.0, ty + 1.5)
    }

    /// 右下角队列弹窗
    pub(crate) fn queue_rect(&self) -> RECT {
        let w = 340.0f32;
        let max_h = (self.bar_y - self.main_y - 24.0).clamp(180.0, 480.0);
        let h = max_h.min(self.h * 0.6).max(180.0);
        rect(self.main_x + self.main_w - w - 22.0, self.bar_y - h - 14.0, w, h)
    }
    pub(crate) const fn queue_header_h(&self) -> f32 { 52.0 }
    pub(crate) fn queue_row_h(&self) -> f32 { 52.0 }
    /// 小窗列表顶（头部 52 + `.qp-list{padding:6px}`）
    pub(crate) fn queue_list_top(&self) -> f32 {
        self.queue_rect().top as f32 + self.queue_header_h() + 6.0
    }
    /// 小窗列表视口高度（上下各 6px 内边距）
    pub(crate) fn queue_list_h(&self) -> f32 {
        let r = self.queue_rect();
        ((r.bottom - r.top) as f32 - self.queue_header_h() - 12.0).max(0.0)
    }
    /// 小窗行尾移除键中心 x：panel 右缘 - 6(list padding) - 10(item padding) - 11(half 22)
    pub(crate) fn queue_popup_rm_cx(&self) -> f32 {
        self.queue_rect().right as f32 - 27.0
    }
    /// 队列整页的列：`26 / 30 / 38 / 2fr / 1fr / 50 / 26`、`gap:12`、`padding:0 12`
    /// （设计稿 `.queue-head,.queue-row`）。
    ///
    /// 返回 `(drag_cx, num_cx, thumb_x, info_x, album_x, dur_right, rm_cx)`。
    /// 绘制与命中都从这里取，不再手算 `x + w*0.62`。
    pub(crate) fn queue_cols(&self) -> QueueCols {
        let left = self.content_left();
        let pad = 12.0;
        let gap = 12.0;
        let (drag, num, thumb, dur, rm) = (26.0, 30.0, 38.0, 50.0, 26.0);
        let inner = (self.content_w() - pad * 2.0).max(260.0);
        let flex = (inner - drag - num - thumb - dur - rm - gap * 6.0).max(120.0);
        let info_w = flex * 2.0 / 3.0;
        let album_w = flex / 3.0;
        let drag_cx = left + pad + drag * 0.5;
        let num_cx = drag_cx + drag * 0.5 + gap + num * 0.5;
        let thumb_x = left + pad + drag + gap + num + gap;
        let info_x = thumb_x + thumb + gap;
        let album_x = info_x + info_w + gap;
        let dur_right = album_x + album_w + gap + dur;
        let rm_cx = dur_right + gap + rm * 0.5;
        QueueCols { drag_cx, num_cx, thumb_x, info_x, info_w, album_x, album_w, dur_right, rm_cx }
    }
    pub(crate) fn queue_save_btn(&self) -> RECT { self.queue_page_save_btn() }
    pub(crate) fn queue_close_btn(&self) -> RECT {
        // 原型 v2 `.qp-head{padding:0 12px 0 16px;height:52px}` + `.x` 26×26
        let r = self.queue_rect();
        let cy = r.top as f32 + self.queue_header_h() * 0.5;
        rect(r.right as f32 - 12.0 - 26.0, cy - 13.0, 26.0, 26.0)
    }
    /// 队列页标题 / 引导 / 表格头（原型 v2：`.view-head` + `.view-lead` + `.table{margin-top:16px}`，无 subhead）
    pub(crate) fn queue_title_y(&self) -> f32 { self.view_title_y() }
    pub(crate) fn queue_lead_y(&self) -> f32 { self.view_lead_y() }
    pub(crate) fn queue_table_top(&self) -> f32 { self.view_top() + PAD_TOP + self.head_h() }
    /// 队列页「保存为歌单」次按钮（右上 `.head-actions`）
    pub(crate) fn queue_page_save_btn(&self) -> RECT {
        let w = sm_btn_w("保存为歌单", false, true);
        rect(self.content_right() - w, self.head_actions_y(), w, 30.0)
    }
    /// 队列页「清空」幽灵按钮
    pub(crate) fn queue_page_clear_btn(&self) -> RECT {
        let s = self.queue_page_save_btn();
        let w = sm_btn_w("清空", false, true);
        rect(s.left as f32 - 8.0 - w, s.top as f32, w, 30.0)
    }

    // -----------------------------------------------------------------------
    // 卡片网格（歌手 / 专辑）
    // -----------------------------------------------------------------------
    pub(crate) fn grid_cols(&self, min_w: f32) -> usize {
        let avail = self.content_w();
        (((avail + 16.0) / (min_w + 16.0)).floor() as usize).max(1)
    }
    /// 网格页标题中心 / 引导文字
    pub(crate) fn grid_title_y(&self) -> f32 { self.view_title_y() }
    pub(crate) fn grid_lead_y(&self) -> f32 { self.view_lead_y() }
    /// 网格 / 列表内容起点（原型 v2 无分组标题与筛选行：引导语下方 18px）
    pub(crate) fn grid_area_top(&self) -> f32 {
        self.view_top() + PAD_TOP + VIEW_HEAD_H + VIEW_LEAD_GAP + VIEW_LEAD_H + GRID_GAP_TOP
    }
    /// 网格页工具按钮（0 网格 / 1 列表）：页头右侧胶囊，间距 8
    pub(crate) fn grid_tool_btn(&self, i: usize) -> RECT {
        let w0 = tool_btn_w("网格");
        let w1 = tool_btn_w("列表");
        let gap = 8.0f32;
        let h = 30.0f32;
        let x0 = self.content_right() - (w0 + w1 + gap);
        let (x, w) = if i == 0 { (x0, w0) } else { (x0 + w0 + gap, w1) };
        rect(x, self.head_actions_y(), w, h)
    }
    /// 网格页视口高度
    pub(crate) fn grid_view_h(&self) -> f32 {
        (self.main_y + self.main_h - 12.0 - self.grid_area_top()).max(0.0)
    }
    /// 网格单元宽度：`grid-template-columns:repeat(auto-fill,minmax(min_w,1fr))`、
    /// 列间距 16（设计稿 `gap:20px 16px`）。
    pub(crate) fn grid_cell_w(&self, cols: usize) -> f32 {
        (self.content_w() - 16.0 * (cols.max(1) as f32 - 1.0)) / cols.max(1) as f32
    }
    /// 网格单元高度。
    ///
    /// 设计稿两张卡的内边距不同，高度不能共用一个常数：
    /// - 歌手卡 `padding:14px 10px` + 圆形头像（宽 = cell - 20）+ `margin-bottom:12px`
    ///   + 名字 13/600 + `margin-top:4px` 的曲目数 11/400
    /// - 专辑卡 `padding:8px` + 方形封面（宽 = cell - 16）+ `margin-top:10px`
    ///   + 名字 12/600 + `margin-top:3px` 的歌手 11/400
    ///
    /// 行间距 20 由调用方的 `cell_h + 20` 承担，这里只返回单元自身高度。
    pub(crate) fn grid_cell_h(&self, cols: usize, artists: bool) -> f32 {
        let cw = self.grid_cell_w(cols);
        if artists {
            14.0 + (cw - 20.0) + 12.0 + 18.0 + 4.0 + 15.0 + 14.0
        } else {
            8.0 + (cw - 16.0) + 10.0 + 18.0 + 4.0 + 15.0 + 12.0
        }
    }
    /// 网格单元的屏幕矩形。`scroll` 是网格页滚动偏移。
    pub(crate) fn grid_cell(&self, i: usize, cols: usize, scroll: f32, artists: bool) -> RECT {
        let cols = cols.max(1);
        let cw = self.grid_cell_w(cols);
        let ch = self.grid_cell_h(cols, artists);
        let row = i / cols;
        let col = i % cols;
        rect(self.content_left() + col as f32 * (cw + 16.0),
             self.grid_area_top() + row as f32 * (ch + 20.0) - scroll,
             cw, ch)
    }
    /// 网格页内容总高度（滚动上限的唯一来源：绘制、命中、滚轮都调它）。
    pub(crate) fn grid_content_h(&self, count: usize, artists: bool, grid: bool) -> f32 {
        if !grid { return count as f32 * card_row_h(); }
        let cols = self.grid_cols(if artists { 130.0 } else { 150.0 });
        count.div_ceil(cols) as f32 * (self.grid_cell_h(cols, artists) + 20.0)
    }
    /// 网格卡片上的 hover 播放角标。
    ///
    /// 设计稿：歌手 `right:6px;bottom:6px;36x36`（相对**头像**），
    /// 专辑 `right:10px;bottom:10px;38x38`（相对**封面**）。
    pub(crate) fn grid_badge(&self, cell: RECT, artists: bool) -> RECT {
        let cw = (cell.right - cell.left) as f32;
        if artists {
            // 头像：cell 内缩 10，方形 → 右/下内缩 6
            let ava_x = cell.left as f32 + 10.0;
            let ava_y = cell.top as f32 + 14.0;
            let ava = cw - 20.0;
            rect(ava_x + ava - 6.0 - 36.0, ava_y + ava - 6.0 - 36.0, 36.0, 36.0)
        } else {
            // 封面：cell 内缩 8，方形 → 右/下内缩 10
            let art_x = cell.left as f32 + 8.0;
            let art_y = cell.top as f32 + 8.0;
            let art = cw - 16.0;
            rect(art_x + art - 10.0 - 38.0, art_y + art - 10.0 - 38.0, 38.0, 38.0)
        }
    }
    // -----------------------------------------------------------------------
    // 搜索结果页
    // -----------------------------------------------------------------------
    /// 搜索页正文顶部（标题区下方），结果分组从这里开始裁剪 / 滚动。
    /// 与页头引导语底（PAD_TOP + 32 + 6 + 19）对齐。
    pub(crate) fn search_body_top(&self) -> f32 {
        self.view_top() + PAD_TOP + VIEW_HEAD_H + VIEW_LEAD_GAP + VIEW_LEAD_H
    }
    /// 搜索页卡片列数：`repeat(auto-fill,minmax(210px,1fr))`、gap 12。
    pub(crate) fn search_cols(&self) -> usize {
        (((self.content_w() + SEARCH_CARD_GAP) / (210.0 + SEARCH_CARD_GAP)).floor() as usize).max(1)
    }
    pub(crate) fn search_card_w(&self, cols: usize) -> f32 {
        let cols = cols.max(1);
        ((self.content_w() - SEARCH_CARD_GAP * (cols as f32 - 1.0)) / cols as f32).max(120.0)
    }
    pub(crate) fn search_layout(&self, na: usize, nal: usize, ns: usize) -> SearchLayout {
        // 歌手 / 专辑各最多展示一行（每行 cols 张），避免把下面的歌曲表挤没；
        // 超出部分在分组右侧标明「显示前 K / 共 N」，歌曲分组展示全部命中。
        let cols = self.search_cols();
        let na = na.min(cols);
        let nal = nal.min(cols);
        // 引导语底部 + 首组 `.subhead{margin-top:18}`（原型 v2）
        let mut y = self.search_body_top() + GRID_GAP_TOP;
        let artist_rows = na.div_ceil(cols);
        let artists_title_y = y + 10.0;
        let artist_cards_top = y + SEARCH_SECTION_TITLE_H;
        if na > 0 {
            y = artist_cards_top
                + artist_rows as f32 * SEARCH_ARTIST_CARD_H
                + artist_rows.saturating_sub(1) as f32 * SEARCH_CARD_GAP
                + 18.0;
        }
        let album_rows = nal.div_ceil(cols);
        let albums_title_y = y + 10.0;
        let album_cards_top = y + SEARCH_SECTION_TITLE_H;
        if nal > 0 {
            y = album_cards_top
                + album_rows as f32 * SEARCH_ALBUM_CARD_H
                + album_rows.saturating_sub(1) as f32 * SEARCH_CARD_GAP
                + 18.0;
        }
        let songs_title_y = y + 10.0;
        let table_top = y + SEARCH_SECTION_TITLE_H;
        let list_top = table_top + THEAD_H;
        let end_y = list_top + ns as f32 * list_row_h() + 40.0;
        SearchLayout {
            artists_title_y,
            artist_cards_top,
            artist_cols: cols,
            albums_title_y,
            album_cards_top,
            album_cols: cols,
            songs_title_y,
            table_top,
            list_top,
            end_y,
        }
    }

    // -----------------------------------------------------------------------
    // 详情页（歌手 / 专辑 / 歌单）
    // -----------------------------------------------------------------------
    pub(crate) fn detail_hero(&self) -> RECT {
        // 原型 v2 `.detail-hero{height:208px;border-radius:16px;padding:26px;margin-bottom:26px}`
        rect(self.content_left(), self.view_top() + PAD_TOP, self.content_w(), 208.0)
    }
    /// 详情页曲目标题中心 y（Banner margin-bottom 26 + 16/600 标题半高 ~10.5）
    pub(crate) fn detail_section_cy(&self) -> f32 { self.detail_hero().bottom as f32 + 36.5 }
    /// 详情页封面 (x, y, size)：176×176，`align-items:flex-end` 贴在 Banner 内底（padding 26）。
    pub(crate) fn detail_cover(&self) -> (f32, f32, f32) {
        let h = self.detail_hero();
        (h.left as f32 + 26.0, h.bottom as f32 - 26.0 - 176.0, 176.0)
    }
    /// 信息列起点：封面右缘 + `gap:26px`
    pub(crate) fn detail_info_x(&self) -> f32 {
        let (cx, _, cs) = self.detail_cover();
        cx + cs + 26.0
    }
    /// 详情页信息列的文字锚点 `(kind_cy, title_top, stat_cy)`。
    ///
    /// 原型 v2：`.detail-info{padding-bottom:4px}`；按钮行在信息列底部（距 Banner 底 26+4），
    /// `stat` 在按钮上方 `margin-top:16px`；`h1` 34/700 `margin:6px 0 8px`；`kind` 10/700。
    pub(crate) fn detail_text_anchors(&self) -> (f32, f32, f32) {
        let btn = self.detail_btn(0);
        let stat_cy = btn.top as f32 - 16.0 - 8.0;
        let title_top = stat_cy - 8.0 - 8.0 - 39.0;
        let kind_cy = title_top - 6.0 - 6.0;
        (kind_cy, title_top, stat_cy)
    }
    /// 详情页按钮：`i` = 0 播放全部 / 1 随机播放全部 / 2 加入歌单。
    ///
    /// 原型 v2 `.dbtn{height:38px;padding:0 20px;font-size:12px;gap:8px}`（图标 16）。
    pub(crate) fn detail_btn(&self, i: usize) -> RECT {
        let h = self.detail_hero();
        let y = h.bottom as f32 - 26.0 - 4.0 - 38.0;
        let w0 = detail_btn_w("播放全部");
        let w1 = detail_btn_w("随机播放全部");
        let w2 = detail_btn_w("加入歌单");
        let x0 = self.detail_info_x();
        let (x, w) = match i {
            0 => (x0, w0),
            1 => (x0 + w0 + 10.0, w1),
            _ => (x0 + w0 + 10.0 + w1 + 10.0, w2),
        };
        rect(x, y, w, 38.0)
    }
    /// 详情页表头 y（Banner margin-bottom 26 + 16/600 标题 ~21 + margin-bottom 10）
    pub(crate) fn detail_table_top(&self) -> f32 { self.detail_hero().bottom as f32 + 57.0 }
    pub(crate) fn detail_list_top(&self) -> f32 { self.detail_table_top() + THEAD_H }
    pub(crate) fn detail_list_h(&self) -> f32 {
        (self.main_y + self.main_h - 12.0 - self.detail_list_top()).max(0.0)
    }
    /// 歌单总览页「新建歌单」主按钮（右上 `.btn.sm`）
    pub(crate) fn pl_new_btn(&self) -> RECT {
        let w = sm_btn_w("新建歌单", true, true);
        rect(self.content_right() - w, self.head_actions_y(), w, 30.0)
    }
    /// 歌单详情头高度（原型 v2 `.pl-detail-top`：标题 30 + 引导 25 + 筛选框 38 = 93，表格 margin-top 20）
    pub(crate) fn pl_head_h(&self) -> f32 { 113.0 }
    /// 歌单头按钮组顶边（`.head-actions{padding-top:6px}`）
    fn pl_btn_y(&self) -> f32 { self.view_top() + PAD_TOP + 6.0 }
    pub(crate) fn pl_play_all_btn(&self) -> RECT {
        let w = sm_btn_w("播放全部", true, true);
        rect(self.content_right() - w, self.pl_btn_y(), w, 30.0)
    }
    /// 歌单详情页「随机播放」次按钮
    pub(crate) fn pl_shuffle_btn(&self) -> RECT {
        let p = self.pl_play_all_btn();
        let w = sm_btn_w("随机播放", false, true);
        rect(p.left as f32 - 8.0 - w, p.top as f32, w, 30.0)
    }
    pub(crate) fn pl_add_btn(&self) -> RECT {
        let s = self.pl_shuffle_btn();
        let w = sm_btn_w("添加歌曲", false, false);
        rect(s.left as f32 - 8.0 - w, s.top as f32, w, 30.0)
    }
    pub(crate) fn pl_rename_btn(&self) -> RECT {
        let a = self.pl_add_btn();
        let w = sm_btn_w("重命名", false, false);
        rect(a.left as f32 - 8.0 - w, a.top as f32, w, 30.0)
    }
    pub(crate) fn pl_done_btn(&self) -> RECT {
        let w = sm_btn_w("完成", true, false);
        rect(self.content_right() - w, self.pl_btn_y(), w, 30.0)
    }
    /// 歌单标题文字起点（色条 4 + gap 12）
    pub(crate) fn pl_title_x(&self) -> f32 { self.content_left() + 16.0 }
    pub(crate) fn pl_title_box(&self) -> RECT {
        let right = self.pl_head_text_right();
        rect(self.pl_title_x(), self.view_top() + PAD_TOP - 2.0,
             (right - self.pl_title_x()).clamp(120.0, 320.0), 34.0)
    }
    /// 歌单详情页筛选输入框（标题/统计下方，200×30）
    pub(crate) fn pl_filter_box(&self) -> RECT {
        rect(self.content_left(), self.view_top() + PAD_TOP + 63.0, 200.0, 30.0)
    }
    /// 歌单详情头左侧文字（标题 / 统计）的右边界：让开右侧按钮组 16px。
    pub(crate) fn pl_head_text_right(&self) -> f32 {
        (self.pl_rename_btn().left as f32 - 16.0).max(self.content_left() + 120.0)
    }
    pub(crate) fn pl_rows_top(&self) -> f32 { self.view_top() + PAD_TOP + self.head_h() }
    pub(crate) fn pl_row_h(&self) -> f32 { card_row_h() }
    pub(crate) fn pl_row(&self, i: usize) -> RECT {
        let rh = self.pl_row_h();
        rect(self.content_left(), self.pl_rows_top() + i as f32 * rh,
             self.content_w(), rh)
    }
    pub(crate) fn pl_view_h(&self) -> f32 {
        (self.main_y + self.main_h - 12.0 - self.pl_rows_top()).max(0.0)
    }
    pub(crate) fn pl_max_scroll(&self, n: usize) -> f32 {
        (n as f32 * self.pl_row_h() - self.pl_view_h()).max(0.0)
    }
    /// 删除键：行尾右侧（行 padding 12 + 26 宽按钮），悬停时显示。
    pub(crate) fn pl_delete_btn(&self, i: usize) -> RECT {
        let r = self.pl_row(i);
        let y = r.top as f32 + (self.pl_row_h() - 26.0) * 0.5;
        rect(r.right as f32 - 12.0 - 26.0, y, 26.0, 26.0)
    }

    // -----------------------------------------------------------------------
    // 设置页（整窗覆盖：侧栏 220 + 内容）
    // -----------------------------------------------------------------------
    pub(crate) fn settings_side_w(&self) -> f32 {
        (self.w * 0.2).clamp(170.0, 220.0).round()
    }
    pub(crate) fn settings_pad_top(&self) -> f32 { (self.w * 0.03).clamp(20.0, 34.0).round() }
    pub(crate) fn settings_nav(&self, i: usize) -> RECT {
        // 原型 v2 `.set-side{padding:24px 12px}`、h2 18/700 `padding:0 10px 20px`，
        // `.set-nav{height:38px;margin-bottom:2px}` → 导航从 24+24+20 = 68 起，行距 40。
        rect(12.0, 68.0 + i as f32 * 40.0, self.settings_side_w() - 24.0, 38.0)
    }
    pub(crate) fn settings_close_btn(&self) -> RECT {
        // 设计稿 `.set-close{right:22px;top:22px;32x32}`
        rect(self.w - 22.0 - 32.0, 22.0, 32.0, 32.0)
    }
    /// 内容区左缘：设计稿 `.set-main{padding: … clamp(18px,3.5vw,40px)}`，1200 宽下 40
    pub(crate) fn settings_main_x(&self) -> f32 {
        self.settings_side_w() + (self.w * 0.035).clamp(18.0, 40.0).round()
    }
    pub(crate) fn settings_main_w(&self) -> f32 {
        let pad = (self.w * 0.035).clamp(18.0, 40.0).round();
        (self.w - self.settings_side_w() - pad * 2.0).max(200.0)
    }
    /// 设置卡片宽度：`min(可用宽度, max-width:760)`。
    /// 所有设置卡片的绘制与内部控件几何都必须用它，不能再用 `settings_main_w`。
    pub(crate) fn settings_card_w(&self) -> f32 {
        self.settings_main_w().min(self.settings_panel_max_w())
    }
    /// 设置卡片最大宽度（设计稿 `.panel{max-width:760px}`）
    pub(crate) const fn settings_panel_max_w(&self) -> f32 { 760.0 }
    /// 设置页内容滚动视口（设计稿 `.set-main padding: clamp(20,3vw,34) ... 48`）
    pub(crate) fn settings_view(&self) -> RECT {
        let top = self.settings_pad_top();
        rect(self.settings_main_x(), top, self.settings_main_w(),
             (self.h - top - 48.0).max(0.0))
    }

    // -----------------------------------------------------------------------
    // 其他弹层
    // -----------------------------------------------------------------------
    pub(crate) fn confirm_card(&self, check: bool) -> RECT {
        // 原型 v2 `.modal-card{width:420px;padding:20px;border-radius:14}`：高度随内容
        let h = if check { 192.0f32 } else { 148.0f32 };
        rect((self.w - 420.0) * 0.5, (self.h - h) * 0.5, 420.0, h)
    }
    /// 确认框按钮：`check = true` 用带复选框的卡片；`labels` 为左→右按钮文案，
    /// 右对齐到卡片右内边距 20、按钮高 34、间距 10、宽度按文字实测。
    pub(crate) fn confirm_btn(&self, check: bool, labels: &[&str], i: usize) -> RECT {
        let c = self.confirm_card(check);
        let n = labels.len();
        let widths: Vec<f32> = labels.iter().map(|t| modal_btn_w(t)).collect();
        let total: f32 = widths.iter().sum::<f32>() + 10.0 * (n as f32 - 1.0);
        let mut x = c.right as f32 - 20.0 - total;
        let y = c.bottom as f32 - 20.0 - 34.0;
        for (k, w) in widths.iter().enumerate() {
            if k == i { return rect(x, y, *w, 34.0); }
            x += w + 10.0;
        }
        rect(x, y, 34.0, 34.0)
    }
    pub(crate) fn confirm_check(&self) -> RECT {
        let c = self.confirm_card(true);
        rect(c.left as f32 + 20.0, c.top as f32 + 103.0, 16.0, 16.0)
    }
    /// 沉浸页返回键（左上）
    pub(crate) fn imm_back_btn(&self) -> RECT { rect(18.0, 16.0, 34.0, 34.0) }
    /// 沉浸页歌词显示模式按钮（右下：34×34 圆形图标键）
    pub(crate) fn imm_lyric_mode_btn(&self) -> RECT {
        rect(self.w - 18.0 - 34.0, self.h - 18.0 - 34.0, 34.0, 34.0)
    }
    /// 歌词显示模式下拉菜单（贴右下图标键上方、右对齐；原型 v2 宽 112）
    pub(crate) fn imm_lyric_menu(&self) -> RECT {
        let b = self.imm_lyric_mode_btn();
        let w = 112.0;
        let h = 6.0 * 2.0 + 3.0 * 34.0;
        let top = (b.top as f32 - 8.0 - h).max(8.0);
        rect(b.right as f32 - w, top, w, h)
    }
    /// 下拉菜单第 i 项（0 原文 / 1 双语 / 2 翻译）
    pub(crate) fn imm_lyric_menu_item(&self, i: usize) -> RECT {
        let m = self.imm_lyric_menu();
        rect(m.left as f32 + 6.0, m.top as f32 + 6.0 + i as f32 * 34.0,
             (m.right - m.left) as f32 - 12.0, 34.0)
    }
    /// 沉浸页左栏中心 x
    pub(crate) fn imm_left_cx(&self) -> f32 { self.w * 0.25 }
    /// 沉浸页封面：返回 (x, y, size)。
    /// 原型 v2 `.imm-l .art{width:min(252px,52%); border-radius:14; margin-bottom:16px}`。
    pub(crate) fn imm_cover(&self) -> (f32, f32, f32) {
        let col_w = (self.w * 0.5 - 56.0).max(120.0);
        let cs = (col_w * 0.52).min(252.0);
        // 左栏纵向：封面 + 16 / 标题 28 / gap 6 / 副标题 16 / gap6+20 / 控制 52 / gap6+20 / 进度行 14
        let stack = cs + 184.0;
        let top = ((self.h - stack) * 0.5).max(64.0);
        (self.imm_left_cx() - cs * 0.5, top, cs)
    }
    pub(crate) fn imm_title_y(&self) -> f32 {
        let (_, y, cs) = self.imm_cover();
        y + cs + 16.0 + 14.0
    }
    pub(crate) fn imm_sub_y(&self) -> f32 { self.imm_title_y() + 28.0 }
    pub(crate) fn imm_ctrl_y(&self) -> f32 { self.imm_sub_y() + 8.0 + 6.0 + 20.0 + 26.0 }
    pub(crate) fn imm_play_c(&self) -> (f32, f32) {
        (self.imm_left_cx(), self.imm_ctrl_y())
    }
    pub(crate) fn imm_prev_c(&self) -> (f32, f32) {
        (self.imm_left_cx() - 64.0, self.imm_ctrl_y())
    }
    pub(crate) fn imm_next_c(&self) -> (f32, f32) {
        (self.imm_left_cx() + 64.0, self.imm_ctrl_y())
    }
    /// 沉浸页进度轨：返回 (x, y, w, h)。
    /// 原型 v2 `.imm-progress{width:min(360px,78%);gap:10px;margin-top:20px}` 两侧时间各 32。
    pub(crate) fn imm_progress(&self) -> (f32, f32, f32, f32) {
        let col_w = (self.w * 0.5 - 56.0).max(160.0);
        let total = (col_w * 0.78).min(360.0);
        let w = (total - 2.0 * (32.0 + 10.0)).max(80.0);
        let y = self.imm_ctrl_y() + 59.0 - 1.5;
        (self.imm_left_cx() - total * 0.5 + 42.0, y, w, 3.0)
    }
    /// 沉浸页歌词列（右栏 padding: 120px 10% 72px 3%）
    pub(crate) fn imm_lyric_x(&self) -> f32 { self.w * 0.515 }
    pub(crate) fn imm_lyric_w(&self) -> f32 { self.w * 0.435 }
    /// 沉浸页歌词区顶部（原型 v2 padding-top 120）
    pub(crate) fn imm_lyric_top(&self) -> f32 { 120.0_f32.min(self.h * 0.35).max(30.0) }
    /// 沉浸页歌词区底部（原型 v2 padding-bottom 72）
    pub(crate) fn imm_lyric_bottom(&self) -> f32 { (self.h - 72.0).max(self.imm_lyric_top() + 52.0) }
    /// 当前播放歌词所在中线：整窗垂直居中（上下留白只管可见范围，不挪动高亮行）
    pub(crate) fn imm_lyric_mid(&self) -> f32 { self.h * 0.5 }
    /// 多选浮动条
    pub(crate) fn sel_bar(&self) -> RECT {
        let (w, h) = (528.0, 44.0);
        rect(self.main_x + (self.main_w - w) * 0.5, self.bar_y - h - 18.0, w, h)
    }
    pub(crate) fn sel_btn(&self, i: usize) -> RECT {
        let b = self.sel_bar();
        let bw = 96.0;
        let gap = 8.0;
        let x = b.left as f32 + 12.0 + 96.0 + 12.0 + i as f32 * (bw + gap);
        rect(x, b.top as f32 + 7.0, bw, 30.0)
    }
    pub(crate) fn empty_add_btn(&self) -> RECT {
        let w = sm_btn_w("添加音乐文件夹", true, true);
        let mid = self.main_y + self.main_h * 0.5;
        rect(self.main_x + self.main_w * 0.5 - w * 0.5, mid + 30.0, w, 30.0)
    }
    /// 内容区头部右上：定位键（不是设计稿的主要元素，保留能力）
    pub(crate) fn locate_btn(&self) -> RECT {
        rect(self.content_right() - 38.0, self.main_y + self.main_h - 52.0, 34.0, 34.0)
    }
    // -----------------------------------------------------------------------
    // 面板脏矩形（增量重绘）
    // -----------------------------------------------------------------------
    pub(crate) fn title_panel(&self) -> RECT {
        rect(self.main_x, 0.0, self.main_w, TOPBAR_H)
    }
    pub(crate) fn side_panel(&self) -> RECT {
        rect(0.0, 0.0, self.side_w, self.side_h)
    }
    pub(crate) fn main_panel(&self) -> RECT {
        rect(self.main_x, self.main_y, self.main_w, self.main_h)
    }
    pub(crate) fn bar_panel(&self) -> RECT {
        rect(self.bar_x, self.bar_y - 2.0, self.bar_w, self.bar_h + 2.0)
    }

    /// 右键菜单（`n_items` 个动作 + `n_seps` 条分隔线，padding 6）
    pub(crate) fn ctx_rect(&self, x: f32, y: f32, n_items: usize, n_seps: usize) -> RECT {
        let w = CTX_W;
        let h = n_items as f32 * CTX_ITEM_H + n_seps as f32 * CTX_SEP_H + 12.0;
        rect(x.min(self.w - w - 8.0).max(8.0), y.min(self.h - h - 8.0).max(8.0), w, h)
    }
    /// 第 i 个动作项矩形：`sep_after` 表示分隔线插在第几项之后（`i > k` 时整行下移一格）。
    pub(crate) fn ctx_item(&self, menu: RECT, i: usize, sep_after: Option<usize>) -> RECT {
        let extra = if sep_after.is_some_and(|k| i > k) { CTX_SEP_H } else { 0.0 };
        let y = menu.top as f32 + 6.0 + i as f32 * CTX_ITEM_H + extra;
        rect(menu.left as f32 + 6.0, y, (menu.right - menu.left) as f32 - 12.0, CTX_ITEM_H)
    }
    /// 分隔线矩形（1px 线，左右内缩 4）
    pub(crate) fn ctx_sep(&self, menu: RECT, after_items: usize) -> RECT {
        let y = menu.top as f32 + 6.0 + after_items as f32 * CTX_ITEM_H + 5.0;
        rect(menu.left as f32 + 10.0, y, (menu.right - menu.left) as f32 - 20.0, 1.0)
    }

    /// Toast / OSD 轻提示卡片：水平居中、贴在底栏上方。
    pub(crate) fn toast_card(&self, w: f32, h: f32) -> RECT {
        let y = (self.bar_y - h - 18.0).max(12.0);
        rect((self.w - w) * 0.5, y, w, h)
    }
    /// 提示卡片
    pub(crate) fn tip_card(&self, cx: f32, anchor_top: f32, w: f32, h: f32) -> RECT {
        let x = (cx - w * 0.5).min(self.w - w - 8.0).max(8.0);
        let y = if anchor_top >= h + 18.0 { anchor_top - h - 10.0 } else { anchor_top + 18.0 };
        rect(x, y.min(self.h - h - 8.0).max(4.0), w, h)
    }
    pub(crate) fn tip_progress_card(&self, pct: f32, w: f32, h: f32) -> RECT {
        let (px, py, pw, ph) = self.progress();
        self.tip_card(px + pw * pct.clamp(0.0, 1.0), py - ph, w, h)
    }
    pub(crate) fn tip_vol_card(&self, w: f32, h: f32) -> RECT {
        let (tx, ty, tw, th) = self.volume(true);
        let cx = tx + tw * 0.5;
        let x = (cx - w * 0.5).min(self.w - w - 8.0).max(8.0);
        let y = (ty + th + 8.0).min(self.h - h - 6.0);
        rect(x, y, w, h)
    }
}

pub(crate) fn rect(x: f32, y: f32, w: f32, h: f32) -> RECT {
    RECT { left: x as i32, top: y as i32, right: (x + w) as i32, bottom: (y + h) as i32 }
}

/// 队列整页的列锚点，由 `Layout::queue_cols` 一次算出。
pub(crate) struct QueueCols {
    pub(crate) drag_cx: f32,
    pub(crate) num_cx: f32,
    pub(crate) thumb_x: f32,
    pub(crate) info_x: f32,
    pub(crate) info_w: f32,
    pub(crate) album_x: f32,
    pub(crate) album_w: f32,
    pub(crate) dur_right: f32,
    pub(crate) rm_cx: f32,
}

/// 按钮内容几何常量：`widgets::button` 与按钮宽度测量共用同一组数字，
/// 避免"测量按图标 + gap、绘制按另一组"错开 1–2px。
/// 原型 v2：`.btn svg{14; gap 7}`，`.dbtn svg{16; gap 8}`。
pub(crate) const BTN_ICON: f32 = 14.0;
pub(crate) const BTN_GAP: f32 = 7.0;
/// 图标 + 间距占用的宽度（`widgets::button_content` 小/中号按钮的总宽就是 文字宽 + 这个值）
pub(crate) const BTN_ICON_GAP: f32 = BTN_ICON + BTN_GAP;
pub(crate) const BTN_ICON_LG: f32 = 16.0;
pub(crate) const BTN_GAP_LG: f32 = 8.0;
pub(crate) const BTN_PAD_X_LG: f32 = 20.0;

/// 胶囊按钮宽度：`padding*2 + 图标+间距 + 实测文字`（向上取整到像素）。
pub(crate) fn pill_w(text: &str, fs: i32, wt: i32, pad_x: f32, icon_w: f32) -> f32 {
    let tw = crate::render::gfx::measure_w(text, fs, wt);
    (pad_x * 2.0 + icon_w + tw).ceil()
}
/// 小号按钮（`.btn.sm`：高 30、padding 0 13、字号 11、主 700 / 次 500）。
pub(crate) fn sm_btn_w(text: &str, primary: bool, icon: bool) -> f32 {
    let wt = if primary { crate::theme::scale::W_BOLD } else { crate::theme::scale::W_MED };
    pill_w(text, crate::theme::scale::F_XS, wt, 13.0, if icon { BTN_ICON_GAP } else { 0.0 })
}
/// 页内工具胶囊（`.tool-btn`：高 30、padding 0 13、图标 13 + gap 6、字号 11）。
pub(crate) fn tool_btn_w(text: &str) -> f32 {
    let tw = crate::render::gfx::measure_w(text, crate::theme::scale::F_XS,
                                          crate::theme::scale::W_REG);
    (26.0 + 13.0 + 6.0 + tw).ceil()
}
/// 确认框按钮宽度（`.modal-actions button{padding:0 18px;font-size:12px;font-weight:600}`）。
pub(crate) fn modal_btn_w(text: &str) -> f32 {
    pill_w(text, crate::theme::scale::F_SM, crate::theme::scale::W_SEMI, 18.0, 0.0)
}

/// 详情页按钮宽度：原型 v2 `.dbtn{padding:0 20px}` + 图标 16 + `gap 8` + 实测文字。
pub(crate) fn detail_btn_w(text: &str) -> f32 {
    pill_w(text, crate::theme::scale::F_SM, crate::theme::scale::W_BOLD,
           BTN_PAD_X_LG, BTN_ICON_LG + BTN_GAP_LG).max(84.0)
}

pub(crate) fn rect_hit(r: &RECT, x: f32, y: f32) -> bool {
    x >= r.left as f32 && x < r.right as f32 && y >= r.top as f32 && y < r.bottom as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_geometry_is_consistent() {
        let l = Layout::new(1200.0, 800.0);
        assert_eq!(l.side_w, 240.0);
        assert_eq!(l.main_x, 240.0);
        assert!(l.bar_y + l.bar_h <= 800.0);
        let play = l.play_all_btn();
        assert!(play.left as f32 >= l.main_x);
        assert!(play.right as f32 <= l.main_x + l.main_w);
        // 行高与视口非负
        assert!(l.list_view_h(View::AllSongs) >= 0.0);
    }

    #[test]
    fn topbar_and_queue_controls_never_overlap() {
        for w in [960.0, 1200.0, 1600.0] {
            let l = Layout::new(w, 800.0);
            for i in 2..6 {
                assert!(l.topbar_btn(i).right <= l.topbar_btn(i + 1).left, "w={w} i={i}");
            }
            for i in 0..7 {
                let r = l.topbar_btn(i);
                assert!(r.right <= l.w as i32 && r.left >= l.main_x as i32);
            }
            let qc = l.queue_cols();
            assert!(qc.thumb_x < qc.info_x);
            assert!(qc.album_x > qc.info_x);
            assert!(qc.dur_right > qc.album_x);
            assert!(qc.rm_cx > qc.dur_right);
            assert!(qc.rm_cx < l.content_right());
        }
    }

    #[test]
    fn columns_stay_inside_content() {
        let l = Layout::new(1200.0, 800.0);
        let (tx, ax, alx, right) = l.cols();
        assert!(tx < ax && ax < alx && alx < right);
        assert!(right <= l.main_x + l.main_w);
    }

    /// 设计稿 `grid-template-columns:36px 2fr 1fr 1fr 50px`：
    /// 歌曲列应是歌手/专辑列的两倍宽，且三列比不随窗宽变化。
    #[test]
    fn song_columns_keep_the_design_two_one_one_ratio() {
        for w in [820.0, 1200.0, 1600.0] {
            let l = Layout::new(w, 800.0);
            let (tx, ax, alx, right) = l.cols();
            let title = ax - COL_GAP - tx;
            let artist = alx - COL_GAP - ax;
            let album = (right - COL_DUR - COL_GAP) - alx;
            assert!((title / artist - 2.0).abs() < 0.02, "w={w} title/artist");
            assert!((artist / album - 1.0).abs() < 0.02, "w={w} artist/album");
            // 时长列右缘必须落在内容内缘，行底才不会被切
            assert!((right - (l.content_right() - COL_PAD)).abs() < 0.5);
        }
    }

    /// 搜索结果页歌手 / 专辑各只占一行卡片，下面给歌曲表留出连续空间。
    #[test]
    fn search_sections_keep_one_card_row_each() {
        for w in [960.0, 1200.0, 1600.0] {
            let l = Layout::new(w, 800.0);
            let sl = l.search_layout(20, 20, 100);
            assert!(sl.artist_card(&l, sl.artist_cols - 1).top
                == sl.artist_card(&l, 0).top);
            assert!(sl.album_card(&l, sl.album_cols - 1).top
                == sl.album_card(&l, 0).top);
            assert!(sl.albums_title_y > sl.artist_cards_top + SEARCH_ARTIST_CARD_H);
            assert!(sl.table_top >= sl.album_cards_top + SEARCH_ALBUM_CARD_H);
            assert!(sl.list_top > sl.table_top);
        }
    }

    /// 详情页三个按钮（播放全部 / 随机播放全部 / 加入歌单）互不重叠且在 Banner 内。
    #[test]
    fn detail_buttons_stay_ordered_inside_banner() {
        for w in [900.0, 1200.0] {
            let l = Layout::new(w, 800.0);
            let hero = l.detail_hero();
            let mut prev_right = f32::MIN;
            for i in 0..3 {
                let b = l.detail_btn(i);
                assert!(b.left as f32 >= prev_right, "w={w} button {i} overlaps previous");
                assert!(b.right as f32 <= hero.right as f32, "w={w} button {i} leaves banner");
                assert!(b.top as f32 >= hero.top as f32 && b.bottom as f32 <= hero.bottom as f32);
                prev_right = b.right as f32;
            }
        }
    }

    /// 底栏三段（左曲目 / 中传输 / 右音量）在 900 与 1200 宽下互不重叠。
    #[test]
    fn bar_three_columns_stay_apart() {
        for w in [900.0, 1200.0] {
            let l = Layout::new(w, 800.0);
            let left_right = l.bar_text_right();
            let (px, _, pw, _) = l.progress();
            let (left_time_x, right_right) = l.progress_time_x();
            let center_left = (left_time_x - 34.0).min(px);
            let center_right = right_right.max(px + pw);
            let (vx, _, _, _) = l.volume(true);
            let (vbx, _) = l.vol_btn_c();
            let right_left = vx.min(vbx - 15.0);
            assert!(left_right <= center_left + 0.01,
                "w={w}: left ends {left_right} > center starts {center_left}");
            assert!(center_right <= right_left + 0.01,
                "w={w}: center ends {center_right} > right starts {right_left}");
        }
    }

    /// 歌单详情头（`.pl-detail-top`）在任何窗宽下都不重叠：左侧色条 + 标题 + 统计 + 筛选框，
    /// 右侧 重命名 → 添加歌曲 → 随机播放 → 播放全部。
    #[test]
    fn playlist_header_fits_at_narrow_and_wide_windows() {
        for w in [960.0, 1200.0, 1600.0] {
            let l = Layout::new(w, 800.0);
            let f = l.pl_filter_box();
            let r = l.pl_rename_btn();
            let a = l.pl_add_btn();
            let s = l.pl_shuffle_btn();
            let p = l.pl_play_all_btn();
            assert!(f.left as f32 >= l.content_left(), "w={w} filter leaves left");
            assert!(f.right as f32 <= l.content_right(), "w={w} filter leaves right");
            assert!(r.right <= a.left && a.right <= s.left && s.right <= p.left, "w={w} buttons overlap");
            assert!(p.right as f32 <= l.content_right(), "w={w} buttons leave content");
            assert_eq!(r.top, a.top);
            assert_eq!(a.top, s.top);
            assert_eq!(s.top, p.top);
            // 筛选框在标题/统计下方，不与按钮组同一行
            assert!(f.top > p.bottom, "w={w} filter must sit below the title row");
            // 文字区至少留出 220
            let tr = l.pl_head_text_right();
            assert!(tr - l.content_left() >= 220.0, "w={w} text area too narrow: {}", tr - l.content_left());
            // 表格头在筛选框与按钮组之下，留出 16px 以上
            let table = l.table_top(View::Playlist(0));
            assert!(table >= f.bottom as f32 + 16.0, "w={w} table too close to filter");
            assert!(table >= p.bottom as f32 + 16.0, "w={w} table too close to buttons");
            // 添加页与详情页共用同一页头高度
            assert_eq!(l.table_top(View::PlaylistAdd(0)), table);
        }
    }

    /// 删除键在行尾右侧（padding 12 + 26 宽），悬停时显示，不再画常显箭头。
    #[test]
    fn playlist_delete_btn_sits_at_row_end() {
        for w in [960.0, 1200.0] {
            let l = Layout::new(w, 800.0);
            for i in 0..3 {
                let d = l.pl_delete_btn(i);
                let r = l.pl_row(i);
                assert!((d.right as f32 - (r.right as f32 - 12.0)).abs() < 1.0);
                assert!(d.top >= r.top && d.bottom <= r.bottom);
            }
        }
    }

    /// 首页页头：「歌手」次按钮与「播放全部」主按钮在标题右侧、互不重叠且在内容区内。
    #[test]
    fn home_head_actions_fit_inside_content() {
        for w in [960.0, 1200.0, 1600.0] {
            let l = Layout::new(w, 800.0);
            let a = l.home_artists_btn();
            let p = l.play_all_btn();
            assert!(a.left as f32 >= l.content_left(), "w={w} artists button leaves content");
            assert!(a.right + 8 <= p.left, "w={w} home buttons overlap");
            assert!(p.right as f32 <= l.content_right(), "w={w} play-all leaves content");
            assert_eq!(a.top, p.top);
            // 网格工具胶囊在页头右侧
            let g0 = l.grid_tool_btn(0);
            let g1 = l.grid_tool_btn(1);
            assert!(g0.right + 8 <= g1.left, "w={w} tool buttons overlap");
            assert!(g1.right as f32 <= l.content_right(), "w={w} tool buttons leave content");
            assert!(g0.left as f32 >= l.content_left());
        }
    }

    /// 按钮宽度测量与绘制共用同一组常量（`.btn` 图标 14 + gap 7，`.dbtn` 图标 16 + gap 8）。
    #[test]
    fn button_geometry_constants_are_shared() {
        assert_eq!(BTN_ICON + BTN_GAP, BTN_ICON_GAP);
        assert_eq!(BTN_ICON_GAP, 21.0);
        assert_eq!(BTN_ICON_LG + BTN_GAP_LG, 24.0);
        assert_eq!(BTN_PAD_X_LG, 20.0);
    }

    /// 顶栏从窗口顶部开始，不能加 main_y；否则按钮/搜索框会掉到内容区上。
    #[test]
    fn topbar_controls_stay_inside_the_topbar() {
        let l = Layout::new(1200.0, 800.0);
        for i in 0..7 {
            let r = l.topbar_btn(i);
            assert!(r.top >= 0 && r.bottom <= TOPBAR_H as i32, "topbar button {i} out of band");
        }
        let s = l.search_box();
        assert!(s.top >= 0 && s.bottom <= TOPBAR_H as i32, "search box out of topbar");
        assert!(s.left as f32 >= l.main_x);
        // 首页直接是全部歌曲列表：标题在表头上方，表头与行按列表页同构
        assert!(l.home_table_top() > l.home_hello_y());
        assert!(l.home_list_top() > l.home_table_top());
        assert!(l.home_list_h() > 0.0);
    }
}
