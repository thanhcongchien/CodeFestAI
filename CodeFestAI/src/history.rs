//! Layer 2b — Bộ nhớ ngắn hạn.
//!
//! Giữ **vòng lịch sử N tick gần nhất** (mặc định 4) để suy ra:
//! - Hướng và tốc độ di chuyển của đối thủ (dự đoán ô kế tiếp).
//! - Đối thủ đang đứng chững (có thể sắp đặt bẫy / thao tác lấy hàng).
//! - Ô nào vừa thay đổi trạng thái (hàng vừa bị lấy, thùng vừa rơi).
//!
//! Tất cả buffer được cấp phát một lần và tái sử dụng theo vòng.

use crate::protocol::{Pos, State};

/// Số tick lịch sử giữ lại.
pub const HISTORY: usize = 4;

/// Một mẫu vị trí của một nhân vật đối thủ.
#[derive(Clone, Copy, Debug, Default)]
pub struct Track {
    pub pos: Pos,
    pub seen: bool,
}

/// Dấu vết một đối thủ qua các tick.
#[derive(Clone, Debug, Default)]
pub struct EnemyTrack {
    /// Vị trí qua các tick, cũ nhất → mới nhất.
    pub samples: [Track; HISTORY],
    /// Số tick đứng yên liên tiếp.
    pub still_ticks: u8,
    /// Hướng ước lượng: (dx, dy).
    pub heading: (i32, i32),
    pub role: u8,
}

/// Bộ nhớ ngắn hạn tái sử dụng.
pub struct History {
    ticks: Vec<u32>,
    enemies: Vec<EnemyTrack>,
    cursor: usize,
    filled: bool,
    last_tick: u32,
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

impl History {
    pub fn new() -> Self {
        Self {
            ticks: Vec::new(),
            enemies: Vec::new(),
            cursor: 0,
            filled: false,
            last_tick: u32::MAX,
        }
    }

    pub fn reset(&mut self) {
        self.ticks.clear();
        for e in self.enemies.iter_mut() {
            *e = EnemyTrack::default();
        }
        self.cursor = 0;
        self.filled = false;
        self.last_tick = u32::MAX;
    }

    /// Ghi một mẫu. Gọi mỗi tick mới (không gọi lại cùng tick).
    pub fn record(&mut self, state: &State) {
        if state.tick == self.last_tick {
            return;
        }
        self.last_tick = state.tick;

        // Slot sẽ ghi, và slot của mẫu GẦN NHẤT (một tick trước).
        // So sánh phải dùng mẫu gần nhất, không phải mẫu sắp bị ghi đè —
        // nếu dùng nhầm thì `still_ticks` chỉ tăng mỗi HISTORY tick.
        let slot = self.cursor;
        let prev_slot = (self.cursor + HISTORY - 1) % HISTORY;
        self.cursor = (self.cursor + 1) % HISTORY;
        if self.cursor == 0 {
            self.filled = true;
        }

        // Đồng bộ số đối thủ.
        let enemy_count = state.units.iter().filter(|u| u.team != state.you).count();
        while self.enemies.len() < enemy_count {
            self.enemies.push(EnemyTrack::default());
        }

        for (idx, u) in state
            .units
            .iter()
            .filter(|u| u.team != state.you)
            .enumerate()
        {
            let e = &mut self.enemies[idx];
            let prev_pos = e.samples[prev_slot].pos;
            let prev_seen = e.samples[prev_slot].seen;

            e.samples[slot] = Track {
                pos: u.pos(),
                seen: true,
            };
            e.role = match u.role.as_str() {
                "manager" => 0,
                "staff" => 1,
                _ => 2,
            };

            if prev_seen && prev_pos == u.pos() {
                e.still_ticks = e.still_ticks.saturating_add(1);
                e.heading = (0, 0);
            } else if prev_seen {
                e.still_ticks = 0;
                e.heading = (u.x - prev_pos.x, u.y - prev_pos.y);
            }
        }
    }

    /// Dự đoán ô kế tiếp của từng đối thủ (vị trí hiện tại + heading).
    pub fn predicted_next(&self) -> impl Iterator<Item = Pos> + '_ {
        self.enemies
            .iter()
            .filter(|e| e.heading != (0, 0))
            .map(|e| {
                let last = self.latest_of(e);
                Pos::new(last.x + e.heading.0, last.y + e.heading.1)
            })
    }

    fn latest_of(&self, e: &EnemyTrack) -> Pos {
        let idx = if self.cursor == 0 {
            HISTORY - 1
        } else {
            self.cursor - 1
        };
        e.samples[idx].pos
    }

    /// Đối thủ đứng yên ≥ `ticks` tick — có thể sắp đặt bẫy hoặc đang lấy hàng.
    pub fn stationary_enemies(&self, ticks: u8) -> impl Iterator<Item = Pos> + '_ {
        self.enemies
            .iter()
            .filter(move |e| e.still_ticks >= ticks)
            .map(|e| self.latest_of(e))
    }

    /// Đủ mẫu để tin cậy chưa (ít nhất 2 tick).
    pub fn ready(&self) -> bool {
        self.filled || self.cursor >= 2
    }

    /// Số đối thủ đang theo dõi.
    pub fn enemy_count(&self) -> usize {
        self.enemies.len()
    }
}
