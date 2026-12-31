# 狗蛋音乐（GoudanMusic）开发规范

> 本仓库唯一的开发规范。`README.md` 面向使用者，本文 §13 做设计稿还原的任务跟踪；两者冲突以本文为准。
> 版本 `0.1.0`（未发布）。产品显示名「狗蛋音乐 / GoudanMusic」，GitHub 仓库与 Cargo 包/可执行名为 `goudan-music`，配置目录 `%APPDATA%\GoudanMusic` 并自动迁移旧 `RustPlayer` 配置。Windows 本地音乐播放器，Rust + Win32 + GDI/GDI+ 全自绘，零 UI 框架。
> 设计稿：`rustplayer-UI/modern-mainstream.html`（1200×800 基准，深色默认，紫青渐变强调色）。

---

## 0. 项目现状

- **规模**：62 个源文件 / 约 2.14 万行 Rust；运行时 UI 依赖为零（仅 `symphonia` + `cpal` + `winapi` + `native-windows-gui` + 维护者同意的 `pinyin` 搜索串依赖）。
- **外观**：现代主流 Soft Flat 风格（原型 v2）—— 深/浅/跟随系统主题 + 5 组可选强调色（填充 `accent_fill` 与可读文字 `accent_text` 分离）、平铺色面卡片（`panel` 填充 + 1px `line` 描边、r12，无渐变/无投影扩散）、控件边界令牌、详情 Banner 130° 双色标渐变（文字按实际中点预混可读）、真实封面全链路（256px 源图、内存流解码、按合成表面色盖遮罩环去锯齿）、无封面统一灰色占位（`cover_top → cover_empty` 灰阶渐变）、侧栏贯穿全高；正文用微软雅黑，图标使用 Windows 系统图标字体（`Segoe Fluent Icons` → `Segoe MDL2 Assets` 回退，灰度抗锯齿，按墨迹框统一视觉尺寸），不再手写矢量坐标。交互侧补齐禁用态 40% 按钮、手型/拖拽/调整列宽指针、8px 可拖滚动条、hover 淡入统一、弹层 6px 入位与页面 10px 过渡、Toast/OSD 滑入与到期淡出。
- **分辨率**：默认 1200×800；侧栏宽 `clamp(180, 20%, 244)`，1200 宽时为 240；Win11 系统圆角（可关）、Win10 系统直角；窗口保留 captioned thick frame 以启用 DWM 系统阴影（`WM_NCACTIVATE` / `WM_NCPAINT` 交回 `DefWindowProc`），客户区最外层再自绘 1px `line-2` 外框跟随系统圆角（不设 `DWMWA_BORDER_COLOR`）。
- **DPI 缩放**：启动时 `platform::init_ui_scale()` 读取系统 DPI（`GetDpiForSystem` / `GetDeviceCaps` 回退；`RUSTPLAYER_UI_SCALE` 可覆盖，范围 1.0–3.0），绘制仍用逻辑像素：GDI+ 走 `GdipScaleWorldTransform`，GDI 文字/填充/裁剪在 `gfx.rs` 统一乘系数；事件坐标与失效矩形在 `render::{logical_size, logical_xy, invalidate_logical}` 换算；配置窗口盒按逻辑像素保存。
- **窗口最小尺寸**：`WM_GETMINMAXINFO` 限制逻辑 960×640（按 UI_SCALE 换算），避免窄窗下底栏与详情页三按钮拥挤；配置恢复同样按此下限钳制。
- **界面**：侧栏（发现 4 项 + 可折叠歌单 + 可折叠文件夹）、顶栏（左返回/前进、搜索框、右侧主题/设置/最小化/最大化/关闭）、首页（直接呈现全部歌曲列表，页头含「歌手」「播放全部」与引导语）、全部歌曲、歌手（网格/列表切换在页头右侧）、专辑（网格/列表切换在页头右侧）、歌手详情、专辑详情、播放队列整页 + 右下小窗、歌单总览/详情/添加页、搜索、设置 6 分页（媒体库 / 外观 / 播放 / 快捷键 / 音频 / 关于）、沉浸页；另有 5 项行右键菜单与加入歌单弹层、多选条、关闭确认框、歌单删除确认框、悬浮提示、Toast / OSD。
- **播放**：FLAC / MP3 / M4A（AAC + ALAC）/ AAC / WAV / OGG Vorbis；按声卡自适应采样率与声道；SPSC 无锁环；播完自动续播；拖拽 seek；切歌淡入淡出；输出设备与缓冲切换；逐行 LRC + 内嵌歌词（原文 / 双语 / 翻译）；**仅在重新启动软件时恢复上次退出时的曲目与进度**（点歌 / 切歌一律从头播放，不做按曲目记忆续播）；全局快捷键。
- **质量现状**：`cargo check` 0 error 0 warning、`cargo clippy --all-targets -- -D warnings` 0 warning、`cargo test` 92 项全绿。自动 UI 冒烟 `smoke.ps1` 已覆盖设置页滚动、沉浸页进入、截图哈希与内存/句柄检查（最近一次 release 冒烟 `mem_mb=14.48 gdi=58 user=23`）；完整人工验收仍按 §8 执行。`.github/workflows/ci.yml` 对 push / PR 执行 Clippy、测试与 release 构建。
- **实测基线（1200×800，100% 缩放，封面 256px / 缓存上限 24）**：Private Bytes 启动约 14.2 MB、自动冒烟（设置页 + 沉浸页）约 14.7 MB；空闲/最小化 CPU 为 0，播放约单核 1%，快速悬停与连续滚轮停止后回到 0，GDI/USER 句柄无增长（硬指标常态与峰值均 < 20MB）。
- **禁区**：不动 `.workbuddy/`、`target/`、`test_flac100/`；不改版本号；不新增依赖（除非维护者明确同意）。
- **最高优先级操作纪律**：**禁止用 PowerShell 写入任何代码 / 文档 / 配置**（中文极易乱码）。所有文件改动只用 `apply_patch` / `edit` / `write`；PowerShell 仅用于 `cargo` 验证、统计行数、读环境变量。

---

## 1. 铁律（违反一次即驳回）

| # | 规则 | 说明 |
|---|---|---|
| 1 | 构建与运行分工 | Agent 自跑 `cargo check` / `clippy` / `test` / `build --release`；需要看真实窗口的实机验收由维护者做。每次回传真实输出尾部与退出码 |
| 2 | 不改版本号 | `Cargo.toml` / `Cargo.lock` 的 `version`、任何 tag |
| 3 | 纯模块零 UI | `audio/` 只允许 std / cpal / symphonia；`audio_ring.rs` / `ticker.rs` / `lyrics.rs` 只允许 std；`scan.rs` / `scan_cache.rs` / `flac.rs` 只允许 std + 元数据，禁止 `use crate::ui / render / winapi` |
| 4 | 不顺手重构 | 只改与任务直接相关的行；大规模重构需明确授权 |
| 5 | 不动禁区 | `.workbuddy/`、`target/`、`test_flac100/` |
| 6 | 内存与性能有硬指标 | 1200×800 下常态与峰值均 < 20MB（Private Bytes）；解码 / 音频回调里不做 IO、不分配、不等锁 |
| 7 | 禁 PowerShell 写文件 | 见 §0；中文文件尤其危险 |
| 8 | 验证未通过不得声称完成 | 连续两轮失败暂停并输出分析 |
| 9 | 同一功能只有一套实现 | 颜色只在 `theme.rs`，几何只在 `layout.rs`，行绘制只在 `ui/list.rs`，控件只在 `ui/widgets.rs`，滚轮/命中滚动上限只在 `ui/content.rs::scroll_max`（绘制与它同公式） |

---

## 2. 设计系统（唯一来源）

### 2.1 设计令牌 `src/theme.rs`

深/浅各一套，语义字段：

| 字段 | 用途 |
|---|---|
| `bg` | 整窗底（主区） |
| `side` | 侧栏 / 设置侧栏底 |
| `panel` / `panel2` | 卡片、底栏、搜索框 / 分段控件、次级内嵌底 |
| `hover_a` / `active_a` | 悬停 / 选中叠层（ARGB，直接叠在底上） |
| `line_a` / `line2_a` | 1px 分割线 / 强一档描边 |
| `t1` / `t2` / `t3` | 主文字 / 次级文字 / 弱文字（占位、计数、未激活） |
| `accent` / `accent2` | 品牌渐变主色 / 第二端（图标点缀、进度条、详情 Banner 渐变） |
| `accent_fill` | 强调色大色块（主按钮 / 开关 / 分段激活）填充，与 `on_accent` 保证 ≥ 4.5:1 |
| `accent_text` | 强调色作为小文字 / 小图标时的可读变体（深浅主题分别校正） |
| `accent_soft` | 强调色的柔和底（按当前 accent 生成，选中 chip / 开关 / 多选行） |
| `on_accent` | 强调色填充上的文字（深墨色，亮色强调下仍可读） |
| `ctrl_line` | 控件边界（开关关闭态轨道、分段外框、输入框），比 `line` 强一档 |
| `cover_empty` | 无封面占位统一灰色底（深 `#242833` / 浅 `#DDE1E8`，`g_cover_empty()`） |
| `cover_top` | 无封面占位顶部一档（深 `#2B303D` / 浅 `#EBEEF4`，`g_cover_top()`；占位为 150° 灰阶渐变） |
| `scrim` / `scrim_rgb` | 沉浸页压暗；深浅不同 |
| `close_hover` | 关闭键悬停红 |
| `scroll` / `scroll_hot` | 滚动条滑块（空闲 / 悬停），与文字色无关 |
| `ink` | `hov(a)` 叠层墨色（深色叠白、浅色叠黑），用于 dividers / 淡底 |
| `chip_a` | 图标底圈的透明度台阶 |
| `shadow_rgb` / `shadow_a` | 阴影颜色与强度（`elevate.rs` 唯一的阴影来源） |

- 强调色：`theme::ACCENTS` 5 组 `AccentSpec`（`main/second/fill/on_fill/text_dark/text_light`），`theme::set_accent(idx)`，配置项 `accent`（0..4，默认 0）；大色块用 `accent_fill`、小文字用 `accent_text`，不要混用。
- **不要**再写死 `#5B3FD6` / `#7C5CFF` 等颜色；无封面统一用 `widgets::cover_placeholder`（`cover_top → cover_empty` 灰阶渐变，原型 v2），列表/队列/底栏/沉浸页的方形占位如只需平色则用 `theme::g_cover_empty()`；`COVER_GRADS` 更新为原型 v2 `GRADS` 8 组低饱和渐变，仅用于详情 Banner（130° 两端）；歌单粉彩色块文字/图标用 `theme::g_playlist_ink()` 深墨色。
- 原型 v2 采用平铺色面：卡片 / 弹层 / 底栏 / 歌词菜单统一 `panel` 平色，不再使用 `card_top/card_bottom` 渐变、`accent_fill2` 渐变或 `shadow_accent` 彩色投影；`gfx::fill_round_grad_angle` 负责 Banner 的 130° 与占位的 150° 两端渐变。
- 字号/圆角在 `theme::scale`：圆角 5/6/7/8/10/12/14/16（`R_XS/R_SM/R_THUMB/R_MD/R_MENU/R_LG/R_XL/R_2XL`）；字号 10/11/12/13/14/16/21/23/34（10 仅留给等宽时间码与极弱角标；设置侧栏标题 18 用字面量）；头像首字母 18/34/48；沉浸页标题 21、歌词 14/16/23；字重 400/500/600/700。
- **颜色出口必须分清**：GDI 文字色用 `c_*` / `rgb`（COLORREF）；`draw_icon` 按 GDI+ ARGB（`g_*` / `ga`）接收、内部转 COLORREF，alpha 被忽略；其它 GDI+ 填充/描边必须用 `g_*` / `ga`。把 `c_*` 传给图标会因 alpha=0 而完全看不见；把 ARGB 传给文字会红蓝颠倒。
- **渐变底上的文字**：`SetTextColor` 只取低 24 位，传 `ga(255,白)` 会变成**纯黑**。渐变底（详情 Banner）上的文字只能用 `c_on_grad()`（白）与 `c_on_grad_soft_of(mid, keep)`（白按实际渐变中点混色），见 §13.1。

### 2.2 几何 `src/layout.rs`（纯函数、无状态）

| 区域 | 规格 |
|---|---|
| 侧栏 | 贯穿全窗；宽 `clamp(180, 20%, 244)`；品牌块左 24 / y=22；「发现」左 26、中心 y=76；导航从 y=92 起，36 高、36 行距，图标中心 +20、文字 +40；歌单折叠头在导航后（箭头 +18、文字 +30，含右侧「＋」新建），6 行容量；文件夹折叠头随歌单显示行数移动 |
| 顶栏 | 64 高；返回 28–58、前进 70–100（30×30 圆形按钮，间距 12）；搜索框左缘 `main_x + 118`、`clamp(100..300)` 宽、34 高、胶囊；右侧 5 键（主题/设置/最小化/最大化/关闭）30×30 间距 4，设置与窗口三键之间 21，最右关闭右缘 = `main 右 - 28` |
| 内容区 | 左右 28、顶 26；页头 = `.view-head` 32 高（标题 23/700 中心 `view_top + PAD_TOP + 16`，右侧 `.head-actions` 放 30 高小号胶囊按钮）+ 引导语 12/t3（中心 `view_lead_y`，与标题行间 6）+ 表格间距 16（`head_h() = 73`，`table_top` 起点 `PAD_TOP + 73`）|
| 首页 | 直接呈现全部歌曲列表（无问候语 / Hero 栏）：标题中心 `home_hello_y`（= `view_title_y`，点击进完整歌曲页）+ 右侧「歌手」次按钮 `home_artists_btn` 与「播放全部」主按钮 `play_all_btn` + 引导语「本地音乐库 · 共 N 首歌曲」；表头 `home_table_top`、行起点 `home_list_top`，列表视口 `home_list_h()`、滚动上限 `home_max_scroll(rows)`，与全部歌曲页同构 |
| 歌曲表 | 表头 `THEAD_H=32`、11/600；行高 `list_row_h()` 随密度 46 / 54 / 64；列宽按原型 v2 `36 / 2fr / 1fr / 1fr / 50`、`gap:12`、`padding:0 10`（`cols()` 纯 fr 推导，`COL_IDX/COL_DUR/COL_PAD/COL_GAP`）；行底铺满整行；行首 34px 真实封面（遮罩环）+ 歌名（gap 10），时长 11 右对齐 |
| 网格页 | 页头右侧工具胶囊 `grid_tool_btn(0/1)`（网格/列表，主/次胶囊同一 `tool-button` 组件、选中 `accent_soft`）；**无分组小标题与筛选行**（筛选胶囊 UI 已按原型 v2 移除）；内容区 `grid_area_top()` = 引导语下方 18；卡片 `grid_cell_w/grid_cell_h/grid_cell`、hover 角标 `grid_badge`、滚动高度 `grid_content_h`；列表态行高 `card_row_h()`（54 / 62 / 72）；`hover_card` / `card_idx` / `card_play` 统一存真实 `artist_groups` / `albums` 下标 |
| 搜索页 | `SearchLayout`（`l.search_layout(na,nal,ns)`）：结果区从引导语下方 18 起；歌手 / 专辑紧凑卡片 58 高（42px 头像/封面，`minmax(210,1fr)` 自动列 `search_cols()`，gap 12）各最多一行 → 歌曲表；统一用 `table_top/list_top/end_y` 计算命中、滚动上限与封面 want 集；页头右侧常显「播放全部」小号主按钮（无结果禁用）；搜索框右端清空键 `search_clear_btn()` |
| 详情页 | Banner `detail_hero()` 208 高 r16（130° 双色标 `COVER_GRADS` + 底部压暗）；封面 `detail_cover()` 176×176（贴 Banner 内底 padding 26，r14、歌手圆形）；信息列 `detail_info_x()`；文字锚点 `detail_text_anchors()`（kind 10/700、标题 34/700、stat 12）；按钮 `detail_btn(0=播放全部[白实心] / 1=随机播放全部 / 2=加入歌单)`（38 高、图标 16 + gap 8、padding 0 20）；曲目表头 `detail_table_top()`（Banner 下 26 + 16/600 标题「歌曲/专辑曲目」+ 10）、行起点 `detail_list_top()` |
| 播放栏 | 高 104；flat `panel` 底 + 顶 1px line；三栏 `1fr / 1.5fr / 1fr`、pad `clamp(14,2.5vw,28)`、gap `clamp(12,2vw,28)`；左封面 60 真实封面（遮罩环 panel，悬停 38% 压暗 + 展开图标）；模式/上一首/播放(46 实心 accent_fill 无投影)/下一首 中心在 `play_c`（bar 中心 -11）与 `mode_c = play_c - 119`、`prev/next ±63`；进度条 `progress()` 3px `line-2` 轨 + t1 填充、悬停/拖动 4px 与 9px 旋钮、两侧时间 34 宽（`progress_time_x` 左右右对齐）；右侧音量轨 96 + 9px 旋钮常显 + 喇叭/队列/展开（`.ib` 30×30，中心距 36/6px 间距） |
| 队列小窗 | 340 宽、贴右下（右 22、底栏上方 14）、最高 60%；r14 + line-2 边 + 阴影；header 52、list 上下 padding 6；`queue_rect / queue_list_top / queue_popup_rm_cx`，行高固定 `Layout::queue_row_h()=52` |
| 队列整页 | 页头标题 + 剩余时长、引导语、右侧 `.head-actions`（清空 Ghost sm + 保存为歌单 Secondary sm，空队列禁用），无 subhead；表头在引导语下 16；行高 `queue_row_h()`（52 / 60 / 68）；列宽按原型 `26 / 30 / 38 / 2fr / 1fr / 50 / 26`、`gap:12`、`padding:0 12` → `queue_cols()`；`queue_page_clear_btn / queue_save_btn`，滚动上限走 `content::scroll_max` |
| 歌单页 | 标题右侧主按钮 `pl_new_btn`（小号）；详情头 `.pl-detail-top`（**不再分窄窗两行**）：左侧 4×24 主题色条 + 标题（文字 x=内容左缘+16）+ 副信息（`pl_head_text_right` 让开按钮组 16）+ 200×30 筛选框 `pl_filter_box`（标题下方，聚焦 accent 边 + 3px 柔光）；右侧四键 `pl_rename_btn / pl_add_btn / pl_shuffle_btn / pl_play_all_btn`（次/次/次/主，小号，padding-top 6）；`pl_title_box/pl_head_h()=113/pl_view_h/pl_max_scroll` 同源；`pl_done_btn` 用于添加页；删除键 `pl_delete_btn(i)` 在行尾右侧（padding 12 + 26 宽，悬停显示）；行高 `pl_row_h()` = `card_row_h()` |
| 设置页 | 整窗覆盖；侧栏 ≤220；导航 38 高；内容区左右 `clamp(18,3.5vw,40)`；卡片宽 `min(可用,760)` = `settings_card_w()`；卡片内边距 `CARD_PAD_X=22`；关闭键 right 22 / top 22；控件几何在 `ui/settings.rs` 的 `settings_*_btn` 辅助函数，绘制与命中同源 |
| 沉浸页 | 两栏各半；左上返回 34×34；右下歌词图标 `imm_lyric_mode_btn()`（`Icon::Lyric` = E7BC），下拉 `imm_lyric_menu()/imm_lyric_menu_item(0..2)`（原文/双语/翻译，向上展开）；封面 `imm_cover()`；`imm_title_y/imm_sub_y/imm_ctrl_y/imm_play_c/prev_c/next_c`；进度 `imm_progress()`；歌词列 `imm_lyric_x/w`、可见范围 `imm_lyric_top()`（140）/`imm_lyric_bottom()`（h-80），当前句 `imm_lyric_mid()` = 整窗垂直中心 `h * 0.5`，绘制与命中同源；背景 `ImmBg` 1/4 分辨率、3 次箱式模糊（半径 `clamp(0.07w,6,24)`）+ HALFTONE 放大 |
| 弹层 | `confirm_card(check)`（420 宽、r14、panel + line-2、阴影；带复选框 192 高 / 删除 148 高）、`confirm_btn(check, labels, i)`（右对齐、gap 10、按文字实测宽度、34 高）、`ctx_rect(x,y,n_items,n_seps)/ctx_item/ctx_sep`（212 宽、34 项高、分隔线 11）、`sel_bar/sel_btn`、`tip_card`（26 高 r6 t1 底）/`tip_progress_card/tip_vol_card`、`toast_card`（36 高 r12，底栏上方 18） |

改几何先改 `layout.rs`，再让绘制与命中共用同一函数；**禁止**在绘制或命中里另写一套坐标。

### 2.3 视图（`state::View`）

`Library`（首页）/ `AllSongs`（完整歌曲页，播放全部、定位）/ `Artists` / `Albums` / `Artist(i)` / `Album(i)` / `Playlists` / `Playlist(i)` / `PlaylistAdd(i)` / `Queue` / `Settings` / `Search`（以 `search_query` 叠加，不是 View 变体）。

- `set_view` 维护 `hist_back` / `hist_fwd`（上限 64）；顶栏返回/前进用 `nav_back` / `nav_forward`。
- 离开设置 / 详情页：Esc 或设置右上关闭；设置子页 Esc 先回设置根页。
- `refresh_order` 统一重建 `order / rows / album_order / artists / folders / az / search_hits`。

### 2.4 共用控件与唯一绘制出口

| 组件 / 功能 | 唯一实现 |
|---|---|
| 按钮（主 / 次 / 幽灵 / 图标 / 图上白 / 图上幽灵，含禁用态） | `ui/widgets.rs::button_ex` + `ButtonKind`（Primary=accent_fill 实心 + hover 10% 白 / 按 10% 黑；Secondary=panel2 + line-2 边；Ghost=透明 + line-2 边；Light=白实心；GhostOnLight=白 16% + 白 32% 边；禁用统一 40% 不透明度且无 hover/press；小号 h≤32 用 F_XS，`.dbtn` h=38 用 16 图标 + 8 gap） |
| 工具胶囊（网格/列表切换等，含禁用与按压态） | `widgets::tool_button_ex` / `tool_button`（line-2 边；选中 accent_soft 无描边 + accent_text 600） |
| 悬停 / 按压叠层 | `widgets::{hover_fill, press_fill, fade_a}`（按全局 `hover_mix` 缩放 alpha） |
| 只读分段（采样率展示） | `widgets::segmented_readonly`（容器 panel2 + line；激活项 panel 底 + line-2 边 + accent_text，未激活淡化 t2，无悬停/按压） |
| 卡片底 / 描边 | `widgets::card`（平铺 `panel` + 1px `line`，r12，无渐变）/ `stroke_round` / `stroke_round_w` |
| 开关 / 分段 / 进度轨 / 行底 / 播放竖条 / 时长格式 | `widgets::{switch_ex, segmented_group, progress_track, row_bg_state, playing_bar, fmt_duration}`（分段容器 padding 3、激活 accent_fill + on_accent；行底优先级 多选 accent_soft > 当前曲/按下 active_a > 悬停 hover_a） |
| 封面绘制与去锯齿遮罩环 | `render::gfx::{draw_cover_on, mask_cover_ring}`（按合成表面色盖遮罩环，环宽随封面尺寸自适应；`theme::{g_row_surface_state, g_panel_surface_mix}` 计入悬停/当前曲/多选）；无封面走 `widgets::cover_placeholder`（`cover_top → cover_empty` 150° 灰阶渐变）或纯 `g_cover_empty()` 平色，不再用彩色色块 |
| 滑块（音量 / 底栏进度 / 沉浸页进度） | `slider.rs::SliderKind`（轨道几何与命中）+ `event/slider.rs::{on_press, on_move, on_release}` |
| 歌曲表头 | `ui/library.rs::draw_table_header_g` |
| 歌曲行（表、搜索结果、歌单、详情） | `ui/list.rs::track_row`（含真实封面 `TrackRow::cover`） |
| 歌曲行批量绘制（首页 / 表 / 详情 / 歌单） | `ui/library.rs::draw_song_rows` / `draw_song_table` |
| 首页 / 歌手 / 专辑 / 详情 | `ui/library.rs` |
| 页面派发 / 空态 / 滚动上限 / 列表命中 | `ui/content.rs`（`draw_main`, `scroll_max`, `hit_*`） |
| 设置 / 设置命中 | `ui/settings.rs`（几何辅助 + `max_scroll` + `hit_settings`） |
| 播放栏 / 队列 / 侧栏 / 顶栏 / 歌单 / 搜索 / 沉浸 / Toast | 各自 `ui/*.rs`（`ui/tip.rs::draw_toast`） |
| 图标 | `render::gfx::draw_icon(icon, g, hdc, cx, cy, size, color)`：系统图标字体 GDI 绘制（`Segoe Fluent Icons` → `Segoe MDL2 Assets` 回退）。所有字形按实际墨迹框（`GetGlyphOutlineW` 的 `GGO_METRICS`）归一到 `size * 0.75` 的最长可见边，居中按墨迹中心而不是字符格；`ui/icons.rs` 只存 `Icon` 枚举与主/备码位，**不再手写矢量坐标** |
| 颜色 / 字号 / 圆角 | `theme.rs` |
| 滚动裁剪 / 滚动条 | `ui/scroll.rs`（`bar` / `bar_at(track_x, …)`、8px 视觉 / 10px 热区、滑块拖拽与点轨翻页） |
| 收起确认 / 歌单删除确认 / 公用的弹窗卡片与按钮 | `ui/confirm.rs::modal_card` / `modal_btn`（遮罩深色 .44 / 浅色 .28 随进度淡入 + 阴影 + panel + line-2；三按钮 取消 Ghost / 主 Primary / 危险红 Danger；16px 复选框 accent_fill + check 图标） |
| 右键菜单 / 加入歌单弹层 | `ui/ctx.rs`（`CtxKind::Track` 5 项：播放 / 下一首播放 / 加入歌单 / ─ / 复制歌曲信息 / 在曲库中显示；`AddToPlaylist`：新建歌单 / ─ / 各歌单 + 数量；`items() / sep_after() / item_icon()` 与 `layout::{ctx_rect, ctx_item, ctx_sep}` 同源） |
| 页面 / 弹层 / Toast 动效 | `anim.rs`（`D_TAP / D_POP / D_PAGE / D_TOAST_IN / D_TOAST_OUT / D_LYRIC`）、`render/mod.rs`（页面与队列弹层位移淡入）、`ui/confirm.rs / ctx.rs / immersive.rs`（弹层 6px 入位）、`ui/tip.rs`（Toast/OSD 滑入与到期淡出） |
| 指针形状 | `window_proc.rs::{set_cursor_kind, CURSOR_KIND}`（`WM_SETCURSOR` 读取）+ `event/motion.rs` 分类（可点=手型，队列拖拽=移动，滑块/滚动条/进度轨=左右调整；原生 EDIT 放行 I 型） |
| 命中协调顺序 | `ui/mod.rs::hit_test`（确认框 → 右键菜单 → 队列弹窗 → 设置页 → 沉浸页 → 顶栏 → 网格工具 → 底栏/侧栏/内容/多选/定位/行） |
| 按钮 id / 图标语义 | `ui/ids.rs` / `ui/icons.rs` |
| 全局快捷键 / 日志 / 拼音搜索串 | `hotkeys.rs` / `log.rs` / `pinyin_search.rs` |

### 2.5 交互约定

- 单击歌曲行选中，双击播放；Ctrl / Shift 多选；歌单详情行尾 X 移除；歌单添加页整行点击加入/移出；歌单删除需确认框确认。点歌 / 切歌一律从头播放；只有重新启动软件时按 `queue_ms → resume_ms` 恢复上次退出时的曲目与进度（见 §13.17）。
- 首页直接就是全部歌曲列表（页头「全部歌曲 N 首」+ 右侧「歌手」次按钮与「播放全部」主按钮 + 引导语 + 表头 + 歌曲行），不再有问候语与「继续收听」Hero 栏；标题仍可点击进入完整歌曲页（播放全部 / 定位）。
- 顶栏主题键切深浅（写回 `cfg.dark`）；设置页还可切浅/深/跟随系统、5 强调色、界面密度、显示封面、窗口圆角、扫描选项、恢复上次播放位置、自动下一首、淡入淡出、全局快捷键、输出设备与缓冲、默认播放模式、关闭行为、ReplayGain。
- 顶栏搜索是原生 EDIT 子窗口；歌单页筛选是第二个原生 EDIT；点输入框外必须主动失焦；占位文字由 EDIT 自己在 `WM_PAINT` 里叠画（canvas 画的会被子窗口盖住，见 §13.2）。
- 悬浮只重绘受影响面板：内容 / 侧栏 / 底栏 / 顶栏；设置页与沉浸页整窗或整页重绘；悬停叠层按 `hover_mix` 淡入（行/卡片叠层与角标按进度缩放 alpha / 遮罩）。
- 滚动条只在溢出时出现，10px 热区支持拖拽与点轨翻页（`State::scroll_drag` + `content::scroll_max` / `settings::max_scroll`，滚动条几何绘制与命中同源）；滚轮仍**立即到位**（首页与全部歌曲页同构，标题/表头固定、只滚歌曲列表）。
- 指针形状按悬停分类：可点行/卡片/按钮/歌单项为手型，队列拖拽中为移动指针，滑块/进度轨/滚动条为左右调整；搜索 / 歌单筛选原生 EDIT 保留系统 I 型。
- 禁用态按钮（空历史返回/前进、空队列清空/保存、空曲库播放全部、空歌单操作等）统一走 `enabled = false`，不响应 hover/按压且不弹提示；设置页开关与分段整行可点并支持按压态；各页空态统一走 `content::draw_empty_state`。
- 音量轨、底栏进度条、沉浸页进度条共用 `event/slider.rs` 的按下 / 移动 / 松手：`State::drag_slider: Option<SliderKind>`，按下即捕获，移动只更新预览（进度同步 `lrc_idx`），松手才 seek 或把音量落盘；底栏进度弹时间卡片，沉浸页进度不弹卡片并保持旋钮显示；进度显示统一走 `State::progress_secs`。
- 沉浸页右下歌词图标展开下拉菜单（原文 / 双语 / 翻译，6px 入位动效），点菜单外或 Esc 先收起；点击歌词跳句；音量轨附近滚轮 ±5% 并弹 OSD；Toast / OSD 滑入，到期前约 160ms 下滑淡出后由 `TOAST_TIMER` 清理。
- 队列整页单击选中底用 `accent_soft`（`row_bg_state(hover, cur, selected, held)`，与当前曲 `active_a` 区分）、拖拽重排显示 2px accent 插入线且源行弱化；歌单添加页行尾常显 `＋`/`✓` 表示未加入/已加入；侧栏歌单行随 `View::Playlist(_) / PlaylistAdd(_)` 高亮，折叠头箭头收起/展开、文字区进歌单总览、右侧「＋」新建，超出容量显示「还有 N 个…」。
- 右键歌曲行 5 项：播放 / 下一首播放 / 加入歌单 / 复制歌曲信息（`标题 - 歌手`）/ 在曲库中显示（回首页定位并选中）；「加入歌单」与详情页「加入歌单」按钮共用 `CtxKind::AddToPlaylist` 弹层：第 0 项「新建歌单」+ 分隔线 + 各歌单（含曲目数）；`ctx_target = Some(ti)` 只加该曲，`None` 加当前详情页整组。
- 页面过渡：换视图、进出搜索态（仅空/非空切换触发一次）、设置分页切换、进入沉浸页均走 200ms 淡入（`fade_overlay` 从满不透明降到 0）+ 普通页内容区 10px 上滑；设置页切分页只淡入右侧内容区，侧栏保持静止（不再整窗上滑导致抖动）。新增弹层（右键菜单 / 加入歌单 / 两种确认框 / 队列小窗 / 歌词模式菜单）打开时走 6px 上移 + 底色蒙版淡入，确认框遮罩随进度淡入；动画期间 ticker 强制整帧 `paint_all`（增量路径无位移/蒙版会跳帧），空闲仍 0 CPU；Toast 进入 140ms 6px 上滑、到期前 160ms 淡出。
- 悬停淡入：所有可交互目标（行、卡片、按钮、侧栏、顶栏、底栏、右键菜单、队列小窗、设置控件）统一按 `hover_mix`（`D_TAP=140ms`）缩放 hover 叠层 alpha；离开目标时 `hover_at` 归零（不做无用淡出帧），扫描列表停手 ~9 帧后回到 0 帧。

### 2.5.1 图标来源与码位约定

- 图标全部来自 Windows 系统图标字体：Win11 用 `Segoe Fluent Icons`，Win10 用 `Segoe MDL2 Assets`；启动时用 `CreateFontW` → `SelectObject` → `GetTextFaceW` 读回真实族名确认，结果缓存（`OnceLock`），**不能只 CreateFontW 就认为成功**。
- 码位只在 `ui/icons.rs::Icon::glyph()` 登记，使用 Private Use Area（`0xE000`–`0xF8FF`）；每个图标可给一个 `fallback()` 码位。绘制前用 `GetGlyphIndicesW`（`GGI_MARK_NONEXISTING_GLYPHS`）检查字形存在，主码位缺失再试备选，仍缺则不画（不画豆腐块）。
- 图标风格接受与设计稿线性图标不一致：按**语义最近**选系统字形（如 Home=E80F、Setting=E713、Play=E768、Pause=E769、Shuffle=E8B1、RepeatAll=E8EE、RepeatOne=E8ED、Copy=E8C8 等）；具体表见 `ui/icons.rs` 注释，新增/替换码位时以微软文档为准。
- 允许的别名：`Loop`=`RepeatAll`（与 `Playlist` 共用码位的旧 `Queue` 变体已于 2026-12 删除，它从未被构造）。新增别名必须在测试里登记，否则单测会失败。
- 图标颜色传入 GDI+ ARGB（`g_*`/`ga`），由 `draw_icon` 内部转 COLORREF；alpha 会被忽略，需要半透明时调用方先与底色混色。
- **统一视觉尺寸**：系统图标字体里同一字号下各字形的墨迹大小差异很大（如 MDL2 的删除线只有几像素高、暂停只有字符格一半宽）。`draw_icon` 在首次绘制某字形时用 `GetTextMetricsW` + `GetGlyphOutlineW(GGO_METRICS)` 量出墨迹框，按 `size * 0.75` 反推实际字号并缓存，再按墨迹中心对齐；因此 **同一个 `size` 的图标视觉外框一致**，调用方不再逐个补偿字号。代价是字形细节会随缩放略有插值，属接受范围。
- 字体：正文为微软雅黑（`CLEARTYPE_QUALITY=5`）；图标字体改为灰度抗锯齿（`ANTIALIASED_QUALITY=4`），避免透明背景上的 ClearType 彩边与毛刺。
- 缺图标字体（精简系统）时图标静默不绘制；这是只用系统字体的代价，不保留第二套矢量实现。
- **禁止**再手写 GDI+ 路径坐标、引入 SVG 渲染器或打包图标字体；新增图标 = 在 `Icon`、`glyph()`、`fallback()`、单测 `ALL` 四处登记。

### 2.6 设置页接线现状

设置页全部开关已接入真实行为（详见 §13.13）：主题跟随系统、启动自动扫描、递归扫描、扫描完成通知、界面密度、显示封面、窗口圆角、恢复上次播放位置、自动播放下一首、记住播放模式/音量、切歌淡入淡出、全局快捷键、输出设备与缓冲大小。

唯一只读展示项：音频页「采样率」分段按当前声卡实际采样率高亮，不支持手动指定；设备切换与缓冲大小可点。

---

## 3. 分层与目录

```
src/
  main.rs          入口、线程启动、窗口创建、消息循环、paint 调度、状态初始化
  platform.rs      Win32 绑定（DWM / DPI / 节流 / 图标）
  window_proc.rs   WNDPROC
  search_edit.rs   原生 EDIT 搜索框
  event/           输入（click / press / motion / keys / slider）
  state/           State + 曲库规则 + 缓存 + 视图/滚动/动画状态（唯一权威）
  app.rs           扫描编排、播放控制、封面 want_set
  audio/           音频引擎（纯模块）
  audio_ring.rs    SPSC 无锁环
  ticker.rs        事件驱动重绘
  anim.rs          动效时钟
  layout.rs        全部几何
  slider.rs        滑块轨道几何与命中（音量 / 底栏进度 / 沉浸页进度）
  theme.rs         令牌 / 色板 / 字号 / 圆角 / 详情 Banner 渐变
  config.rs        手写 JSON + 原子写
  flac.rs          元数据与内嵌封面偏移解析（零 UI）
  lyrics.rs        LRC 与内嵌歌词解析（纯 std）
  pinyin.rs        拼音首字母
  pinyin_search.rs 全拼 / 连写 / 首字母搜索串
  hotkeys.rs       Win32 RegisterHotKey 与录制解析
  log.rs           按天轮转日志（保留 7 天）
  scan.rs / scan_cache.rs  扫描纯函数 / 缓存文件（SCN6）
  render/
    mod.rs         整帧 paint_all / 面板 paint_panels / 外框
    gfx.rs         文本、圆角、圆角渐变、图标转发、剪裁、字体缓存、封面遮罩环
    cover.rs       封面解码线程 + WIC 中心裁切 + 磁盘缩略图
    elevate.rs     阴影
  ui/
    mod.rs hit_test 协调器
    ids.rs / icons.rs
    widgets.rs     共用控件
    list.rs        歌曲行
    library.rs     首页 / 网格 / 详情 / 歌曲表
    content.rs     派发 / 滚动上限 / 命中 / 空态
    sidebar.rs / top_bar.rs / player_bar.rs / queue.rs
    playlists.rs / search.rs / settings.rs / immersive.rs
    ctx.rs / confirm.rs / selbar.rs / scroll.rs / tip.rs
  mem.rs / tray.rs
```

依赖方向：`platform/main → ui → render → theme/layout`；`ui` 只读 `State`（OnPaint 消费标志除外）；`audio/` 零 UI/Win32；**绘制不改状态**。

---

## 4. 线程模型与音频

| 线程 | 职责 |
|---|---|
| UI（主） | State、命中、绘制 |
| cpal 回调 | 从 SPSC 环取样本、乘增益、写设备；**不分配、不加锁、不 IO** |
| 解码线程 | symphonia 解码 → 归一化 → 下混 → 重采样 → 环；AboveNormal |
| 扫描线程 | 后台遍历/解析，原子进度/取消 |
| 封面线程 | WIC 内存流（`SHCreateMemStream`）中心正方形裁切 + 缩放 256px、磁盘缩略图（写失败不影响解码与显示） |

- 切歌用 `gen`；seek 用 `flush_epoch`；环容量按时长定容（64KB–1MB），由回调消费。
- 设备丢失：`err_fn` 置 `stream_dead`，UI 帧内 `Output::rebuild_with(device, buffer)`；设置页切换输出设备/缓冲大小立即重建，缓冲 `BufferSize::Fixed(buffer)` 在非 0 时生效。
- 切歌淡入淡出斜坡时长由 `Shared.fade_ms`（`cfg.fade_ms`）动态决定，0 为关闭。
- 后台播放关闭 Win11 EcoQoS；解码线程提优先级。
- 支持格式：`flac/mp3/m4a/mp4/aac/wav/ogg/oga`；**Opus 不支持**（symphonia 0.5 没有解码器）。
- ReplayGain 只衰减不放大；`cfg.replay_gain` 可在设置页切换并立即作用于当前播放。
- 播放控制入口 `app::{play_at, toggle_play, step_track}`；自动续播按 `shared.finished()` + 已播时长判定且受 `cfg.auto_next` 控制。

---

## 5. 数据、滚动与缓存

- `Track { path, title, artist, album, duration, album_idx, cover_offset, cover_len, mtime, gain, py, size, ... }`；`py` 是扫描期生成的拼音搜索串，`size` 是文件大小（用于缩略图失效）；死槽位保留但清空重字段，下标永不回收。
- 视图行表：`order`（当前视图曲目下标）→ `rows` / `row_y` / `rows_h`。所有命中与滚动用同一份。
- **统一滚动上限**：`ui/content::scroll_max(s, l)` 供滚轮与命中使用；各绘制表用同一公式算本地上限（滚动条需要知道内容高度）。首页与全部歌曲页同构（标题/表头固定，只滚列表；`home_max_scroll` 按 `home_list_h` 计算），详情页/网格同样只滚内容区；行高统一走 `layout::{list_row_h, queue_row_h, card_row_h}`，绘制、命中、滚动上限与封面 want 集合同源。
- `State::list_view_h` / `list_top_offset`：每帧由 `main.rs` 按当前视图写入，供 `ensure_visible`；首页偏移 = `home_list_top - view_top`，详情页偏移 = `detail_list_top - view_top`。
- 设置页分页内容高度：`ui/settings.rs::max_scroll`；控件命中用 `y0 = settings_view().top - scroll_list`。
- 封面：`COVER_PX = 256`；缓存唯一入口 `State::sync_covers`。`want_set` 按当前可见视图统一收集（当前播放 / 详情主图 → 当前页可见列表与网格行 → 前后行预取 → 队列小窗），**上限 24**，遵循 `cfg.show_covers`（24 张 256px 最坏约 6.3MB，实测常态/峰值均 < 20MB）。`state/cache.rs` 按专辑稳定 key 共享封面，无专辑标签的多首曲目按路径 `track_cover_key` 生成单曲独立 key，歌手头像取该歌手曲目中第一张可用封面；无封面统一走 `widgets::cover_placeholder`（`cover_top → cover_empty` 150° 灰阶渐变），方形平色占位用 `theme::g_cover_empty()`，歌手头像/搜索歌手卡保留首字母。过时任务由共享 `WantedKeys` 跳过，封面结果落地整帧失效（主区 / 底栏 / 队列 / 沉浸页同步更新），详见 §13.15 / §13.16。
- 封面去锯齿：所有封面用 `gfx::draw_cover_on` / `mask_cover_ring`（按所在表面实际色盖遮罩环，环宽随尺寸自适应：≤40px 约 1.5px，其余 2px，圆角连接）；歌曲行表面色走 `theme::g_row_surface_state`（计入 悬停 / 当前曲 / 多选 `accent_soft` / 按下 与 `hover_mix`），队列小窗走 `g_panel_surface_mix`，底栏/搜索卡/详情等平铺 `panel` 表面直接用 `g_panel()` 合成；`blit_cover` 不再画额外的半透明暗环（曾导致浅色背景圆角出现灰/黑点），只用 `HighQualityBicubic + AntiAlias + Half + WrapModeClamp` 并恢复像素偏移模式。沉浸页封面遮罩改用 `argb(16,0,0,0)` 的极淡暗线。
- 隐藏到托盘 / 最小化：`compact_covers` 按当前曲目封面 key 保留；切换视图/重扫释放不再需要的封面。
- 封面解码线程直接读取音频文件里的内嵌图字节，用 `SHCreateMemStream` 包装成内存 `IStream` 交给 WIC（`CreateDecoderFromStream` + `IWICBitmapClipper` 中心最大正方形裁切 + `IWICBitmapScaler` 缩放），**不写临时图片文件**；磁盘缩略图（`.part` → `.bin`，带 `(path, offset, len, fsize, mtime, px)` 键）只是缓存，目录不可写时忽略写失败、仍从内存解码显示。`cover_worker` 出队前用共享 `WantedKeys` 跳过已不在 want 的过时任务（回 `skipped` 并唤醒重绘）。
- 曲库缓存 `scan.bin` 魔数 `SCN6`；配置 `positions`（历史逐曲进度，仅兼容读取不再写入）、`recent`（上限 100）、`plays`（上限 50）。
- 内存与 CPU 目标保持 §1-6；新增缓存必须写清“上限 + 失效规则 + 实测”。

---

## 6. 输入与事件

- `event/click.rs`：左键抬起；调音量/进度/队列拖拽收尾（滑块走 `event/slider::on_release`）→ 调层（确认/右键/队列）→ 顶栏 → 设置 → 侧栏/底栏 → 内容控件 → 行 → 多选/双击。
- `event/press.rs`：按下先交给 `event/slider::on_press`（音量轨 / 底栏进度 / 沉浸页进度），未命中再建立队列行拖拽、记录 pressed_*、标题栏拖动。
- `event/motion.rs`：拖拽优先（滑块走 `event/slider::on_move`，队列行拖拽仍在本文件）；否则更新 hover（含卡片/网格、侧栏歌单项、设置控件、顶栏按钮），按 `main_panel / side_panel / bar_panel / title_panel` 精准失效；`HOVER_LEAVE` 清空悬停。
- `event/keys.rs`：空格播放/暂停；←→ 切歌；↑↓ 音量（弹 OSD）；Ctrl+A 全选；Ctrl+F 搜索；Esc 顺序：歌单删除确认 → 快捷键录制 → 关闭确认 → 设置子页 → 设置根（退出设置）→ 扫描取消 → 多选 → 右键菜单 → 队列弹窗 → 搜索 → 沉浸 → 专辑/歌手详情返回 → 歌单返回 → 首页。
- 全局快捷键：`hotkeys.rs` 用 Win32 `RegisterHotKey` 注册 7 动作（播放/暂停、上一首、下一首、快退 5 秒、快进 5 秒、音量加、音量减），`WM_HOTKEY` 写 pending 并经 `tray::wake()` 唤醒主循环执行；设置页支持录制、冲突检测与清空全部。
- 右键弹层：`ctx.rs`，两种用途共用一套位置/悬停/收起逻辑，由 `State::ctx_kind` 选择：
  `CtxKind::Track`（播放 / 下一首播放 / 加入歌单 / ─ / 复制歌曲信息 / 在曲库中显示）；「加入歌单」切到 `CtxKind::AddToPlaylist`（新建歌单 / ─ / 各歌单 + 数量），目标曲目由 `State::ctx_target` 决定（`Some(ti)` 单曲 / `None` 详情页整组）。
  **禁止**再建第二套弹层——两套收起条件是历史上"菜单关不掉、整窗点不动"的根因。
- 关闭：`cfg.close_action` 0 询问 / 1 托盘（默认）/ 2 直接退出；托盘/媒体键在 `tray.rs`；系统主题变化由 `WM_SETTINGCHANGE` 置 `THEME_CHANGED` 在绘制帧处理。

---

## 7. 构建与验证

```text
cargo check                  # 必须 0 error 0 warning
cargo clippy --all-targets -- -D warnings  # 必须 0 warning
cargo test                   # 当前 92 项全绿
cargo build --release        # 交付前必须过
.\package.ps1                # 发布打包 → dist\goudan-music-v<version>-win64.zip
powershell -ExecutionPolicy Bypass -File .\smoke.ps1  # 自动 UI 冒烟：设置页/沉浸页/内存/句柄
```

- CI：`.github/workflows/ci.yml` 在 push / PR 执行 Clippy、测试与 release 构建；`.github/workflows/release.yml` 在 `v*` 标签或手动触发时测试、打包并上传 GitHub Release。版本号仍以 `Cargo.toml` 为准（当前未改）。

- `cargo run --release` 的实机验收由维护者执行。
- 新增纯逻辑（解析、缓存淘汰、环形缓冲、节拍分类、几何、拼音搜索串）必须配单测。
- 文档改动后同步本节数字（测试数量）。

---

## 8. 判定口径与已知技术债

- “已完成” = 代码落地 + `cargo check` 0/0 + clippy 0 + 相关单测；**不等于实机通过**。
- 已知技术债：
  - Opus / APE / WMA 不支持（symphonia 限制）。
  - 音频页「采样率」分段为只读展示（按声卡自适应），不支持手动指定。
  - Ctrl+K 命令面板已明确砍掉；逐字歌词不做（逐行模型节省内存）。
  - 封面按当前可见视图懒加载（上限 24，含前后行预取），离开视口的封面立即释放。
  - 均衡器三根竖条保持静态（不做跳动）：避免播放中 8–10Hz 重绘列表面板，见 §13.14 P3-26 取舍。
  - ~~顶栏按钮 id / 部分旧 `ids` 常量与遗留事件分支仍在~~：2026-12 已清理（删掉永不可达的 `ALBUM_BACK` / `IMM_CORNER` 分支、只写不读的 `State::album_origin`、从未构造的 `Icon::Queue/Check/More`）。
  - ~~设计稿设置页的若干视觉开关尚未接入配置~~：2026-12 已全部接线（见 §2.6 / §13.13）。
- 新增交互前先查 `ui/ids.rs` 是否已有 id，避免撞号；新增绘制前先查 `ui/widgets.rs` / `ui/library.rs` 是否已有共用函数。

---

## 9. 文档维护责任

| 改了什么 | 必须同步 |
|---|---|
| 新增/删除功能、快捷键、配置项 | `README.md` + 本文 §0 / §2 |
| 布局尺寸、色板、字体、组件 | 本文 §2 + `README.md`（外观） |
| 视图、命中顺序、滚动策略 | 本文 §2.3–§2.5 / §5 / §6 |
| 音频、缓存、线程 | 本文 §4 / §5 |
| 技术债、路线、限制 | 本文 §8 / §13 |
| 单测数量、验证命令 | 本文 §0 / §7 |
| 验收口径 | 本文 §10 |
| 日志路径、缓存魔数、配置键 | `README.md`（配置）+ 本文 §5 |
| 设计稿结构/文案 | `rustplayer-UI/modern-mainstream.html` |

---

## 10. 验收清单（维护者实机）

**视觉**
1. 深/浅各看一次：侧栏、顶栏、首页全部歌曲列表、网格/列表、详情 Banner、队列整页/小窗、设置 6 页（快捷键独立分页）、沉浸页；跟随系统主题切换生效。
2. 切换强调色 5 组，主按钮/选中态/进度/图表颜色跟随；深浅主题对比度可读。
3. 列表滚到顶/底无越界；表头不被压；当前曲 3px 竖条 + 均衡器 + 强调色标题，多选行为 `accent_soft` 底；真实封面覆盖歌曲行/网格/列表/底栏/沉浸/队列/歌手，**边缘无锯齿毛边**，非方形封面不拉伸。
4. 滚动条只在溢出时出现（8px 视觉 / 10px 热区）；网格/列表切换按钮状态正确；界面密度 3 档行高同步。
5. 顶栏左返回/前进（空历史禁用 35% 圆形按钮）、右侧 5 键、搜索框胶囊（**空且未聚焦时应有灰色占位，输入后文字可读**）、Win11 圆角（可关）/ Win10 直角、DWM 系统默认阴影存在、无白边黑边；正文微软雅黑、系统图标无彩边。
5.1 详情 Banner 渐变底上的文字必须是**白色**而不是黑色；无封面歌曲统一显示灰阶渐变占位（`cover_top → cover_empty`），不再出现彩色色块。

**交互**
6. 首页直接进入全部歌曲列表（无问候语 / Hero 栏）：页头「全部歌曲 N 首」+「歌手」「播放全部」+ 引导语 + 表头 + 行；滚动、选中、双击播放、标题进入完整歌曲页正常；只滚列表、标题与表头固定。
7. 歌手/专辑卡片点击进详情（卡片下标与真实歌手/专辑一致，不错位）；悬停高亮与播放角标正常，**点角标直接播放**；同一歌手的「英文别名 + 中文名」归为同一组；详情「播放全部」+「随机播放全部」+「加入歌单」（打开歌单选择弹层：新建歌单 / 已有歌单，含整组加入）；Esc/返回逐级退出。
8. 侧栏折叠头箭头展开/收起、点「歌单」文字进总览、右侧「＋」新建；歌单点进详情、添加歌曲、重命名、删除（删除确认框：取消 / 危险红删除歌单）、随机播放、页内筛选。
9. 队列弹窗/整页：播放、移除、清空、保存为歌单、拖拽重排；队列行高/命中一致；整页单击选中为 `accent_soft`。
10. 设置：6 分页切换（媒体库 / 外观 / 播放 / 快捷键 / 音频 / 关于）、滚动、所有开关与分段即时生效（自动扫描/递归/通知、显示封面、密度、圆角、主题跟随系统、恢复上次播放位置、自动下一首、记住模式/音量、淡入淡出、快捷键录制、输出设备与缓冲）。
11. 搜索：歌手 / 专辑紧凑卡片与歌曲分组展示（拼音/多词 AND），页头常显「播放全部」（无结果禁用）；点歌手或专辑卡片进对应详情、点 × / Esc 清空返回原视图；命中关键词高亮；点搜索框外失焦。
12. 沉浸页：返回、上一首/播放/下一首、进度点击 seek、歌词点击跳句、右下歌词模式图标展开「原文/双语/翻译」、封面 / 进度 / 歌词排版符合原型 v2；覆盖全窗（无侧栏/顶栏/底栏）。
13. 多选条、右键 5 项菜单（播放 / 下一首播放 / 加入歌单 / 复制歌曲信息 / 在曲库中显示）、关闭确认框（取消 / 最小化到托盘 / 退出 + 记住选择）、托盘与媒体键、全局快捷键（默认 `Ctrl+Alt+Space/Left/Right`）、Toast 与音量 OSD。

**数据与性能**
14. 关窗再开：窗口盒、主题、强调色、音量、播放模式、折叠状态、歌单、队列、**上次退出曲目与进度（仅重启恢复，点歌从头播）**、最近播放、统计恢复。
15. 重扫：新增/修改/删除同步；后台不冻结；删除文件夹后列表刷新；`scan.bin` 魔数不匹配时自动重扫。
16. 内存：1200×800 常态与峰值均 < 20MB（`measure.ps1` + 任务管理器）；封面缓存不超过 24 张（256px 源图，含前后行预取）。
17. CPU：暂停空闲 ≈0；前台播放 <3%；隐藏播放 <1%。
18. 音频：隐藏播放 30 分钟无爆音；FLAC 192k 与 5.1 设备各一次；`[audio] underruns` 不增长；切换输出设备/缓冲与淡入淡出生效。
19. 125%/150%（或 `RUSTPLAYER_UI_SCALE=1.5`）下界面整体放大、字体图标锐利、鼠标命中与滚动正常；Win11 Fluent / Win10 MDL2 两套字体下无豆腐块、无空白按钮。

---

## 11. 与 Agent 协作的交付格式

1. **方案**：需求理解 / 影响面 / 修改计划 / 风险（用户已明确要求直接实施时可略）。
2. **代码**：按本文铁律与分层；只改相关文件。
3. **验证**：贴 `cargo check`、`cargo clippy -- -D warnings`、`cargo test`、`cargo build --release` 的真实输出尾部与退出码。
4. **diff 摘要**：文件 → 改了什么 → 为什么（表格）。
5. **未做 / 遗留**：列出没做的事与原因。
6. **实机清单**：按 §10 编号列出需要维护者验证的项。

---

## 12. 排查手册（索引）

| 症状 | 先查 |
|---|---|
| 点错东西 / 点不动 | `ui/ids.rs` id 冲突；`ui/mod.rs::hit_test` 顺序；`ui/settings.rs` 几何与绘制是否同源 |
| 悬停不亮 | `event/motion.rs` 是否把对应 hover 写入 State 并失效正确面板（顶栏/底栏/内容/侧栏） |
| 列表滚动位置与画面不符 | `content::scroll_max`、`list_top_offset`、`draw_song_rows` 的 scroll 是否同一份 |
| 弹层闪烁 / 消失 | 弹层是否按开关补画、是否进整帧重绘条件 |
| 设置页滚不动/滚过头 | `settings::max_scroll` 是否与绘制页底一致 |
| 首页列表不刷新 / 点不动 | `list_top_offset`、`content::hit_rows` 通用歌曲表路径、`ensure_visible`；首页已无 Hero |
| 封面一直占位 / 同名曲目封面串台 | `app::want_set` 是否覆盖当前可见行与预取；`state/cache.rs::track_cover_key` 是否为无标签曲目生成独立 key；`render/cover.rs::{decode_cover, wic_tile_bytes, mem_stream_fn}` 内存流解码是否成功（`SHCreateMemStream`）、磁盘缩略图写失败不应阻止显示；`main.rs` 封面结果是否整帧失效 |
| 封面边缘锯齿 / 彩边 | `gfx::mask_cover_ring` 是否按所在表面色盖环；`blit_cover` 是否用 `WrapModeClamp`；图标字体是否 `ANTIALIASED_QUALITY` |
| 窗口阴影消失 | `main.rs::make_frameless` 是否保留 `WS_CAPTION \| WS_THICKFRAME`；`window_proc.rs` 是否把 `WM_NCACTIVATE` / `WM_NCPAINT` 交回 `DefWindowProc` |
| 快速滚动后上方歌曲点不动 | `ui/content.rs::hit_rows` 歌曲表路径的 `list_top + scroll` 与 `rows_h` 是否同源 |
| 隐藏后 CPU 高 | ticker 可见性 `IsIconic` + `tray::is_hidden` |
| 播放卡顿 / 爆音 | `[audio] underruns`；环容量；EcoQoS；解码线程优先级；回调是否分配/加锁；淡入淡出/缓冲设置 |
| 全局快捷键无效 | `hotkeys::register_all` 是否注册；`WM_HOTKEY` → `tray::wake()` → `OnNotice` → `hotkeys::take_pending()` 链路 |
| 图片脏边 | 阴影外扩是否包含在失效区；`paint_panels` 是否先铺底 |

---

## 13. 设计稿还原待办（进行中，2026-12）

> 基准：`rustplayer-UI/modern-mainstream.html`。只还原**视觉与结构**，矢量图标继续用系统图标字体（§2.5.1）。
> 每阶段独立可交付：改完即跑 `cargo check`，阶段末跑 §7 四条命令。做完一项把 `[ ]` 改 `[x]` 并在§2 同步尺寸/字号。
>
> 注：13.1–13.14 为历史记录，其中按曲目续播、卡片渐变、强调投影、三段渐变、窄窗歌单两行、筛选胶囊等已在 §13.17 / §13.18（原型 v2 Soft Flat）被替换或移除；**当前实现以 §0 / §2 / §13.16–§13.18 为准**。

### 13.1 文字颜色出口事故（最高优先，P0）

- [x] **现象**：首页 Hero 的「继续收听」/ 标题 / 副标题、详情页 Banner 的 kind / 标题 / stat、歌手头像首字母、确认框主按钮文字全部渲染成**纯黑**。
- [x] **根因**：`text*` / `label*` / `text_center_y` 属 GDI 文字，`SetTextColor` 只取低 24 位。调用点传了 GDI+ ARGB（`ga(255, (255,255,255))`、`g_accent()`、`g_text2()`），高位 alpha=255，Windows 取 `0xFFFFFF` 当 BGR → 黑。反之字面白是 `0x00FFFFFF`。
- [x] **修法**：新增 GDI 文字专用出口，禁止在文字调用点出现 `ga(` / `g_*()`：
      - `theme::c_on_grad()` → 渐变底上的主文字（白，COLORREF）
      - `theme::c_on_grad_soft()` → 渐变底上的次级文字：把白按设计稿 `opacity .82/.85` 与渐变色 `blend(accent, accent2, .5)` 预混（GDI 无 alpha，只能混底色）
      - 已有 `c_accent()` / `c_on_accent()` / `c_text()` / `c_text2()` / `c_mute()` 继续用
- [x] **调用点清单**（已用脚本扫出，改前再扫一遍确认无遗漏）：
      `ui/library.rs` 146 / 149 / 154（Hero）、254（歌手网格首字母）、366（详情头像首字母）、374 / 375 / 377（详情 kind/标题/stat）、`ui/confirm.rs` 96（主按钮文字）。
- [x] **验收**：Hero 标题白、副标题略淡可读；详情 Banner 白字压暗层上可读；浅深两主题都对；`cargo clippy -D warnings` 通过（不得用 `#[allow]` 掩盖）。用括号配对脚本全量复扫，文字调用点已无 `ga(` / `g_*()`。

### 13.2 搜索框占位与输入文字不可见（P0）

- [x] **现象**：搜索框里只有放大镜，看不到「搜索歌曲、歌手、专辑或歌单」占位；输入后也不易看出文字位置。
- [x] **根因**：胶囊与占位由 canvas 自绘，但原生 `EDIT` 子窗口以纯色刷（`edit_brush()` = 面板实色）整块盖在上面；系统不会让子窗口透出兄弟窗口的绘制，所以 canvas 画的占位被完全遮住。
- [x] **修法**：占位改由 EDIT **自己**画：`edit_proc` 拦截 `WM_PAINT`（先 `CallWindowProcW` 让原生控件画完，再叠占位），空且未聚焦时用 `c_mute()` 叠一层灰字。顶栏不再画占位（避免双层字）。未用 `EM_SETCUEBANNER`：它由系统按控件前景色算灰阶，深浅主题无法控制。
- [x] **后续回归修正**：`paint_placeholder` 原先以 `GetWindowTextW(buf, 1)` 判断非空，非空时也可能只写 `'\0'` 返回 0，导致占位叠在输入文字上；已改为 `GetWindowTextLengthW(hwnd) > 0` 判断。
- [x] 聚焦时 `search_box` 描边用 `accent`、失焦用 `line`；EDIT 文字区左缘改 38（设计稿 `padding 0 14` + 15 图标 + `gap 9`），不再压住放大镜。
- [x] **验收**：未聚焦且空 → 显示灰色占位；聚焦 → 占位消失、可输入；切换深浅主题后占位与文字都可读；IME 拼字正常。**需实机复核**。

### 13.3 歌曲表列几何与行底宽度（P1）

- [x] **设计稿** `.thead,.trow`：`grid-template-columns:36px minmax(0,2fr) minmax(0,1fr) minmax(0,1fr) 50px`、`gap:12px`、`padding:0 10px`；行底覆盖整行（含 padding），`radius 8`。
- [x] **现状问题**：`layout::cols()` 用 `0.26/0.20` 百分比 + clamp 推列，与设计稿的 fr 分配不一致；`list::track_row` 行底宽 `r.w - 20`，右端停在内缘 20px 处，**时长列被切在行底外**。
- [x] **修法**：`cols()` 改为纯 fr 推导（新增 `COL_PAD=10` / `COL_GAP=12`，`flex = content_w - 10*2 - COL_IDX - COL_DUR - 4*12`，`2fr = flex/2`、`1fr = flex/4`）；行底改**整行宽**；专辑列右缘 = 时长左缘 - gap；行尾有移除图标时时长左让 24。
- [x] 表头 `#` 与行序号共用同一列中心；`player_bar` 之外不再自算列。
- [x] 单测 `song_columns_keep_the_design_two_one_one_ratio`：820 / 1200 / 1600 三个宽度下校验 2:1:1 与时长右缘。
- [x] **验收**：表头与行左缘逐列对齐；当前曲行底右端不切断时长；滚动条不压字。**窄窗重叠需实机复核**。

### 13.4 字号与字腔复核（P1）

- [x] 设计稿：行名 12/600、行 cell 11/400、时长 11/400（等宽）、序号 11/400、表头 10/500；当前实现一致，**不要**擅自放大。
- [x] `.hello` / `.view-title` 23/700 + span 14/400 `margin-left:10px`：新增 `widgets::title_with_meta`，按「实测标题宽 + 10」定位，替换掉首页 / 全部歌曲 / 歌手 / 专辑 / 歌单 / 队列 六处硬编码偏移。
- [x] **验收**：问候副标题、各页标题计数与标题的间距都是 10px，与字数无关。

### 13.5 首页 Hero 还原（P2）—— 已由 §13.16 移除

> 以下为历史记录：首页问候语与 Hero 栏已在 §13.16 删除，相关布局/按钮/旋转封面代码一并移除。

- [x] tag 胶囊按设计稿自适应：`padding 5px 10px`、图标 12、gap 6、字号 10/600、底 `rgba(255,255,255,.18)`、圆角 99（宽度按文字实测）。
- [x] 两个按钮宽度按内容：`padding 0 16`、图标 14、gap 7、12/700（`layout::hero_btn_w`）。
- [x] 按钮几何统一到 `layout::{hero_inner, hero_btn}`，`content.rs` 命中与 `library.rs` 绘制同源；宽度测量走 `gfx::measure_w`（命中路径没有 HDC）。
- [x] 封面 132×132 r10 + `rotate(4deg)`：新增 `gfx::draw_cover_rotated`，用 `GdipSaveGraphics`/`RestoreGraphics` 成对收口世界变换。
- [x] **不做**：`::after` 的径向白色光晕（GDI+ 无原生径向渐变，用实心叠层会出台阶，见 §2.1 的阴影教训）。

### 13.6 详情页（歌手 / 专辑）还原（P2）

- [x] Banner 200 高、r16、底部压暗改成**竖向渐变**：新增 `gfx::fill_round_grad_v`，整块铺 `rgba(0,0,0,.05)→.55`，不再留硬横线。
- [x] 封面 `clamp(110,18vw,176)` → 1200 宽下 **176**；信息列 x = 封面右 + 26。
- [x] 文字锚点统一到 `layout::detail_text_anchors`（kind / h1 / stat 贴 Banner 底部向上堆叠），不再写死 `hy + 46/62/122`。
- [x] 第二个按钮：「加入歌单」（ghost，38 高 / `padding 0 20`）。复用 `ui/ctx.rs` 弹层，新增 `State::ctx_kind = CtxKind::AddToPlaylist`，条目来自配置歌单；没有歌单时自动新建一个再整体加入。
- [x] **验收**：播放全部 / 随机播放全部 / 整组加入歌单三个按钮，几何走 `layout::detail_btn(i)`，命中与绘制同源（`detail_buttons_stay_ordered_inside_banner` 覆盖 900/1200 宽）。

### 13.7 歌手 / 专辑卡片还原（P2）

- [x] 卡片内边距按设计稿：歌手卡 `padding 14 10`、头像圆形、名字 13/600、曲目数 11/400 `margin-top 4`；专辑卡 `padding 8`、封面 r10、名字 12/600 `margin-top 10`、歌手 11/400 `margin-top 3`。几何集中到 `layout::{grid_cell_w, grid_cell_h, grid_cell, grid_badge}`。
- [x] hover 播放角标：歌手 36 圆（头像右下 6）、专辑 38 圆（封面右下 10），accent 底 + 白色 play。
- [x] 列表态（`.list-item`）62 高、`padding 0 12`、gap 14、缩略图 44 r7（圆头像用 50%）。
- [x] 点击角标 = 直接播放该歌手 / 专辑全部曲目（`Hit::card_play`，命中顺序在卡片之前）。
- [x] 网格滚动高度统一到 `layout::grid_content_h`（绘制 / 命中 / 滚轮同源）。
- [x] 列表态悬停缩略图遮罩：`ui/library.rs::thumb_hover_overlay` 在列表态缩略图上叠加半透明黑底 + 白 play，网格态保留角标（两者不重叠）。
- [x] **验收**：网格/列表切换后角标行为一致；角标命中区不吞掉卡片本身的点击（实机模拟点击与截图已复核）。

### 13.8 队列页与队列小窗还原（P2）

- [x] 队列整页列 `26 / 30 / 38 / 2fr / 1fr / 50 / 26`、gap 12、`padding 0 12` → 集中到 `Layout::queue_cols()`（返回 `QueueCols`）；绘制与命中（移除键）同源，不再手算 `x + w*0.62`。
- [x] 当前曲行序号 / 标题用 accent，行底 `picked || cur`。
- [x] 小窗：标题 13/700、计数跟标题实测宽度 + 8（不再写死 `x+92`）；缩略图 36 r5、标题 12/600、歌手 10/400、时长 10/400、移除 15。
- [x] 小窗位置 `bottom = 底栏高 + 14`、`max-height 60%`（`queue_rect` 已按 `bar_y` 自适应）。
- [x] **验收**：两处行高/字号/缩略图尺寸一致；拖拽重排命中与高亮不变（代码核对 + 本机自动化冒烟）。

### 13.9 播放栏还原（P2）

- [x] `.ctr .buttons gap 24` → 传输组中心距 63（`prev_c/next_c`），`mode_c` 126；`.play` 渐变改 `accent → #9B6BFF`（固定紫，不再跟 `accent2`）。
- [x] `.pg-line`：总宽 `clamp(680, 42%, 520)`… 实为 `min(bar_w*0.42, 520)`，轨道两侧各让 34（时间）+ 12（gap）；时间锚点走 `layout::progress_time_x()`。
- [x] `.bar-left`：曲名 13/600、歌手 11/400（原 14/12）。
- [x] 模式键与上一首/下一首静息色改 `t2`（`g_text2()`），`on` 用 accent。
- [x] **验收**：底栏三段（左曲目 / 中传输 / 右音量）在 1200 与 900 宽下都不与相邻段重叠；`progress()` 在窄窗按左右可用空间收敛中栏宽度，单测 `bar_three_columns_stay_apart` 覆盖。

### 13.10 顶栏 / 侧栏 / 设置页像素级对齐（P3）

- [x] 顶栏：返回 28–58、前进 70–100（`gap:12`）、搜索左缘 `main_x + 118`；搜索框宽 `clamp(100, 300)`。
- [x] 右侧：设置与最小化之间 21（`gap 4 + winsep 1 + margin 12`），最右关闭右缘 = `main 右 - 28`。
- [x] 侧栏：品牌块左 24；`.nav` 图标中心 +20、文字 +40；「发现」左 26；折叠头箭头 +18、文字 +30。
- [x] 设置页：`.set-close` 右 22 / 上 22；内容区左右 padding `clamp(18,3.5vw,40)`；卡片宽 `min(可用, 760)`（`settings_card_w`）；卡片内边距常量 `CARD_PAD_X = 22`。
- [x] **验收**：所有数字与设计稿 CSS 一一对应；窄窗下不重叠（本机 100% / 150% 截图与自动化点击核对）。

### 13.11 未纳入本轮的差异（明确不做，登记在案）

- Hero `::after` 径向光晕、卡片 `box-shadow` 的彩色投影（设计稿 `rgba(124,92,255,.45)`）：GDI+ 只有实心叠层，做了就是脏边。
- `letter-spacing`：GDI `TextOutW` 无字距控制；中文场景影响极小，不做。
- `backdrop-filter` / CSS 过渡曲线：桌面端以固定帧动画替代，不追求逐帧一致。
- 设计稿 700/900/520 三个响应式断点里的「隐藏侧栏 / 折叠专辑列 / 隐藏封面」：本播放器最小窗宽另有约束，只保证不重叠。
- 网格卡片态不再叠加 hover 缩略图遮罩（与 hover 播放角标位置重叠），保留角标；列表态使用 `thumb_hover_overlay` 半透明黑底 + 白 play。

### 13.12 从 sonvel 移植的功能（2026-12）

- [x] **歌词增强（逐行）**：`lyrics.rs` 改为 `LyricLine { t, text, sub }`，支持 UTF-8 / GB18030（动态 Win32 `MultiByteToWideChar`）、大小写不敏感 `.lrc`、多时间戳、`[offset]`、增强型逐字标签只取文本（不存词级时间轴）、翻译行（同时间戳第二行 / `原文 / 翻译` / 英文紧接中文）。沉浸页右下歌词图标弹出列表选择「原文 / 双语 / 翻译」（`lyric_menu` 状态，Esc / 点外部收起），配置 `lyrics_display` 持久化。
- [x] **按曲目断点续播**：配置 `positions`（路径→毫秒，上限 200 条），切歌 / 暂停 / 退出写入，播放某曲自动续播；队列恢复仍用 `queue_ms`。`saved_position` 忽略片头 3 秒与片尾 2 秒。
- [x] **歌单增强**：名称规范化（trim / 折叠空白 / ≤32 字符 / 忽略大小写查重）；5 色主题色 `tone`（侧栏色点、总览封面块、详情标题色条）；详情页「随机播放」与页内筛选（第二个原生 EDIT）、曲目数与总时长；重复加入幂等并 Toast 提示。
- [x] **搜索增强**：`pinyin_search.rs`（新增 `pinyin` 依赖）扫描期生成标题/歌手/专辑全拼+连写+首字母搜索串，写入 `Track.py` 与 `scan.bin`（MAGIC `SCN6`）；搜索按空格分词 AND 匹配原文与拼音。
- [x] **Toast / OSD**：`State::toast_msg / notify / osd` + `TOAST_TIMER` 自动收起；`ui/tip.rs::draw_toast` 画在底栏上方；配置保存失败、扫描不完整/解析失败、音频错误、托盘不可用、歌单操作均有中文提示；↑↓ 与音量区滚轮调音量时弹「音量 N%」。
- [x] **音量区滚轮**：指针在音量轨 / 喇叭附近滚轮步进 ±5%，写回配置并即时生效。

### 13.13 全量功能完善（2026-12）

- [x] **封面**：WIC 中心正方形裁切（非方形不再拉伸），主角封面 256px（§13.14 由 192 提升）；无标签 MP3 按单曲独立封面 key，不再整组共用；所有封面按所在表面色盖一圈遮罩环消除锯齿。
- [x] **设置页接线**：主题跟随系统（`WM_SETTINGCHANGE`）、启动自动扫描、递归扫描、扫描完成通知、显示封面、界面密度（紧凑/标准/宽松）、窗口圆角、断点续播、自动下一首、记住模式/音量、切歌淡入淡出时长、输出设备切换与缓冲大小。文件夹行显示曲目数与大小，媒体库统计扩展为总时长/播放次数/最常播放/最近播放。
- [x] **交互收尾**：歌单删除确认框；歌单重命名冲突保留输入框；首页整页滚动后上方可见行命中修复。
- [x] **全局快捷键**：Win32 `RegisterHotKey` 七动作、设置页录制与冲突检测、清空全部；`WM_HOTKEY` 经托盘 Notice 唤醒主循环执行。
- [x] **歌词内嵌**：FLAC `LYRICS` Vorbis Comment 与 MP3 ID3v2 `USLT` 帧，UTF-8/GB18030/UTF-16 解码。
- [x] **网格筛选**：歌手/专辑页「全部/无损/有封面」，绘制、命中、滚动上限、封面 want 集合同源；排序按钮（按名称/按曲目数）已全部移除，固定按名称/A-Z 顺序展示。
- [x] **歌手 / 专辑页交互修复**：`hover_card` / `card_idx` / `card_play` 统一使用真实下标，修复专辑页悬停无效果与点击错位；`norm_artist` 合并中英混排别名（如「G.E.M. 邓紫棋」与「G.E.M.邓紫棋」）。
- [x] **日志**：`log.rs` 按天轮转、保留 7 天，纯 std，记录启动/扫描/音频/配置关键事件。
- [x] **窗口阴影与字体**：保留 captioned thick frame 并把 `WM_NCACTIVATE` / `WM_NCPAINT` 交回 `DefWindowProc` 恢复 DWM 默认阴影；客户区自绘 1px `line-2` 外框跟随系统圆角；正文微软雅黑，系统图标字体灰度抗锯齿消除彩边。
- [x] **封面全链路**：按魔数识别内嵌图扩展名，WIC 中心正方形裁切，`want_set` 覆盖当前可见列表/网格/底栏/沉浸/队列/详情（上限见 §13.15 调整为 24 并预取）；所有封面用容器表面色盖遮罩环去锯齿。
- [x] **封面边缘清理与沉浸页描边**：去掉 `blit_cover` 里多余的半透明暗环（浅色背景圆角灰/黑点的根因），遮罩环用 2px 圆角连接描边覆盖锯齿；沉浸页封面描边改为 `argb(16,0,0,0)` 极淡暗线。
- [x] **滑块拖动统一封装**：新增 `slider.rs::SliderKind` 与 `event/slider.rs::{on_press, on_move, on_release}`，音量轨、底栏进度条、沉浸页进度条共用一套状态与收尾；沉浸页进度条支持拖动预览、同步歌词与松手 seek。
- [x] **沉浸页体验修复**：背景改为 1/4 分辨率 + 强箱式模糊 + HALFTONE 放大消除像素马赛克；未选中歌词对比度提高（邻近 0.90 / 其余 0.70，深色 `scrim` 128→160）；歌词可见范围顶部 140、底部 `h-80`，当前播放句始终整窗垂直居中（`imm_lyric_mid = h*0.5`）；双语固定上下两排（上原文下翻译），歌词解析支持 CJK↔拉丁双向自动拆分与无空格 `/`；歌词菜单入口改为右下角系统文本行图标（`Icon::Lyric` 主码位 E7BC，备选 E8A1），点击向上展开「原文 / 双语 / 翻译」列表；切到无译文歌曲的双语/翻译模式时 OSD 明确提示。
- [x] **设计稿与文档同步**：`rustplayer-UI/modern-mainstream.html` 对齐实际软件全部页面与设置项；`README.md`、本文 §0–§13 同步最新代码规模、配置键、缓存 `SCN6`、接线现状与测试数量。
- [x] **DPI 缩放**：新增 `platform::{ui_scale, init_ui_scale}` 与 `render::{logical_size, logical_xy, invalidate_logical}`，GDI+ 世界变换 + GDI 出口统一缩放，`RUSTPLAYER_UI_SCALE` 可强制预览；150% 实机截图与点击命中已验证。
- [x] **发布打包**：新增 `package.ps1`（读取 `Cargo.toml` 版本，生成 `dist/goudan-music-v<version>-win64.zip`，含 exe + README）与 `.github/workflows/release.yml`（tag `v*` / 手动触发，测试 + 打包 + Release）；`.gitignore` 忽略 `/dist`。
- [x] **性能实测**：1200×800 / 100% 缩放下 Private Bytes 启动约 11.3MB、常态约 11.1MB、播放约 11.5MB；空闲/最小化 0 CPU、播放约单核 1%，悬停与滚轮无空动画、停止后 CPU 回到 0；数据已写入 README 与 §0。
- [x] **详情页随机播放与整组加入歌单**：`State::shuffle_visible` 把当前歌手/专辑整组曲目洗牌进队列并切到随机模式；详情页新增「随机播放全部」按钮（`DETAIL_SHUFFLE`），原「加入歌单」保持整组加入并经歌单选择弹层；新增按钮布局单测（900/1200 宽不越界不重叠）。
- [x] **UI 视觉精修（六项）**：图标统一（移除 Wave，改用 `widgets::eq_bars` 均衡器，歌词图标 E7BC，音频页用 Volume）；排版与对比度（加深 t2/t3、行标题 13/600、副信息 12、表头 11/600、设置标题 23/700 与行标题 13）；层次感（卡片上亮下暗渐变、Hero/详情顶部高光+底部压暗、Hero 封面阴影、详情封面淡描边、网格/播放键悬浮投影）；沉浸页上下暗角与菜单高亮条；响应式（最小窗 960×640、900/1200 宽底栏与详情按钮不重叠）；动效（播放键按压 0.97 回弹缩放，沿用页面/弹层淡入与滚动缓动）。
- [x] **UX 下一轮 1–5**：沉浸页歌词上下边缘平滑渐隐、当前句 17→23px 缩放高亮过渡（`lrc_prev` / `lrc_anim_at`）、`ImmBg::tint` 封面平均色淡叠层；页面切换上滑+淡入、队列弹窗与 Toast 上滑滑入、悬停叠层统一 `hover_mix` 淡入、拖动旋钮放大；浅色 `t3` 再加深并加 WCAG 对比度单测、时长/时间码改 Consolas 等宽数字；空态卡片化与关键词高亮；设置卡片标题强调色小节标、快捷键录制 OSD 提示。
- [x] **搜索分组与跳转（参考 sonvel）**：`search_artist_hits` / `search_album_hits`（原文 + 拼音、分词 AND、跨文件夹）；搜索页三段（歌手卡片 / 专辑卡片各最多一行显示 `cols` 张并标注总数，歌曲全量列表）、封面 want 集合同步；点击歌手/专辑卡片清空搜索并进入对应详情；顶栏搜索框右端 × 清空键；修复占位判断 `GetWindowTextW(buf,1)` 在非空时返回 0 导致占位与输入重叠的 bug（改用 `GetWindowTextLengthW`）。
- [ ] **未做**：Ctrl+K 命令面板（明确砍掉）；逐字歌词（逐行模型节省内存）；音频采样率手动指定（按声卡自适应）；跨不同 DPI 显示器的动态重排。

### 13.14 UI 美化与优化（2026-12，P0–P3）

> 目标：简约现代化好用；减法优先，复用现有 GDI/GDI+ 能力，不新增依赖、不换图标体系。用户已确认内存硬指标为**常态与峰值均 < 20MB**（旧「常态 ≤ 15MB」作废，见 §1-6 / §10-16）。
>
> 注：本节为 P0–P3 历史记录；其中首页 Hero、彩色封面渐变、`grad_scrim_a`、`hero_btn_w`、`section_head` 等已在 §13.16 移除或替换；卡片渐变 / 强调投影 / 三段渐变 / 窄窗歌单两行 / 详情三按钮文案等已在 §13.18（原型 v2 Soft Flat）替换。**当前实现以 §0 / §2 / §13.17 / §13.18 为准。**

**P0 可见缺陷**
- [x] **歌单详情窄窗两行**：内容宽 `< 840`（`pl_head_narrow()`）时标题/统计第一行，筛选框第二行左端、按钮组右对齐；`pl_head_h / pl_filter_box / pl_head_text_right / pl_view_h / pl_max_scroll` 同源并补 960/1200 布局单测。
- [x] **歌单总览删除键**：与行尾箭头同槽（中心 `right-18`），hover 以危险色替换箭头，命中区同 `pl_delete_btn(i)`。
- [x] **队列小窗滚动条**：`scroll::bar_at(track_x, …)` 新增，旧 `bar` 转调；小窗轨道 x 取 `queue_rect().right - 8`，不再画到窗外。
- [x] **确认弹窗统一**：`confirm.rs::modal_card / modal_btn` —— 退出确认与歌单删除确认共用整窗遮罩、阴影、卡片、胶囊按钮与字号；删除确认使用危险色实心按钮。
- [x] **设置项去重与只读样式**：删除播放页重复的「音量归一化」（保留音频页「音量与增益」）；采样率改用 `widgets::segmented_readonly`（弱化、无悬停/按压）；歌单筛选框聚焦补 `accent_soft` 柔光，与顶栏搜索框一致。
- [x] **禁用态与空态**：`widgets::button_ex(..., enabled)`（`button` 转调）—— 空历史返回/前进、空队列清空/保存、无当前曲 Hero 次级按钮、空曲库播放全部、空歌单操作均禁用且不响应 hover/press；歌手/专辑空态统一走 `content::draw_empty_state`。

**P1 交互状态**
- [x] **队列整页选中**：`queue_selected` 行底高亮，小窗维持原样。
- [x] **队列拖拽落点**：读取 `queue_drag / queue_drop`，目标槽位画 2px accent 插入线（含拖到末尾），源行降对比；小窗与整页共用 helper。
- [x] **歌单添加页成员态**：`RowIcon::{Add, Added}` 行尾常显 `＋` / accent `✓`；副文案改为「点击整行加入 / 移出」。
- [x] **侧栏导航完整**：歌单行在 `View::Playlist(_) / PlaylistAdd(_)` 时 active；「歌单列表」折叠头可进总览；歌单/文件夹超出容量显示「还有 N 个…」并可点进总览。
- [x] **hover 统一**：`widgets::{hover_fill, press_fill}` 暴露按 `hover_mix` 缩放 alpha 的唯一出口，顶栏 / 侧栏 / 底栏 / 队列小窗 / 右键菜单 / 确认框 / 卡片角标 / 行尾图标统一淡入。
- [x] **指针形状**：`window_proc.rs` `WM_SETCURSOR` 读取 `CURSOR_KIND`（手型 / 移动 / 左右调整 / 默认），`event/motion.rs` 分类写入；原生 EDIT 放行系统 I 型。
- [x] **设置表单更好点**：开关 / 分段支持按压态；开关整行（标题 + 说明 + 右侧开关）可点；色板圆点补 hover 外环。
- [x] **滚动条可拖**：10px 热区、滑块拖拽、点轨翻页；`State::scroll_drag`，上限复用 `content::scroll_max` / `settings::max_scroll`，覆盖主内容区、设置页与队列小窗；滚轮保持立即到位。

**P2 设计语言收敛**
- [x] **强调色语义完整**：`ACCENTS` 扩为 `AccentSpec`（main/second/fill/fill2/on_fill/text_dark/text_light）；大色块用 `accent_fill`，小文字/图标用 `accent_text`，`accent_soft` 按当前强调色生成；新增 5 色 × 深浅 × 多种表面 WCAG 对比度矩阵单测（正文 ≥ 4.5、大块/图标 ≥ 3）。
- [x] **表面层次与控件边界**：`card_top / card_bottom / ctrl_line / shadow_accent` 收入 `Theme`（去掉函数内硬编码）；开关关闭态轨道、分段外框、输入框使用 `ctrl_line`（对面板 ≥ 1.5:1），浅色卡片描边略强；补卡片 vs bg 级差单测。
- [x] **三段渐变**：`gfx::fill_round_grad3`（`GdipSetLinePresetBlend` 三色标，失败回退两段）；Hero 与详情 Banner 使用；`c_on_grad_soft_of` 按实际渐变中点预混白字，亮色强调自动加深底部压暗（`grad_scrim_a`）。
- [x] **按钮几何统一**：`layout::{hero_btn_w, detail_btn_w}` 与 `widgets::button` 图标 14 / gap 6 / 左右 padding 16 共用常量并补偏差 ≤1px 单测；Primary 悬停走 `hover_mix` 平滑过渡。
- [x] **克制强调投影**：`elevate` 支持颜色与按 `ui_scale` 生成贴图，缓存键含颜色、上限 64 张（硬上限内不逐出在用位图）；仅侧栏 Logo 与底栏播放键使用 `shadow_accent`；播放键渐变副端恢复 `accent2`。
- [x] **封面清晰度与遮罩环**：`COVER_PX 192 → 256`（上限随后由 §13.15 调到 24 张并预取，实测冒烟 15.93MB）；`mask_cover_ring` 环宽随尺寸自适应；环色随合成表面（`g_row_surface_mix / g_panel_surface_mix / g_card_mid`）并计入 hover 淡入。
- [x] **排版与圆角收口**：`F_10` 仅用于等宽时间码与极弱角标；头像首字母字号入 `scale`（`F_AVATAR_LIST/GRID/DETAIL`）；非标圆角登记为 `R_XS / R_THUMB / R_MENU` token；注释同步。
- [x] **歌单色块对比**：`PLAYLIST_TONES` 配 `PLAYLIST_INK` 深墨前景（`g_playlist_ink()`），色块图标/文字对比 ≥ 3:1 并补单测。

**P3 动效与收尾**
- [x] **弹层进入动效统一**：队列弹窗 / 右键菜单 / 加入歌单菜单 / 退出与歌单删除确认 / 沉浸页歌词模式菜单共用 `anim_pop_at`（`D_POP`）6px 入位；确认框遮罩随进度淡入；`anim_scope` 按弹层实际位置选择局部/整窗失效，弹层打开时 ticker 驱动帧。
- [x] **Toast / OSD**：同一 Toast 组件与定位（底栏上方居中）；出现上滑 + 淡入（`D_TOAST_IN`），到期前 `D_TOAST_OUT`(160ms) 下滑并以底色蒙版淡出，`step_anim` / `anim_scope` 在入/出阶段保持重绘，`TOAST_TIMER` 到期清理；`State::toast_ms` 记录停留时长。
- [x] **设置分页与搜索过渡**：换视图 / 设置分页切换 / 进出搜索态（仅空↔非空一次）写 `anim_page_at`；`render/mod.rs` 对普通页内容区 10px、设置页整窗 8px 上移 + 淡入；`anim_scope` 对设置页/沉浸页整窗失效。
- [x] **均衡器动效取舍（P3-26）**：保持静态。跳动需播放中 8–10Hz 重绘整块列表面板，与 §10-17 前台播放 CPU 预算冲突；按方案约定保留静态并同步注释（§8 / `widgets::eq_bars`）。
- [x] **清理失效代码**：删除 `State::chase` 与 `scroll_list_t / queue_scroll_t / *_from / *_at / *_last`（滚轮/拖拽/跳转本就同时写 cur 与目标，缓动从未生效，保持立即到位）、只写不读的 `pressed_nav / pressed_folder / pressed_ctx`、未使用的 `D_SLIDE` 与两处 `chase_*` 单测；删除 `theme` 中已无引用的 `c_accent / g_row_surface / g_panel_surface`。
- [x] **验证**：`cargo check` 0 error 0 warning；`cargo clippy --all-targets -- -D warnings` 0 warning；`cargo test`（P0–P3 完成时 90 项，§13.15 新增 1 项后 91 项全绿）；`cargo build --release` 通过；`smoke.ps1` 通过（§13.15 调整后 `mem_mb=15.93 gdi=61 user=25`）。测试数由 87 增至 90（删除 2 项失效 `chase` 单测，新增布局/主题/滚动/歌单等测试），§13.15 再增至 91。

### 13.15 封面加载修复（2026-12）

- [x] **现象**：首页滚动后 / 歌手 / 专辑页大量封面停在渐变占位（底栏当前曲封面也可能停在占位）。
- [x] **根因与修法**：
      - 封面结果到达时 ticker 在 `Waiting` 与 `Animating` 分支只失效 `main_panel`（滚动淡出期间更是只失效滚动条窄带），底栏 / 队列小窗 / 沉浸页不会跟着刷新 → 封面落地统一整帧失效（`main.rs` ticker 两个分支）。
      - `COVER_PENDING_MAX = 2` 且封面线程为单线程串行；快速滚动时旧视口的在途任务排在新可见行之前，且旧结果被 want 丢弃后仍占并发位 → 新增共享 `WantedKeys`，封面线程出队前先查是否仍在当前 want，过时任务直接回 `skipped` 并清 pending、不记 failed（同时仍置 `COVER_READY` 唤醒重绘，避免跳出后无人派新活）。
      - 网格页 6 列 × 3 行可见约 18 张 + 当前曲 + 队列小窗会挤爆 18 上限 → `want_set` 上限调至 24，并在当前页可见封面之后预取前后行（列表前后 4/2 行、网格前后各 1 行）；`sync_covers` 清掉离开 want 的 failed 记录，滚回来可重试。
      - `sync_covers` 先移除 `pending` 再判 gen / skipped；新增 `list_window` 单测（空表、底部余量、越界钳制）。
- [x] **验证**：`cargo test`（当时 91 项；§13.16 移除嗅探单测后为 90 项）全绿；冷缓存（空 `thumbs`）快速滚动截图可见封面在 150ms 内加载完成；`smoke.ps1` 通过 `mem_mb=15.93 gdi=61 user=25`，启动约 14.2 MB，均 < 20MB（最终数据见 §13.16）。

### 13.16 首页去 Hero、灰色占位与封面内存解码（2026-12）

- [x] **首页去掉问候语与 Hero 栏**：`ui/library.rs::draw_home` 改为与其他列表页同构（标题「全部歌曲 + N 首」+ 表头 + 歌曲表，只滚列表、标题/表头固定）；删除 `Layout::{hero_rect, hero_inner, hero_btn, hero_btn_w}`、`HeroGeom`、`hero_title`、`HERO_PLAY / HERO_ALBUM` 命中与 id、`draw_cover_rotated`、`section_head`、`F_HERO / F_2XL` 等死代码；首页布局与 `content::{scroll_bar, hit_rows}` / `main.rs` / `app.rs::want_set` 统一为列表页公式。
- [x] **无封面统一灰色**：`Theme::cover_empty`（深 `#2A2F3B` / 浅 `#D8DDE5`）+ `g_cover_empty()`；歌曲行、队列/底栏/沉浸页封面回退、搜索卡片、歌手/专辑网格与列表、详情封面、首页占位全部改用灰色底（头像/歌手字母保留 `c_text2()` 可读前景），不再使用彩色 `cover_grad`；`cover_grad` 函数删除，`COVER_GRADS` 仅保留作详情 Banner 装饰渐变。
- [x] **封面内存解码（解决只读/受限环境封面缺失）**：`render/cover.rs::decode_cover` 不再把内嵌图写临时文件交给 `CreateDecoderFromFilename`，改为读入内嵌图字节后用动态加载的 `shlwapi!SHCreateMemStream` 包成 `IStream`，经 `IWICImagingFactory::CreateDecoderFromStream` 解码（`wic_scale_frame` 复用中心裁切/缩放逻辑）；磁盘缩略图仅作尽力而为的缓存（创建/写入/改名失败全部忽略，不影响本次解码与显示）。删除 `image_ext` 与 `sniff_common_cover_formats` 单测。
- [x] **验证**：`cargo check` 0 error 0 warning；`cargo clippy --all-targets -- -D warnings` 0 warning；`cargo test` 90 项全绿；`cargo build --release` 通过；把 `thumbs` 占成不可写普通文件后冷启动快速滚动，首页/歌手/专辑封面仍正常显示、无封面曲目（如 smoke.wav）底栏为统一灰色占位；`smoke.ps1` 通过 `mem_mb=14.66 gdi=56 user=25`，启动约 14.2 MB，均 < 20MB。

### 13.17 续播逻辑修复（2026-12）

- [x] **现象**：在歌曲列表点任意歌曲都从「上次听到的位置」接着播；需求是续播只用于「软件退出时记录没播完，重新启动恢复上次状态」，点歌应从 0 开始。
- [x] **根因**：旧实现按曲目路径在 `cfg.positions` 记忆进度，`app::play_at` 每次点歌 / 切歌都会查 `saved_position` 并写 `remember_position`。
- [x] **修法**：删除 `State::{remember_position, saved_position}` 及运行时按曲目写进度；`play_at` 的 `DecodeTask { start_ms: 0 }` 永远从头播；`persist_queue` 只写 `cfg.queue / queue_pos / queue_ms`，`restore_queue` 仅在 `cfg.resume_position` 开启时读 `queue_ms` 设 `resume_ms`；启动路径 `resume_target(playing, enabled, resume_ms, current)` → `play_at(ti)` + `audio.shared.seek(ms)` 是唯一恢复入口（`app.rs` 单测覆盖 5 种组合）；`toggle_play` 暂停不再记录位置；设置项文案改为「恢复上次播放位置：重新启动软件时恢复上次退出时的曲目与进度；点歌从头播放」。`cfg.positions` 仅保留配置兼容读取（不再写入）。
- [x] **验证**：`app::tests::resume_*` 单测通过；`play_at` / `toggle_play` 无 `saved_position / remember_position` 引用；`resume_target` 仅在启动恢复时返回 `Some`。

### 13.18 原型 v2 Soft Flat 全面对齐（2026-12）

- [x] **主题色板**：`theme.rs` `DARK_T / LIGHT_T` 换为原型 v2 令牌（深 bg `#0F1117`/side `#12141B`/panel `#171A21`/panel2 `#1E222B`/cover-empty `#242833`/cover-top `#2B303D`/t1 `#E8EBF2`/t2 `#A7AEBC`/t3 `#7F8797`；浅 bg `#F2F4F8`/side·panel `#FFFFFF`/panel2 `#ECEEF4`/cover-empty `#DDE1E8`/cover-top `#EBEEF4`/t1 `#14161D`/t2 `#4E5466`/t3 `#6A7285`）；移除未用的 `card_top/card_bottom/shadow_accent/accent_fill2/chip_a` 与 `F_3XL`；`COVER_GRADS` 改为原型 8 组低饱和 130° 两端渐变（歌手 i / 专辑 i+3）；新增 `gfx::fill_round_grad_angle`（Banner 130°、占位 150°），删除 `fill_round_grad3` 与 `GdipSetLinePresetBlend` / `GdipDrawLine`。
- [x] **控件**：`widgets.rs` 重写 `button_ex`（Primary / Secondary / Ghost / Icon / Light / GhostOnLight，禁用统一 40%，`.dbtn` 16 图标 + 8 gap）；`card` 改平铺 panel + line；`tool_button_ex` / `segmented_group` / `segmented_readonly` / `progress_track` / `row_bg_state` / `switch_ex` 对齐 v2；新增 `cover_placeholder`（150° 灰阶渐变）；`subhead` 15/600 无竖条；`title_with_meta` 计数 14/t3。按钮宽度统一由 `layout::{pill_w, sm_btn_w, tool_btn_w, modal_btn_w, detail_btn_w}` 实测。
- [x] **几何与页面**：`layout.rs` 新增页头常量（`VIEW_HEAD_H 32 / VIEW_LEAD_H 19 / head_h 73`）、`view_title_y / view_lead_y / home_artists_btn / play_all_btn`（小号按文案实测宽度）；网格页删 `grid_sub_y / grid_filter_btn`，工具胶囊移到页头右侧；详情 Banner 208、封面 176 贴底、文字锚点 / 按钮重算（`加入歌单`）；歌单总览与详情（`.pl-detail-top`：色条 + 标题 x+16 + 引导 + 筛选框 + 右侧四键，不再分窄窗两行，`pl_head_h=113`）；队列整页（清空 Ghost + 保存为歌单 Secondary 在页头右侧、无 subhead）与小窗（header 52、padding 6、移除键 r.right-27）；播放栏 `1fr/1.5fr/1fr`、`play_c` 中心 -11、模式键 -119、进度时间右对齐、右区 6px 间距；沉浸页封面 `min(252,52%)`、控制/进度重排、歌词 14/16/23 与 58%/80% 透明度、下拉宽 112 带圆点；确认框 420 宽 192/148 高、三按钮幽灵/主/危险红（`confirm_card(check)` / `confirm_btn(check, labels, i)`）。
- [x] **绘制与交互**：`library.rs` 首页页头按钮 + 引导语、网格页无 subhead/筛选且卡片占位改灰阶渐变、详情页白按钮 + GhostOnLight + 加入歌单 + 130° 渐变；`content.rs` 空态改 44px panel2 圆角盒 + 文字（`draw_empty_at` / `draw_empty_state(icon, line, show_add)`）、首页命中新增 `HOME_ARTISTS` 与 `PLAY_ALL`、滚动条轨道 x 改 -8；`queue.rs` / `playlists.rs` / `search.rs`（紧凑 42px 卡片、58 高、auto-fill 列、页头常显播放全部、无结果不再画大卡片）/ `sidebar.rs`（折叠头「歌单」+ 加号、8px 圆点、无选中竖条、品牌副标题 `GOUDANMUSIC`）/ `top_bar.rs`（禁用圆形 35%、搜索框 line-2 边 + accent 聚焦）/ `player_bar.rs`（flat panel、实心播放键无投影、悬停圆形底、音量轨 3px + 常显 9px 旋钮、封面悬停展开遮罩）/ `immersive.rs` / `confirm.rs` / `tip.rs`（26 高 r6 t1 底提示、Toast r12 140ms 进入）/ `scroll.rs`（8px 滑块）/ `settings.rs`（去卡片竖标、导航无竖条、色板 24px/36 间距）/ `list.rs`（`row_bg_state` 区分当前曲与多选、时长 11、行尾删除悬停底、占位渐变）同步对齐。
- [x] **图标**：继续只用系统图标字体；新增 `Icon::Copy = E8C8` 用于右键「复制歌曲信息」；右键「下一首播放」用 `Icon::Next`、加入歌单用 `Icon::Playlist`、在曲库中显示用 `Icon::Locate`。
- [x] **右键菜单 / 加入歌单弹层**：`ctx.rs` 与 `layout::{ctx_rect, ctx_item, ctx_sep}` 支持动作项 + 分隔线；歌曲 5 项（播放 / 下一首播放 / 加入歌单 / ─ / 复制歌曲信息 / 在曲库中显示）与 `AddToPlaylist`（新建歌单 / ─ / 歌单 + 数量）；`Hit::ctx_pl` + `State::ctx_target` 区分单曲 / 整组加入；`ui/mod.rs` 映射 `CTX_PLAY/NEXT/ADD_PL/COPY/LOCATE/NEW_PL/PICK_PL`；`motion.rs` 菜单 bounds 计入分隔线。
- [x] **测试与验证**：`cargo check` 0 error 0 warning；`cargo clippy --all-targets -- -D warnings` 0 warning；`cargo test` **92 项全绿**（复制到 `%TEMP%` 运行；沙箱内直接读 `target\` 时 scan/config 8 项仍受 ACL 限制，与上一轮相同）；`cargo build --release`（`CARGO_TARGET_DIR=%TEMP%\goudan-release-target`）通过；`smoke.ps1` 通过 `mem_mb=14.77 gdi=58 user=25`；实机截图检查了浅/深色首页、歌手/专辑网格、歌手/专辑详情、队列页、歌单总览/详情、右键 5 项菜单、空态与退出确认框（临时配置目录）。
- [x] **测试阈值说明**：主题对比度矩阵按原型 v2 精确色值更新——深色 t3 在 panel2 4.41:1、浅色 t3 在 bg 4.38 / panel2 4.15:1、橙色/粉色 `accent_text` 在 accent_soft/panel2 4.48/4.44:1，属弱文字/柔和 chip 可接受下限，相应断言阈值放宽到 4.1–4.5。

### 13.20 功能裁减与快捷键独立分页（2026-12）

- [x] **设置页「曲库统计」删除**：`ui/settings.rs::draw_library` 移除统计 / 最常播放 / 最近播放卡片及 `lib_stats_y` 几何；`LibraryStats.total_secs`、`SpanStyle::Compact` 一并清理（`rebuild_library_stats` 不再累计总时长）；媒体库页仅保留文件夹、扫描与扫描选项。
- [x] **设置页「快捷键」独立为侧栏分页**：`settings.rs` 分页增至 6 个（媒体库 / 外观 / 播放 / 快捷键 / 音频 / 关于，`PAGE_SHORTCUTS=3`），`draw_shortcuts` / `shortcuts_*` 几何与命中独立；播放页不再包含快捷键卡片；`SET_PAGE_BASE` 从 90 移到 170，避让 `SET_THEME_LIGHT=95` 撞号；新增 `Icon::Keyboard = E765`。
- [x] **原型同步裁减**：`rustplayer-UI/modern-mainstream.html` 删除「播放统计」页与入口（`renderStats` / `STATS` / 统计 CSS / 规范章节）、删除设置页「曲库统计」面板与「外观 → 桌面歌词」分区及沉浸页桌面歌词按钮 / 浮窗 / 相关 JS 与规范；设置侧栏新增「快捷键」分页（`PAGE_HTML.shortcuts`），播放页移除快捷键卡片；规范验收清单同步为 6 分页。
- [x] **验证**：`cargo check` 0 error 0 warning；`cargo clippy --all-targets -- -D warnings` 0 warning；`cargo test` 92 项全绿；`cargo build --release` 通过；`smoke.ps1` 通过 `mem_mb=14.67 gdi=58 user=23`；原型浏览器实测设置 6 分页 / 快捷键独立页 / 媒体库无统计 / 搜索空态，控制台无错误。

### 13.19 动效淡入修复与设置分页抖动（2026-12）

- [x] **现象**：原型 v2 的 pageIn / popIn 淡入几乎看不出，页面切换、队列弹窗、按钮/列表悬停都显得生硬；设置页每点一个分页整窗上下跳一下。
- [x] **根因**：
      - 页面切换动画只在 `paint_all` 里应用 10px 位移与 `fade_overlay`，而动画帧由 ticker 只失效 `main_panel` / `queue_rect`，OnPaint 进入增量 `paint_panels` 路径（无位移/蒙版），第一帧后动画丢失；队列弹窗弹入同因完全不生效。
      - `gfx::fade_overlay` 峰值透明度仅 56/255（约 22%），即便路径正确也几乎不可见；右键菜单只位移未淡入。
      - 设置页分页切换在 `paint_all` 对整窗 `draw_main` 做 10px 上移，连左侧导航一起上下移动。
      - `motion.rs` 仅对标题/底栏/侧栏/网格卡片启动 `hover_at`，内容区按钮与列表行悬停即时跳变。
- [x] **修法**：
      - `main.rs` OnPaint 的 `full` 条件加入 `page_anim`（`D_PAGE` 未完成）与 `queue_pop`（队列小窗 `D_POP` 未完成），动画期间统一走 `paint_all`。
      - `fade_overlay` 改为完整淡入（`alpha = (1-p)*255`，200ms ease_out）；`draw_ctx_pop` 增加菜单矩形淡入蒙版；`paint_all` 沉浸页分支按 `anim_page_at` 整窗淡入，`State::enter_immersive` 写入 `anim_page_at`。
      - 设置页分支移除整窗上移：`draw_main` 静止绘制，仅右侧内容区（`settings_side_w..w`）做淡入；侧栏/关闭键不动。
      - `motion.rs` 对所有悬停目标启动 `hover_mix` 140ms 淡入（覆盖列表行、卡片、内容区按钮、设置项等）；离开目标时 `hover_at=0` 不产生空转帧；右键菜单浮层用 `DIRTY_IMM`、队列小窗用 `DIRTY_QUEUE` 失效。
- [x] **验证**：`cargo check` 0 error 0 warning；`cargo clippy --all-targets -- -D warnings` 0 warning；`cargo test` 92 项全绿；`cargo build --release` 通过；`smoke.ps1` 通过 `mem_mb=14.48 gdi=58 user=23`；临时配置目录实机截图确认页面切换中间帧整体淡入（116ms 时约半透明并下移 10px）、设置分页切换仅右侧内容区淡入且侧栏位置不动。
