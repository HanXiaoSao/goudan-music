# 狗蛋音乐 · GoudanMusic

<img src="assets/goudan-logo.svg" width="72" alt="狗蛋音乐 Logo" />

**狗蛋音乐 — 名字很土，内存很狠的 Windows 音乐播放器**

**<20MB 内存 / 0 空闲 CPU / 87 项测试**

> GitHub 仓库与 Cargo 包/可执行文件名均为 `goudan-music`（Cargo 不允许包名含空格，英文显示名为 `GoudanMusic`）。首次运行会从旧 `%APPDATA%\RustPlayer` 自动迁移配置与曲库缓存。

Windows 本地音乐播放器，支持 FLAC / MP3 / M4A（AAC 与 ALAC）/ AAC / WAV / OGG Vorbis。纯 Rust + Win32 + GDI/GDI+ 全自绘，不依赖 UI 框架、WebView 或运行时。

- 规模：62 个源文件 / 约 2.03 万行 Rust；运行时依赖 `symphonia` + `cpal` + `winapi` + `native-windows-gui` + `pinyin`（仅用于扫描期生成搜索串）
- 窗口：默认 **1200×800**；保留系统 captioned thick frame 以启用 DWM 默认阴影，Win11 系统圆角（可关）、Win10 系统直角；客户区最外层自绘 1px `line-2` 外框跟随系统圆角
- 实测（Windows 10、1200×800、100% 缩放）：Private Bytes 启动/播放约 **11.1–11.5 MB**，空闲与最小化 0 CPU，播放约单核 1%；快速悬停与连续滚轮后停止即回到 0 CPU，GDI/USER 句柄无增长。硬指标：峰值 < 20MB、常态 ≤ 15MB
- 外观：现代主流风格 —— 深/浅/跟随系统主题 + 5 组可选强调色、圆角卡片、渐变 Hero、界面密度可调、DPI 缩放（100%–300%）；正文用微软雅黑，图标用 Windows 系统图标字体（Win11 `Segoe Fluent Icons`，Win10 回退 `Segoe MDL2 Assets`，灰度抗锯齿）；卡片渐变层次、强调色小标题、统一均衡器指示与播放键按压缩放；窗口最小尺寸 960×640；设计稿见 `rustplayer-UI/modern-mainstream.html`

## 功能

| 模块 | 能力 |
|---|---|
| 播放 | cpal 输出 + symphonia 解码（按声卡自适应采样率与声道）、无锁环形缓冲、列表循环 / 单曲循环 / 随机、播放全部、播完自动接下一首（可关）、进度拖拽、音量、ReplayGain（只衰减不放大）、切歌淡入淡出（关闭 / 150ms / 300ms）、输出设备切换与缓冲大小（默认 / 256 / 512 / 1024） |
| 曲库 | 多文件夹扫描（可开关递归）、后台扫描与取消、专辑聚合（同名合并、多位艺术家）、歌手分组、分组搜索（歌手卡片 / 专辑卡片 / 歌曲列表三组展示，支持全拼、连写、首字母与空格分词 AND；点歌手/专辑卡片直接进详情，命中关键词高亮） |
| 封面 | 内嵌封面（MP3 ID3v2 / FLAC / MP4）、按魔数识别 JPG/PNG/GIF/BMP/TIFF/WebP、WIC 中心正方形裁切、192px 缩略图磁盘缓存；真实封面覆盖歌曲行、网格/列表、底栏、首页 Hero、详情、沉浸页、队列与歌手头像；按所在表面色盖一圈遮罩环消除锯齿毛边；无封面回退渐变 + 首字母 |
| 侧栏 | 品牌 Logo；发现（首页 / 歌手 / 专辑 / 播放队列，带队列计数）；可折叠歌单列表（5 色主题色圆点与数量）；可折叠文件夹（点击筛选） |
| 顶栏 | 返回 / 前进、胶囊搜索框（带右侧 × 清空键）、主题切换、设置、最小化 / 最大化 / 关闭 |
| 首页 | 问候语 + Hero（继续收听：暂停/播放、查看当前专辑、当前封面 + 4° 倾斜）+ 全部歌曲表；点「全部歌曲」进入完整歌曲页（播放全部 / 定位） |
| 歌手 / 专辑 | 网格 / 列表切换；筛选（全部 / 无损 / 有封面）；悬停出现强调色播放角标（点角标直接播放该组），点卡片进详情页（Banner + 封面 + 播放全部 + 随机播放全部 + 整组加入歌单 + 曲目表）；歌手名归一化会合并「英文别名 + 中文名」的同一歌手 |
| 歌曲表 | 行高随界面密度变化（紧凑 46 / 标准 54 / 宽松 64）；序号 + 真实封面 + 歌名 / 歌手 / 专辑 / 时长，列宽按设计稿 2:1:1 分配、行底铺满整行；当前曲 3px 强调色竖条 + 静态均衡器与强调色标题 |
| 播放队列 | 右下角小窗 + 整页（行高随密度 52 / 60 / 68）；播放、移除、清空、保存为歌单、拖拽重排、重启恢复 |
| 歌单 | 自建歌单总览、详情、新建 / 重命名 / 删除（删除确认框）、随机播放、页内筛选、添加歌曲页（整行点击加入/移出），名称规范化与忽略大小写查重 |
| 沉浸页 | 强模糊封面背景（1/4 分辨率多次箱式模糊 + HALFTONE 平滑放大，无像素块）、大封面、歌名 / 歌手·专辑、上一首/播放/下一首、进度条与时间码、逐行歌词（`.lrc` 与内嵌 FLAC `LYRICS` / MP3 ID3v2 `USLT`，支持 UTF-8 / GB18030 / UTF-16；当前句垂直居中，右下歌词图标展开列表选择原文 / 双语 / 翻译，双语上下两排、中文/英文原词与译文均可自动拆分，点击歌词跳句）、左上返回 |
| 设置 | 5 分页、全部接线：媒体库（文件夹增删与曲目数/大小、扫描、自动扫描/递归/通知、统计与最常播放/最近播放）、外观（浅色/深色/跟随系统、5 强调色、密度、显示封面、窗口圆角）、播放（断点续播、自动下一首、记住模式、淡化时长、默认模式、关闭行为、ReplayGain、7 动作全局快捷键录制与冲突检测）、音频（输出设备切换、采样率展示、缓冲大小、记住音量）、关于（版本与格式） |
| 弹层与提示 | 行右键菜单（播放 / 下一首播放 / 复制标题）、详情「加入歌单」菜单、多选浮动条、关闭确认框、歌单删除确认框、图标键悬浮提示、Toast 与音量 OSD、细圆角滚动条 |
| 系统集成 | 通知区域图标、媒体键、全局快捷键、**关闭默认隐藏到托盘并继续播放**、按天轮转日志（保留 7 天） |

## 构建与运行

```bash
cargo build --release
cargo run --release
```

需要 Windows 10 1809 及以上、Rust stable。`cargo test` 有 87 项测试（布局几何与边界、队列与随机顺序、歌单批量去重、派生缓存、配置容量与原子写、扫描通道、解码代次、歌词解析、主题、图标码位、时间格式、搜索高亮等）；`cargo clippy --all-targets -- -D warnings` 零告警；`cargo build --release` 必须通过。

自动 UI 冒烟：

```powershell
powershell -ExecutionPolicy Bypass -File .\smoke.ps1
```

脚本会启动 release 程序，自动打开设置页并滚动、播放临时 WAV、进入沉浸页，比较截图哈希并校验内存预算和 GDI/USER 句柄。`.github/workflows/ci.yml` 在每次 push / PR 执行 Clippy、测试和 release 构建。

## 发布打包

```powershell
.\package.ps1
```

产物：`dist\goudan-music-v<version>-win64.zip`（包含 `goudan-music.exe` 与 `README.md`）。推送 `v*` 标签或手动触发 `.github/workflows/release.yml` 会在 Windows 上运行测试、打包并上传 GitHub Release；常规提交由 `.github/workflows/ci.yml` 做 Clippy、测试和 release 构建门禁。

## 使用

| 操作 | 效果 |
|---|---|
| 双击歌曲行 / 单击底栏播放钮 | 播放 / 暂停 |
| 顶栏搜索框 | 输入即分组展示歌手 / 专辑 / 歌曲（支持拼音与多关键词）；点歌手或专辑卡片直接进详情；点框内 × 或 Esc 清空返回 |
| 首页 Hero「播放 / 暂停」 | 播放或暂停当前曲；无当前曲时从第一首开始 |
| 首页 Hero「查看专辑」 | 打开当前曲目所属专辑 |
| 首页「全部歌曲」标题 | 打开完整歌曲页（播放全部 / 定位） |
| 歌手 / 专辑页右上「网格 / 列表」 | 切换卡片与紧凑列表；「全部 / 无损 / 有封面」筛选 |
| 单击底栏左侧封面 / 右下展开键 | 进入沉浸页 |
| 沉浸页右下歌词图标 | 点开上拉列表选择「原文 / 双语 / 翻译」（仅逐行，不保存词级时间轴）；点击歌词跳句 |
| 沉浸页进度条拖动 | 与底栏进度条、音量轨共用同一套滑块拖动逻辑；拖动时预览时间并同步歌词，松手才 seek |
| 沉浸页左上返回 / Esc | 退出沉浸页 |
| 顶栏月亮/太阳、设置 → 外观 | 切换深 / 浅主题；设置页可改「跟随系统」与强调色 |
| 右键歌曲行 | 播放、下一首播放、复制标题 |
| 点底栏右侧喇叭 | 静音 / 恢复；旁边横向音量轨可拖动；音量区滚轮 ±5% 并弹 OSD |
| 点底栏右侧队列键 | 播放队列小窗（点窗外或 Esc 收起） |
| 拖动底栏进度线 | seek（松手生效）；拖动时显示当前 / 总时长 |
| 滚轮 | 滚动当前页（首页整页滚动含 Hero） |
| 全局快捷键（默认） | `Ctrl+Alt+Space` 播放/暂停、`Ctrl+Alt+Left` 上一首、`Ctrl+Alt+Right` 下一首；设置页可录制全部 7 个动作或清空 |
| Esc | 逐层关闭：歌单删除确认 → 关闭确认 → 快捷键录制 → 设置子页 → 离开设置 → 扫描取消 → 多选 → 右键菜单 → 队列小窗 → 清空搜索 → 退出沉浸 → 详情/歌单/首页 |
| 侧栏歌单 / 文件夹折叠头 | 展开 / 收起；歌单区收起后文件夹分组上移 |
| 点「最小化」 | 隐藏到通知区域（托盘不可用时退化为最小化到任务栏） |
| 点「关闭」 | 默认隐藏到通知区域并继续播放；设置可改为每次询问 / 直接退出 |

## 配置

配置在 `%APPDATA%\GoudanMusic\config.json`（首次运行自动创建，写入采用临时文件 + 重命名，失败保留旧文件）。

| 键 | 默认值 | 说明 |
|---|---|---|
| `dark` | `true` | 深色 / 浅色 |
| `theme_follow` | `false` | 跟随 Windows 浅色/深色（`WM_SETTINGCHANGE`） |
| `accent` | `0` | 强调色下标 `0..4`（星云紫 / 青 / 蓝 / 橙 / 粉） |
| `volume` | `0.8` | 0.0–1.0 |
| `play_mode` | `"loop"` | `loop` / `single` / `shuffle` |
| `replay_gain` | `false` | 音量归一化（只衰减不放大） |
| `close_action` | `1` | `0` 每次询问、`1` 最小化到通知区域、`2` 直接退出 |
| `lyrics_display` | `1` | `0` 原文 / `1` 双语 / `2` 翻译 |
| `density` | `1` | 界面密度 `0` 紧凑 / `1` 标准 / `2` 宽松 |
| `show_covers` / `window_rounded` | `true` | 显示封面 / Win11 系统圆角 |
| `auto_scan` / `scan_recursive` / `scan_notify` | `true` | 启动自动扫描 / 递归子目录 / 扫描结束提示 |
| `resume_position` / `auto_next` / `remember_mode` / `remember_volume` | `true` | 断点续播 / 自动下一首 / 记住模式 / 记住音量 |
| `fade_ms` | `150` | 切歌淡入淡出毫秒（`0` 关闭，上限 2000） |
| `hotkeys` | 3 条默认绑定 | `[{ "action": 0..6, "binding": "Ctrl+Alt+Space" }]`，动作见 `src/hotkeys.rs` |
| `output_device` / `buffer_size` | `""` / `0` | 输出设备名（空 = 系统默认）/ 缓冲采样点（`0` = 设备默认） |
| `folders` / `folders_open` | `[]` / `true` | 扫描目录与侧栏文件夹折叠状态 |
| `playlists` / `playlists_open` | `[]` / `true` | 自建歌单（含 `tone` 主题色）与侧栏折叠状态；读取时最多 256 个歌单、每单 10000 首 |
| `queue` / `queue_pos` / `queue_ms` | `[]` / `0` / `0` | 播放队列与恢复位置；读取时最多 100000 项 |
| `plays` | `[]` | 播放次数统计（路径 + 次数，上限 50） |
| `recent` | `[]` | 最近播放路径（最新在前，上限 100） |
| `positions` | `[]` | 按曲目断点续播进度（路径 → 毫秒，上限 200） |
| `window` / `maximized` | `null` / `false` | 窗口位置与大小 |

曲库缓存在 `%APPDATA%\GoudanMusic\scan.bin`（魔数 `SCN6`，含拼音搜索串与文件大小）；启动时读取的缓存会直接交给扫描线程复用。封面缩略图在同目录 `thumbs/`，缓存键包含源文件大小与修改时间，写入后按容量裁剪；日志在 `logs/goudanmusic-YYYY-MM-DD.log`（保留 7 天）。删除缓存后下次启动会重扫。配置中音量、播放模式等高频设置会在 180ms 内合并落盘，退出或隐藏到托盘时同步刷新；写入失败记录错误日志并保留旧配置。

## 目录

```
src/main.rs          入口：窗口创建、事件分派、启动接线
src/platform.rs      Win32 绑定（DWM 圆角/阴影、主题读取、节流、图标）
src/window_proc.rs   主窗口与画布两个 WNDPROC
src/search_edit.rs   原生 EDIT 搜索框（顶栏 + 歌单页筛选）
src/event/           输入事件（click / press / motion / keys）
src/state/           数据模型、曲库规则、视图状态、封面归属与缓存
src/app.rs           扫描编排、播放控制、封面 want_set
src/audio/           音频引擎（Shared / conv / decoder / output）
src/audio_ring.rs    SPSC 无锁环
src/ticker.rs        事件驱动重绘节拍
src/anim.rs          动效时钟
src/layout.rs        全部几何与动态行高
src/slider.rs        滑块轨道几何与命中（音量 / 底栏进度 / 沉浸页进度）
src/theme.rs         设计令牌 / 色板 / 字号 / 封面渐变
src/config.rs        配置读写（手写 JSON）
src/flac.rs          元数据与内嵌封面偏移解析（零 UI）
src/lyrics.rs        LRC 与内嵌歌词解析（纯 std）
src/pinyin.rs        拼音首字母
src/pinyin_search.rs 搜索串生成（全拼 / 连写 / 首字母）
src/scan.rs / scan_cache.rs  扫描流程与缓存文件
src/hotkeys.rs       Win32 RegisterHotKey 与录制解析
src/log.rs           按天轮转日志
src/render/          绘制（gfx / cover / elevate）
src/ui/              命中与各面板绘制（ids / icons / widgets / 页面）
smoke.ps1            自动 UI 冒烟（设置页 / 沉浸页 / 内存与句柄）
.github/workflows/   CI 质量门禁与 Release 打包
```

## 已知限制

- **不支持 Opus / APE / WMA**（symphonia 0.5 没有对应解码器）。
- 图标来自 Windows 系统图标字体，风格与设计稿的线性图标存在差异；个别图标按语义选用了近似字形。缺图标字体的精简系统不会显示图标（不画豆腐块，也不打包第二套图标资产）。
- DPI 缩放按启动时的系统 DPI（100%–300%）统一放大逻辑布局、字体、图标与封面，并用 `RUSTPLAYER_UI_SCALE` 可强制预览；跨不同 DPI 显示器移动窗口暂不动态重排。
- 音频页「采样率」分段为当前声卡实际采样率的只读展示，不支持手动指定；输出设备与缓冲大小可切换。
- 歌词为逐行模型（双语 / 单翻译 / 单原文），不保存逐字词级时间轴以节省内存。
- 未实现 Ctrl+K 命令面板（已明确砍掉）；不还原 Hero 径向白色光晕、卡片彩色投影与 `letter-spacing`（GDI+ 无法平滑实现）。详见 `AGENTS.md` §13.11。

开发规范、分层约束、设计稿还原待办与验收清单见 [AGENTS.md](AGENTS.md)。
