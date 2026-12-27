//! 见 `state/mod.rs`：本文件只放 `impl State` 的一个职责切面。
use super::*;

/// 无专辑标签（合并进「未知专辑」）的曲目，按路径单独生成封面 key，
/// 避免多首不同歌共用第一张封面。
fn track_cover_key(path: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in b"track-cover\0".iter().chain(path.as_bytes()) {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^ 0x9E37_79B9_7F4A_7C15
}

/// 按扩展名粗判无损（FLAC / WAV；M4A 无法仅凭扩展名区分 AAC/ALAC）
fn lossless_path(path: &str) -> bool {
    matches!(std::path::Path::new(path).extension().and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("flac") | Some("wav"))
}

impl State {
    /// 某首曲目应使用的封面 key：正常专辑共享专辑 key；
    /// 多首并在一起的「未知专辑」改用单曲独立 key，无封面则返回 None。
    pub(crate) fn cover_key_for_track(&self, ti: usize) -> Option<u64> {
        let t = self.tracks.get(ti)?;
        let a = self.albums.get(t.album_idx);
        if a.is_some_and(|a| a.name == "未知专辑" && a.tracks.len() > 1) {
            return (t.cover_len > 0 && t.cover_len <= Self::COVER_BYTES_MAX)
                .then(|| track_cover_key(&t.path));
        }
        self.album_key_of_idx(t.album_idx)
    }

    fn cover_source(&self, album: u64) -> Option<&Track> {
        if let Some(ai) = self.albums.iter().position(|a| a.key == album) {
            let ti = self.cache.stats.album_covers.get(ai).copied().flatten()?;
            return self.tracks.get(ti);
        }
        // 单曲独立 key：按路径哈希找回源曲目
        self.tracks.iter().find(|t| {
            t.cover_len > 0 && t.cover_len <= Self::COVER_BYTES_MAX
                && track_cover_key(&t.path) == album
        })
    }

    /// 歌手头像来源：取该歌手任一曲目里第一张可用的内嵌封面（复用封面缓存）。
    /// 全部没有封面时返回 None，界面退回渐变 + 首字母。
    pub(crate) fn artist_cover_key(&self, ai: usize) -> Option<u64> {
        if let Some(&c) = self.cache.stats.artist_covers.get(ai) {
            return c;
        }
        self.compute_artist_cover_key(ai)
    }

    fn compute_artist_cover_key(&self, ai: usize) -> Option<u64> {
        let idxs = &self.artist_groups.get(ai)?.1;
        for &ti in idxs {
            let Some(t) = self.tracks.get(ti) else { continue };
            let has_cover = self.albums.get(t.album_idx).is_some_and(|a| {
                a.tracks.iter().any(|&x| {
                    self.tracks.get(x)
                        .is_some_and(|tr| tr.cover_len > 0 && tr.cover_len <= Self::COVER_BYTES_MAX)
                })
            });
            if has_cover {
                if let Some(k) = self.cover_key_for_track(ti) {
                    return Some(k);
                }
            }
        }
        None
    }

    /// 曲目列表行用的封面（按曲目自身封面 key 查缓存）。
    pub(crate) fn track_cover(&self, ti: usize) -> Option<&crate::render::cover::Cover> {
        let key = self.cover_key_for_track(ti)?;
        self.cache.covers.get(&key)
    }

    /// 网格页筛选：全部 / 无损 / 有封面
    pub(crate) fn album_pass(&self, ai: usize) -> bool {
        let Some(a) = self.albums.get(ai) else { return false };
        match self.grid_filter {
            1 => !a.tracks.is_empty() && a.tracks.iter()
                .any(|&ti| self.cache.stats.lossless.get(ti).copied().unwrap_or(false)),
            2 => self.cache.stats.album_covers.get(ai).is_some_and(Option::is_some),
            _ => true,
        }
    }

    pub(crate) fn artist_pass(&self, ai: usize) -> bool {
        if self.artist_groups.get(ai).is_none() { return false; }
        match self.grid_filter {
            1 => self.artist_groups[ai].1.iter()
                .any(|&ti| self.cache.stats.lossless.get(ti).copied().unwrap_or(false)),
            2 => self.cache.stats.artist_has_cover.get(ai).copied().unwrap_or(false),
            _ => true,
        }
    }

    pub(crate) fn visible_album_order(&self) -> &[usize] {
        &self.cache.visible_albums
    }

    pub(crate) fn visible_artist_order(&self) -> &[usize] {
        &self.cache.visible_artists
    }

    /// 播放记录变化只更新排行/最近，不重算歌手封面与专辑索引。
    pub(crate) fn refresh_play_stats(&mut self) {
        let mut titles: HashMap<&str, &str> = HashMap::new();
        for i in 0..self.tracks.len() {
            if self.is_alive(i) {
                let t = &self.tracks[i];
                titles.insert(t.path.as_str(), t.title.as_str());
            }
        }
        let mut plays: Vec<(&str, u32)> = self.cfg.plays.iter()
            .filter_map(|p| titles.get(p.path.as_str()).map(|title| (*title, p.count)))
            .collect();
        let played = plays.len();
        let total_plays = plays.iter().map(|p| p.1).sum();
        plays.sort_by_key(|p| std::cmp::Reverse(p.1));
        let top = plays.into_iter().take(5).map(|(t, c)| (t.to_string(), c)).collect();
        let recent = self.cfg.recent.iter().take(5)
            .map(|p| titles.get(p.as_str()).map(|t| (*t).to_string()).unwrap_or_default())
            .filter(|t| !t.is_empty()).collect();
        self.cache.stats.played = played;
        self.cache.stats.total_plays = total_plays;
        self.cache.stats.top = top;
        self.cache.stats.recent = recent;
    }

    /// 曲库/播放计数变化的唯一统计重建入口。
    pub(crate) fn rebuild_library_stats(&mut self) {
        let mut titles: HashMap<&str, &str> = HashMap::new();
        let mut folder_bytes: HashMap<String, u64> = HashMap::new();
        let mut total_secs = 0u32;
        for i in 0..self.tracks.len() {
            if !self.is_alive(i) { continue; }
            let t = &self.tracks[i];
            total_secs = total_secs.saturating_add(t.duration);
            titles.insert(t.path.as_str(), t.title.as_str());
            if let Some(dir) = std::path::Path::new(&t.path).parent() {
                *folder_bytes.entry(dir.to_string_lossy().to_string()).or_insert(0) += t.size;
            }
        }
        let mut plays: Vec<(&str, &str, u32)> = self.cfg.plays.iter()
            .filter_map(|p| titles.get(p.path.as_str()).map(|title| (p.path.as_str(), *title, p.count)))
            .collect();
        let played = plays.len();
        let total_plays = plays.iter().map(|p| p.2).sum();
        plays.sort_by_key(|p| std::cmp::Reverse(p.2));
        let top = plays.into_iter().take(5).map(|(_, title, count)| (title.to_string(), count)).collect();
        let recent = self.cfg.recent.iter().take(5)
            .map(|p| titles.get(p.as_str()).map(|t| (*t).to_string()).unwrap_or_default())
            .filter(|t| !t.is_empty())
            .collect();
        let mut artist_secs = Vec::with_capacity(self.artist_groups.len());
        let mut artist_covers = Vec::with_capacity(self.artist_groups.len());
        let mut artist_has_cover = Vec::with_capacity(self.artist_groups.len());
        for (ai, (_, idxs)) in self.artist_groups.iter().enumerate() {
            artist_secs.push(idxs.iter().filter_map(|&ti| self.tracks.get(ti))
                .map(|t| t.duration).sum());
            artist_covers.push(self.compute_artist_cover_key(ai));
            artist_has_cover.push(idxs.iter().filter_map(|&ti| self.tracks.get(ti))
                .any(|t| t.cover_len > 0));
        }
        let lossless: Vec<bool> = (0..self.tracks.len())
            .map(|i| self.is_alive(i) && lossless_path(&self.tracks[i].path)).collect();
        let album_covers: Vec<Option<usize>> = self.albums.iter().map(|a| {
            a.tracks.iter().copied().find(|&ti| self.tracks.get(ti)
                .is_some_and(|t| t.cover_len > 0 && t.cover_len <= Self::COVER_BYTES_MAX))
        }).collect();
        let queue_rest_secs = self.queue.iter().skip(1)
            .filter_map(|&ti| self.tracks.get(ti)).map(|t| t.duration).sum();
        self.cache.stats = LibraryStats {
            total_secs, played, total_plays, top, recent, folder_bytes,
            artist_secs, artist_covers, artist_has_cover, lossless, album_covers,
            queue_rest_secs,
        };
    }

    /// 网格筛选的唯一重建入口。调用方必须在专辑顺序、歌手分组或筛选条件
    /// 发生变化后调用；绘制、命中和封面需求只读结果，不再自行过滤。
    pub(crate) fn rebuild_grid_filter(&mut self) {
        let albums: Vec<usize> = self.album_order.iter().copied()
            .filter(|&ai| self.album_pass(ai)).collect();
        let artists: Vec<usize> = (0..self.artist_groups.len())
            .filter(|&ai| self.artist_pass(ai)).collect();
        self.cache.visible_albums = albums;
        self.cache.visible_artists = artists;
    }

    /// 收解码结果、按 want 释放、按缺口派活——封面内存唯一的创建/释放入口。
    pub(crate) fn sync_covers(&mut self, rx: &Receiver<CoverDone>, tx: &Sender<CoverJob>) {
        loop {
            match rx.try_recv() {
                Ok(done) => {
                    self.cache.pending.remove(&(done.album, done.px));
                    if done.skipped || done.gen != self.cache.cover_gen { continue; }
                    if done.pix.is_empty() {
                        // 记一笔，坏文件不要每帧重试；滚出视野后会自动清掉、再回来可重试
                        self.cache.failed.insert((done.album, done.px));
                        continue;
                    }
                    if !self.cache.want.contains(&done.album) { continue; }
                    if let Some(c) = unsafe { Cover::new(done.pix, self.cache.seq, done.px) } {
                        self.cache.seq += 1;
                        // 同 key 的新图替换旧图时必须先释放原生位图，否则旧图泄漏。
                        if let Some(mut old) = self.cache.covers.insert(done.album, c) {
                            unsafe { old.dispose(); }
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // 工作线程已经退出：放弃在途项，避免 ticker 永远等待。
                    self.cache.pending.clear();
                    break;
                }
            }
        }

        // 1) 主角封面：want 之外立刻释放；不再需要的失败记录也清掉（滚回来自动重试）
        let stale: Vec<u64> = self.cache.covers.keys().copied()
            .filter(|k| !self.cache.want.contains(k)).collect();
        for k in stale {
            if let Some(mut c) = self.cache.covers.remove(&k) { unsafe { c.dispose(); } }
        }
        self.cache.failed.retain(|(k, _)| self.cache.want.contains(k));
        // 2) 派活：只派主角封面
        let mut hero_busy = self.cache.pending.len();
        for i in 0..self.cache.want.len() {
            if hero_busy >= Self::COVER_PENDING_MAX { break; }
            let ai = self.cache.want[i];
            if self.cache.covers.contains_key(&ai)
                || self.cache.pending.contains(&(ai, crate::render::gfx::COVER_PX))
                || self.cache.failed.contains(&(ai, crate::render::gfx::COVER_PX)) { continue; }
            let Some((path, offset, len)) = self.cover_source(ai)
                .map(|t| (t.path.clone(), t.cover_offset, t.cover_len)) else { continue; };
            let job = CoverJob {
                album: ai, path, offset, len, gen: self.cache.cover_gen,
                px: crate::render::gfx::COVER_PX,
            };
            if tx.send(job).is_ok() {
                self.cache.pending.insert((ai, crate::render::gfx::COVER_PX));
                hero_busy += 1;
            }
        }
    }

    /// 重扫后把磁盘上已经不存在的文件标记为删除。
    ///
    /// **不移动任何下标**：只把 `alive[i]` 置 false 并清空重字段。其余引用
    /// （`current` / `queue` / `sel` / `ctx` …）只需摘掉死亡项，
    /// 因此永远不会指到别的歌。真正回收发生在 `reload_library` 与下次启动。
    ///
    /// 返回 `true` = 当前播放的曲目被删掉了，调用方负责停掉音频。
    /// 派生表（`order` / `rows` / `albums` / `artists` / `folders` / `az` /
    /// `search_hits` / `album_order`）不在这里重建：调用方随后走
    /// `rebuild_albums` + `refresh_order`。
    pub(crate) fn compact_covers(&mut self) {
        // 隐藏 / 最小化：只留当前曲目的封面（底栏与恢复时要用）。
        let keep = self.current.and_then(|ti| self.cover_key_for_track(ti));
        let stale: Vec<u64> = self.cache.covers.keys().copied()
            .filter(|k| Some(*k) != keep).collect();
        for k in stale {
            if let Some(mut c) = self.cache.covers.remove(&k) { unsafe { c.dispose(); } }
        }
        self.cache.pending.clear();
    }

    pub(crate) fn dispose_all(&mut self) {
        for (_, mut c) in self.cache.covers.drain() { unsafe { c.dispose(); } }
        self.cache.pending.clear();
    }
}
