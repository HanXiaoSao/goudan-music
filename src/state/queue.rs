//! 见 `state/mod.rs`：本文件只放 `impl State` 的一个职责切面。
use super::*;

impl State {
    fn refresh_queue_rest_secs(&mut self) {
        self.cache.queue_rev = self.cache.queue_rev.wrapping_add(1);
        self.cache.stats.queue_rest_secs = self.queue.iter().skip(1)
            .filter_map(|&ti| self.tracks.get(ti)).map(|t| t.duration).sum();
    }

    pub(crate) fn queue_source(&self) -> Vec<usize> {
        self.visible_tracks()
    }

    /// 播放队列唯一数据源：只有用户显式加入的歌。
    /// 返回切片，避免每次绘制 / 命中都 clone 一遍队列。
    pub(crate) fn queue_display(&self) -> &[usize] {
        &self.queue
    }

    pub(crate) fn queue_view(&self) -> Vec<usize> {
        if !self.queue.is_empty() {
            return self.queue.clone();
        }
        self.queue_source()
    }

    /// 把队列第 `from` 行搬到落点 `to`（0..=len，等于 from+1 视为原地）。
    /// `shuffle` 是队列的同一批下标，必须跟着移动，否则切歌顺序会和弹窗显示对不上。
    pub(crate) fn move_queue(&mut self, from: usize, to: usize) {
        let n = self.queue.len();
        if from >= n { return; }
        let to = to.min(n);
        if to == from || to == from + 1 { return; }
        let ins = if to > from { to - 1 } else { to };
        let item = self.queue.remove(from);
        self.queue.insert(ins, item);
        if self.shuffle.len() == n {
            let it = self.shuffle.remove(from);
            self.shuffle.insert(ins, it);
        } else {
            self.sync_shuffle_order();
        }
        // 行号全变了，旧的"单击选中"没有意义
        self.queue_selected = None;
        self.refresh_queue_rest_secs();
    }

    /// 队列是唯一真相，`shuffle` 只是它的一个排列。任何增删改之后都从这里
    /// 把仍存在的项按原相对顺序保留下来，再补上新增项；不重新洗牌，避免
    /// 删一首歌就改变接下来整段播放顺序。
    fn sync_shuffle_order(&mut self) {
        sync_shuffle_order_pure(&self.queue, &mut self.shuffle, self.current, &mut self.shuffle_pos);
    }

    // ---- 多选 ---------------------------------------------------------

    /// 当前页可见的曲目顺序（搜索结果页用搜索结果，其余用行表）。
    pub(crate) fn insert_next(&mut self, ti: usize) {
        if self.queue.is_empty() {
            self.queue = vec![ti];
            self.shuffle.clear();
            self.shuffle_pos = 0;
            self.cache.queue_rev = self.cache.queue_rev.wrapping_add(1);
            return;
        }
        if self.queue.len() < 2 && self.queue[0] == ti {
            return;
        }
        let at = self.current
            .and_then(|c| self.queue.iter().position(|&x| x == c))
            .map(|p| p + 1)
            .unwrap_or(0);
        // 已经紧挨着当前曲目就不用再插一次
        if self.queue.get(at) == Some(&ti) { return; }
        self.queue.retain(|&x| x != ti);
        let at = at.min(self.queue.len());
        self.queue.insert(at, ti);
        self.sync_shuffle_order();
        if !self.shuffle.is_empty() {
            // 随机模式下「下一首播放」也必须真的是下一首，而不是排在洗牌末尾。
            let at = self.shuffle_pos.min(self.shuffle.len().saturating_sub(1));
            if let Some(p) = self.shuffle.iter().position(|&x| x == ti) {
                let moved = self.shuffle.remove(p);
                let at = if p <= at { at } else { at + 1 };
                self.shuffle.insert(at.min(self.shuffle.len()), moved);
            }
            self.shuffle_pos = self.current
                .and_then(|cur| self.shuffle.iter().position(|&x| x == cur))
                .unwrap_or_else(|| self.shuffle_pos.min(self.shuffle.len() - 1));
        }
        self.queue_selected = None;
        self.refresh_queue_rest_secs();
    }

    /// 批量加入队列：去重、保持原顺序，最后只整理一次随机顺序。
    /// 返回实际新增数量，调用方据此决定是否刷新与保存。
    pub(crate) fn queue_append_unique(&mut self, items: &[usize]) -> usize {
        let mut seen: HashSet<usize> = self.queue.iter().copied().collect();
        let before = self.queue.len();
        for &ti in items {
            if seen.insert(ti) {
                self.queue.push(ti);
            }
        }
        let added = self.queue.len() - before;
        if added > 0 {
            self.sync_shuffle_order();
            self.refresh_queue_rest_secs();
        }
        added
    }

    pub(crate) fn queue_max_scroll(&self, l: &Layout) -> f32 {        (self.queue_display().len() as f32 * l.queue_row_h() - l.queue_list_h()).max(0.0)
    }

    /// 队列弹窗滚轮：同 wheel_grid，立即到位。
    pub(crate) fn wheel_queue(&mut self, dy: f32, max: f32) {
        self.queue_scroll = (self.queue_scroll + dy).clamp(0.0, max);
        self.queue_scroll_t = self.queue_scroll;
        self.scroll_hold = 12;
    }

    // ---- 队列持久化 ---------------------------------------------------

    /// 把当前队列与位置写进配置。`live_ms` 传界面上显示的位置（音频时钟或恢复值）。
    /// 存**路径**而不是下标：曲库重扫后下标会变，路径才稳定。
    pub(crate) fn persist_queue(&mut self, live_ms: u64) {
        // 按曲目续播：退出 / 隐藏到托盘 / 关闭时把当前曲的进度记进路径表
        if let Some(t) = self.current.and_then(|i| self.tracks.get(i)) {
            let (path, dur) = (t.path.clone(), t.duration);
            self.remember_position(&path, live_ms, dur);
        }
        self.cfg.queue = self.queue.iter()
            .filter_map(|&i| self.tracks.get(i))
            .map(|t| t.path.clone())
            .collect();
        self.cfg.queue_pos = self.current
            .and_then(|c| self.queue.iter().position(|&x| x == c))
            .unwrap_or(0);
        self.cfg.queue_ms = live_ms;
    }

    /// 从配置恢复队列与播放位置。必须在曲库扫描完成之后调用（要按路径映射回下标）。
    /// 恢复的是「停在哪里」而不是「自动开始播」——启动不该突然出声。
    pub(crate) fn restore_queue(&mut self) {
        if self.cfg.queue.is_empty() { return; }
        let q: Vec<usize> = {
            let index = self.path_index();
            self.cfg.queue.iter().filter_map(|p| index.get(p.as_str()).copied()).collect()
        };
        // 路径转成下标后立刻释放：1000 首约 100KB，不该常驻
        self.cfg.queue = Vec::new();
        let ms = if self.cfg.resume_position { self.cfg.queue_ms } else { 0 };
        self.cfg.queue_ms = 0;
        if q.is_empty() {
            self.cfg.queue_pos = 0;
            return;
        }
        self.queue = q;
        self.refresh_queue_rest_secs();
        let pos = self.cfg.queue_pos.min(self.queue.len() - 1);
        let ti = self.queue[pos];
        self.current = Some(ti);
        self.resume_ms = ms;
        self.prog_prev = None;
        self.prog_hold_until = 0;
        self.drag_slider = None;
        // 歌词也跟着恢复，否则底栏有歌名、沉浸页却是空的
        if let Some(t) = self.tracks.get(ti) {
            self.lrc = crate::lyrics::load_lrc(&t.path);
        }
    }

    /// 显示用的播放位置：音频时钟还没动（刚启动 / 恢复后未播）时回退到上次退出时的位置。
    pub(crate) fn queue_remove(&mut self, i: usize) {
        if i >= self.queue.len() { return; }
        self.queue.remove(i);
        self.sync_shuffle_order();
        // 下标会整体前移，落到已删除项上的高亮必须清掉，否则会指向别的歌
        if self.queue_selected == Some(i) || self.queue_selected == Some(self.queue.len()) {
            self.queue_selected = None;
        }
        if self.queue_drag == Some(i) { self.queue_drag = None; }
        self.refresh_queue_rest_secs();
    }

    pub(crate) fn queue_clear(&mut self) {
        self.queue.clear();
        self.shuffle.clear();
        self.shuffle_pos = 0;
        self.cache.queue_rev = self.cache.queue_rev.wrapping_add(1);
        self.cache.stats.queue_rest_secs = 0;
        self.queue_selected = None;
        self.queue_drag = None;
        self.queue_scroll = 0.0;
        self.queue_scroll_t = 0.0;
    }

    /// Reshuffle the **queue**, not the visible list: the queue is what the user
    /// asked to play, and switching views must not silently replace it (playing
    /// 32 首搜索结果, then browsing 全部歌曲, used to turn the queue into 241 首).
    /// The current track is pulled to the front so flipping the mode on never
    /// jumps somewhere unrelated.
    pub(crate) fn rebuild_shuffle(&mut self) {
        let base = if self.queue.is_empty() { self.queue_source() } else { self.queue.clone() };
        let mut v = shuffled(base);
        if v.len() > 1 {
            if let Some(cur) = self.current {
                if let Some(p) = v.iter().position(|&x| x == cur) {
                    v.swap(0, p);
                }
            }
        }
        self.queue = v.clone();
        self.shuffle = v;
        self.shuffle_pos = 0;
        self.refresh_queue_rest_secs();
    }

    /// Play-all: 用当前屏幕上的列表**整体覆盖**待播队列再从头播放。
    /// 搜索新歌手后点播放全部，旧队列必须被清掉，不能残留在后面。
    pub(crate) fn play_all(&mut self) -> Option<usize> {
        let v = self.visible_tracks();
        if v.is_empty() {
            return None;
        }
        if self.play_mode == PlayMode::Shuffle {
            let q = shuffled(v);
            self.queue = q.clone();
            self.shuffle = q;
        } else {
            self.queue = v;
            self.shuffle.clear();
        }
        self.shuffle_pos = 0;
        self.refresh_queue_rest_secs();
        self.queue.first().copied()
    }

    /// 详情页「随机播放全部」：把当前页曲目洗牌成队列、切到随机模式并返回第一首。
    pub(crate) fn shuffle_visible(&mut self) -> Option<usize> {
        let v = self.visible_tracks();
        if v.is_empty() {
            return None;
        }
        let q = shuffled(v);
        self.queue = q.clone();
        self.shuffle = q;
        self.shuffle_pos = 0;
        self.play_mode = PlayMode::Shuffle;
        self.cfg.play_mode = "shuffle".to_string();
        self.cfg.save();
        self.refresh_queue_rest_secs();
        self.queue.first().copied()
    }

    /// 直接选中某个模式：重复选中同一模式不重置队列
    pub(crate) fn set_play_mode(&mut self, mode: PlayMode) {
        if self.play_mode == mode {
            return;
        }
        self.play_mode = mode;
        match self.play_mode {
            PlayMode::Shuffle => self.rebuild_shuffle(),
            PlayMode::Single => {
                // 单曲循环只改切歌行为，队列顺序不动
                self.shuffle.clear();
                self.shuffle_pos = 0;
            }
            PlayMode::Loop => {
                // 列表循环只改切歌行为：队列是用户选的歌，不能因为切换模式被整库顶掉
                self.shuffle.clear();
                self.shuffle_pos = 0;
            }
        }
    }

    pub(crate) fn shuffle_step(&mut self, forward: bool) -> Option<usize> {
        if self.play_mode != PlayMode::Shuffle || self.shuffle.is_empty() {
            return None;
        }
        let n = self.shuffle.len();
        let pos = if forward {
            (self.shuffle_pos + 1) % n
        } else {
            (self.shuffle_pos + n - 1) % n
        };
        self.shuffle_pos = pos;
        Some(self.shuffle[pos])
    }

    /// Picking a row by hand moves the queue pointer, so the next "next" keeps
    /// walking from where the user jumped to.
    pub(crate) fn sync_shuffle_pos(&mut self, ti: usize) {
        if self.play_mode != PlayMode::Shuffle {
            return;
        }
        if let Some(pos) = self.shuffle.iter().position(|&x| x == ti) {
            self.shuffle_pos = pos;
        }
    }
}

/// 纯排列同步：保留仍存在的随机相对顺序，补入新增项，定位当前曲。
fn sync_shuffle_order_pure(queue: &[usize], shuffle: &mut Vec<usize>,
                           current: Option<usize>, pos: &mut usize) {
    if shuffle.is_empty() { return; }
    if queue.is_empty() {
        shuffle.clear();
        *pos = 0;
        return;
    }
    let mut left: HashMap<usize, usize> = HashMap::new();
    for &x in queue { *left.entry(x).or_insert(0) += 1; }
    let mut next = Vec::with_capacity(queue.len());
    for &x in shuffle.iter() {
        if let Some(n) = left.get_mut(&x) {
            if *n > 0 { next.push(x); *n -= 1; }
        }
    }
    for &x in queue {
        if let Some(n) = left.get_mut(&x) {
            if *n > 0 { next.push(x); *n -= 1; }
        }
    }
    *pos = current.and_then(|cur| next.iter().position(|&x| x == cur))
        .unwrap_or_else(|| (*pos).min(next.len() - 1));
    *shuffle = next;
}

#[cfg(test)]
mod tests {
    use super::sync_shuffle_order_pure;

    #[test]
    fn shuffle_keeps_relative_order_removes_deleted_and_appends_new() {
        let mut shuffle = vec![3, 1, 4, 2];
        let mut pos = 2;
        sync_shuffle_order_pure(&[1, 3, 4, 5], &mut shuffle, Some(4), &mut pos);
        assert_eq!(shuffle, vec![3, 1, 4, 5]);
        assert_eq!(pos, 2);
    }

    #[test]
    fn shuffle_clears_with_empty_queue_and_handles_missing_current() {
        let mut shuffle = vec![1, 2];
        let mut pos = 1;
        sync_shuffle_order_pure(&[], &mut shuffle, Some(2), &mut pos);
        assert!(shuffle.is_empty() && pos == 0);
        let mut shuffle = vec![2, 1];
        let mut pos = 9;
        sync_shuffle_order_pure(&[1, 2], &mut shuffle, Some(7), &mut pos);
        assert_eq!(pos, 1);
    }
}
