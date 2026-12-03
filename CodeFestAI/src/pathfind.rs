//! Weighted A* trên lưới phẳng, buffer tái sử dụng.
//!
//! Vì sao A* chứ không BFS: bot cần **gán chi phí** cho ô. BFS coi mọi bước bằng
//! nhau nên không né được vùng nguy hiểm, không ưu tiên ô có item. A* có cost map
//! cho phép: ô gần lửa/bẫy/địch cost cao, ô có hàng/đồng tiền cost thấp.
//!
//! Vì sao **weighted** (hệ số > 1): lưới chỉ 35×15 = 525 ô nên A* chuẩn đã nhanh,
//! nhưng hệ số 1.2–1.5 giảm số node mở rộng đáng kể mà đường đi chỉ dài hơn vài
//! phần trăm — đánh đổi đúng cho ngân sách 60 ms/tick.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

use crate::actions::Dir;
use crate::protocol::Pos;
use crate::world::{Cell, World};

/// Chi phí mặc định để bước vào một ô.
pub const BASE_COST: u16 = 10;
/// Cost of walking into a tile the agent cannot currently verify.
pub const UNKNOWN_COST: u16 = BASE_COST * 5;
/// Chi phí coi như không đi được (tường, kệ, ô sắp bị bo).
pub const IMPASSABLE: u16 = u16::MAX;

/// Bảng chi phí theo ô, tái sử dụng giữa các tick.
pub struct CostMap {
    cost: Vec<u16>,
    width: usize,
    height: usize,
}

impl Default for CostMap {
    fn default() -> Self {
        Self::new()
    }
}

impl CostMap {
    pub fn new() -> Self {
        Self {
            cost: Vec::new(),
            width: 0,
            height: 0,
        }
    }

    /// Nạp lại từ `world`: ô không đi được = `IMPASSABLE`, còn lại `BASE_COST`.
    pub fn reset(&mut self, world: &World) {
        self.width = world.width as usize;
        self.height = world.height as usize;
        let n = self.width * self.height;
        if self.cost.len() < n {
            self.cost.resize(n, BASE_COST);
        }
        for y in 0..self.height {
            for x in 0..self.width {
                let p = Pos::new(x as i32, y as i32);
                let i = y * self.width + x;
                self.cost[i] = if world.walkable(p) {
                    if world.cell(p) == Cell::Unknown || world.is_unseen(p) {
                        UNKNOWN_COST
                    } else {
                        BASE_COST
                    }
                } else {
                    IMPASSABLE
                };
            }
        }
    }

    #[inline]
    fn idx(&self, p: Pos) -> Option<usize> {
        if p.x < 0 || p.y < 0 || (p.x as usize) >= self.width || (p.y as usize) >= self.height {
            return None;
        }
        Some(p.y as usize * self.width + p.x as usize)
    }

    /// Cộng thêm chi phí (bão hoà, không tràn).
    pub fn add(&mut self, p: Pos, extra: u16) {
        if let Some(i) = self.idx(p)
            && self.cost[i] != IMPASSABLE
        {
            self.cost[i] = self.cost[i].saturating_add(extra);
        }
    }

    /// Đặt chi phí tuyệt đối.
    pub fn set(&mut self, p: Pos, v: u16) {
        if let Some(i) = self.idx(p) {
            self.cost[i] = v;
        }
    }

    /// Đánh dấu không đi được.
    pub fn block(&mut self, p: Pos) {
        self.set(p, IMPASSABLE);
    }

    /// Giảm chi phí (ô có lợi: hàng, đồng tiền).
    pub fn discount(&mut self, p: Pos, amount: u16) {
        if let Some(i) = self.idx(p)
            && self.cost[i] != IMPASSABLE
        {
            self.cost[i] = self.cost[i].saturating_sub(amount).max(1);
        }
    }

    #[inline]
    pub fn at(&self, p: Pos) -> u16 {
        match self.idx(p) {
            Some(i) => self.cost[i],
            None => IMPASSABLE,
        }
    }
}

/// Kết quả tìm đường.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Path {
    /// Hướng bước đầu tiên.
    pub first: Dir,
    /// Tổng chi phí đường đi.
    pub cost: u32,
    /// Số bước.
    pub steps: u32,
}

/// Weighted A*, buffer tái sử dụng.
pub struct AStar {
    /// `g` score tốt nhất tới mỗi ô.
    g: Vec<u32>,
    /// Ô trước đó, `-1` = chưa thăm.
    prev: Vec<i32>,
    /// Hướng đã đi vào ô này (chỉ số vào `Dir::all()`).
    prev_dir: Vec<u8>,
    /// Đánh dấu ô đã nằm trong open set.
    open_flag: Vec<bool>,
    /// Open set dạng deque đơn giản — lưới 525 ô nên đủ nhanh.
    open: VecDeque<u32>,
    width: usize,
    height: usize,
    /// Hệ số heuristic (1.0 = A* chuẩn, >1 = tham lam hơn, nhanh hơn).
    weight: f32,
}

impl Default for AStar {
    fn default() -> Self {
        Self::new(1.25)
    }
}

impl AStar {
    pub fn new(weight: f32) -> Self {
        Self {
            g: Vec::new(),
            prev: Vec::new(),
            prev_dir: Vec::new(),
            open_flag: Vec::new(),
            open: VecDeque::new(),
            width: 0,
            height: 0,
            weight,
        }
    }

    fn ensure(&mut self, n: usize) {
        if self.g.len() < n {
            self.g.resize(n, u32::MAX);
            self.prev.resize(n, -1);
            self.prev_dir.resize(n, 0);
            self.open_flag.resize(n, false);
        }
    }

    fn reset(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        let n = width * height;
        self.ensure(n);
        self.g[..n].fill(u32::MAX);
        self.prev[..n].fill(-1);
        self.prev_dir[..n].fill(0);
        self.open_flag[..n].fill(false);
        self.open.clear();
    }

    #[inline]
    fn idx(&self, p: Pos) -> Option<usize> {
        if p.x < 0 || p.y < 0 || (p.x as usize) >= self.width || (p.y as usize) >= self.height {
            return None;
        }
        Some(p.y as usize * self.width + p.x as usize)
    }

    #[inline]
    fn heuristic(&self, a: Pos, b: Pos) -> u32 {
        // Manhattan × BASE_COST, phóng theo hệ số weight.
        let d = (a.x - b.x).unsigned_abs() + (a.y - b.y).unsigned_abs();
        (d as f32 * BASE_COST as f32 * self.weight) as u32
    }

    /// Tìm đường từ `from` tới `goal` trên `costs`.
    ///
    /// `extra_block` cho phép chặn thêm ô theo ngữ cảnh (ví dụ ô đang có người).
    pub fn find(
        &mut self,
        costs: &CostMap,
        from: Pos,
        goal: Pos,
        extra_block: &dyn Fn(Pos) -> bool,
    ) -> Option<Path> {
        if from == goal {
            return None;
        }

        // QUAN TRỌNG: `reset` phải chạy TRƯỚC `idx()`, vì `idx` dùng
        // `self.width`/`self.height` do `reset` gán. Gọi ngược thứ tự thì lần
        // đầu tiên (width=0) `idx` trả None và A* luôn thất bại.
        self.reset(costs.width.max(1), costs.height.max(1));

        let start = self.idx(from)?;
        let goal_i = self.idx(goal)?;
        if costs.at(goal) == IMPASSABLE {
            return None;
        }

        self.g[start] = 0;
        self.prev[start] = start as i32;
        self.open.push_back(start as u32);
        self.open_flag[start] = true;

        let mut found = false;
        // Giới hạn vòng lặp: lưới 525 ô, chặn ở 4× để không bao giờ treo.
        let max_iter = (self.width * self.height * 4).max(64);
        let mut iter = 0;

        while let Some(ci) = self.open.pop_front() {
            iter += 1;
            if iter > max_iter {
                break;
            }
            let ci = ci as usize;
            self.open_flag[ci] = false;
            if ci == goal_i {
                found = true;
                break;
            }

            let cur = Pos::new((ci % self.width) as i32, (ci / self.width) as i32);
            let base_g = self.g[ci];

            for (bit, next) in Dir::all().into_iter().enumerate() {
                let next = {
                    let (dx, dy) = next.delta();
                    Pos::new(cur.x + dx, cur.y + dy)
                };
                let Some(ni) = self.idx(next) else { continue };
                let step = costs.cost[ni];
                // Ô đích được miễn `extra_block`: đích có thể đang có người
                // (Thu ngân đứng ở spot) nhưng vẫn là đích hợp lệ.
                if step == IMPASSABLE || (ni != goal_i && extra_block(next)) {
                    continue;
                }

                let ng = base_g + step as u32;
                if ng >= self.g[ni] {
                    continue;
                }
                self.g[ni] = ng;
                self.prev[ni] = ci as i32;
                self.prev_dir[ni] = bit as u8;

                if !self.open_flag[ni] {
                    self.open_flag[ni] = true;
                    // Chèn theo f-score để mở rộng node tốt trước.
                    let f_new = ng + self.heuristic(next, goal);
                    let pos = self
                        .open
                        .iter()
                        .position(|&q| {
                            let q = q as usize;
                            let qp = Pos::new((q % self.width) as i32, (q / self.width) as i32);
                            self.g[q] + self.heuristic(qp, goal) > f_new
                        })
                        .unwrap_or(self.open.len());
                    self.open.insert(pos, ni as u32);
                }
            }
        }

        if !found {
            return None;
        }

        let cost = self.g[goal_i];
        // Truy ngược về ô ngay sau gốc.
        let mut cur = goal_i;
        let mut steps = 0u32;
        while self.prev[cur] >= 0 && self.prev[cur] as usize != start {
            cur = self.prev[cur] as usize;
            steps += 1;
        }
        steps += 1;
        let first = Dir::from_byte(self.prev_dir[cur]);
        Some(Path { first, cost, steps })
    }

    /// Chi phí đường đi tới `goal` mà không cần hướng.
    pub fn cost_to(&mut self, costs: &CostMap, from: Pos, goal: Pos) -> Option<u32> {
        self.find(costs, from, goal, &|_| false).map(|p| p.cost)
    }
}

/// Dijkstra toàn lưới: **một lượt** tính chi phí và hướng bước đầu tới *mọi* ô.
///
/// Vòng đơn hàng cần so sánh nhiều đích (mọi kệ cần lấy, 2 ô giao hàng...).
/// Chạy A* cho từng đích tốn hàng chục lượt/tick; flood chỉ tốn một lượt
/// (~525 ô) rồi tra `dist`/`first_step` O(1).
pub struct Flood {
    dist: Vec<u32>,
    /// Hướng bước đầu tiên từ gốc tới ô này (chỉ số `Dir::from_byte`).
    first: Vec<u8>,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
    width: usize,
    height: usize,
    start: usize,
}

impl Default for Flood {
    fn default() -> Self {
        Self::new()
    }
}

impl Flood {
    pub fn new() -> Self {
        Self {
            dist: Vec::new(),
            first: Vec::new(),
            heap: BinaryHeap::new(),
            width: 0,
            height: 0,
            start: usize::MAX,
        }
    }

    #[inline]
    fn idx(&self, p: Pos) -> Option<usize> {
        if p.x < 0 || p.y < 0 || (p.x as usize) >= self.width || (p.y as usize) >= self.height {
            return None;
        }
        Some(p.y as usize * self.width + p.x as usize)
    }

    /// Tính chi phí từ `from` tới mọi ô. `blocked(p)` chặn thêm ô theo ngữ cảnh
    /// (người đang đứng, vùng cấm theo vai). Ô gốc không bị kiểm tra.
    pub fn run(&mut self, costs: &CostMap, from: Pos, blocked: &dyn Fn(Pos) -> bool) {
        self.width = costs.width;
        self.height = costs.height;
        let n = self.width * self.height;
        if self.dist.len() < n {
            self.dist.resize(n, u32::MAX);
            self.first.resize(n, 4);
        }
        self.dist[..n].fill(u32::MAX);
        self.heap.clear();

        let Some(start) = self.idx(from) else {
            self.start = usize::MAX;
            return;
        };
        self.start = start;
        self.dist[start] = 0;
        self.heap.push(Reverse((0, start as u32)));

        while let Some(Reverse((d, ci))) = self.heap.pop() {
            let ci = ci as usize;
            if d > self.dist[ci] {
                continue;
            }
            let cur = Pos::new((ci % self.width) as i32, (ci / self.width) as i32);
            for (bit, dir) in Dir::all().into_iter().enumerate() {
                let (dx, dy) = dir.delta();
                let next = Pos::new(cur.x + dx, cur.y + dy);
                let Some(ni) = self.idx(next) else { continue };
                let step = costs.cost[ni];
                if step == IMPASSABLE || blocked(next) {
                    continue;
                }
                let nd = d + step as u32;
                if nd < self.dist[ni] {
                    self.dist[ni] = nd;
                    self.first[ni] = if ci == start {
                        bit as u8
                    } else {
                        self.first[ci]
                    };
                    self.heap.push(Reverse((nd, ni as u32)));
                }
            }
        }
    }

    /// Chi phí tới `p`, `None` nếu không tới được (hoặc `p` là ô gốc → `Some(0)`).
    #[inline]
    pub fn dist(&self, p: Pos) -> Option<u32> {
        let i = self.idx(p)?;
        match self.dist[i] {
            u32::MAX => None,
            d => Some(d),
        }
    }

    /// Hướng bước đầu tiên tới `p`; `None` nếu đã ở đó hoặc không tới được.
    #[inline]
    pub fn first_step(&self, p: Pos) -> Option<Dir> {
        let i = self.idx(p)?;
        if i == self.start || self.dist[i] == u32::MAX {
            return None;
        }
        Some(Dir::from_byte(self.first[i]))
    }
}
