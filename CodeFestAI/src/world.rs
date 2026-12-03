//! Tầng 1 — Nhận thức: chuẩn hoá `state` thành lưới phẳng truy vấn nhanh.
//!
//! Nguyên tắc hiệu năng (bot thi đấu, 100 ms/tick):
//! - Lưới **1D** `Vec<u8>` theo chỉ số `y * width + x` — cache-friendly, không
//!   cấp phát `Vec<Vec<_>>` lồng nhau mỗi tick.
//! - `World` **tái sử dụng buffer** qua `rebuild()`: mỗi tick chỉ ghi đè vào các
//!   `Vec` đã cấp phát sẵn, không tạo collection mới.
//! - Không `HashMap<String, _>` cho hàng hoá: dùng chỉ số loại hàng (`usize`).

use crate::actions::Dir;
use crate::protocol::{Pos, State};

/// Ô trên bản đồ, theo góc nhìn của bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Cell {
    /// Đi được, không có gì đặc biệt.
    Free = 0,
    /// Kệ hàng `S` — chặn đường.
    Shelf = 1,
    /// Quầy thu ngân `C`.
    Counter = 2,
    /// Tường hoặc vùng đã bo `#`.
    Blocked = 3,
    /// Thùng carton `x` — chặn đường nhưng Bảo vệ nhấc được.
    Box = 4,
    /// Kho `K` — chỉ Bảo vệ đang bê thùng vào được.
    Kho = 5,
    /// Thang máy hộp `E`.
    Elevator = 6,
    /// Chưa nhìn thấy (lúc cúp điện) `?`.
    Unknown = 7,
}

impl Cell {
    fn from_byte(b: u8) -> Self {
        match b {
            0 => Cell::Free,
            1 => Cell::Shelf,
            2 => Cell::Counter,
            3 => Cell::Blocked,
            4 => Cell::Box,
            5 => Cell::Kho,
            6 => Cell::Elevator,
            _ => Cell::Unknown,
        }
    }

    fn from_char(ch: char) -> Self {
        match ch {
            '.' => Cell::Free,
            'S' => Cell::Shelf,
            'C' => Cell::Counter,
            'x' => Cell::Box,
            'K' => Cell::Kho,
            'E' => Cell::Elevator,
            '?' => Cell::Unknown,
            _ => Cell::Blocked,
        }
    }

    /// Ô mà nhân vật có thể bước vào.
    ///
    /// `Elevator` (ô `E`) **không** được tính: bước vào là bị dịch sang hộp
    /// đối diện, làm bot "teleport" nửa bản đồ và mất mục tiêu. Chỉ dùng khi
    /// có chiến thuật rõ ràng; hiện tại coi như vật cản.
    pub fn walkable(self) -> bool {
        matches!(self, Cell::Free | Cell::Unknown | Cell::Kho | Cell::Box)
    }
}

/// Lưới nhận thức của một tick, **tái sử dụng** giữa các tick.
#[derive(Default)]
pub struct World {
    pub width: i32,
    pub height: i32,

    /// Lưới phẳng `y * width + x`, mỗi ô 1 byte.
    cells: Vec<u8>,
    /// `true` ở ô nguy hiểm ngay lập tức: rò rỉ điện, lửa siêu bẫy, lưới điện.
    danger: Vec<bool>,
    /// Ô sắp bị bo trong 5 giây tới (`zone.warn`).
    closing: Vec<bool>,
    /// `true` ở ô có người đứng (cả 2 đội).
    occupied: Vec<bool>,

    /// Vị trí món hàng theo chỉ số loại (khớp chỉ số với `products`).
    goods: Vec<Vec<Pos>>,
    /// Kệ cà chua đang có hàng.
    pub egg_shelves: Vec<Pos>,
    /// Bãi xe đẩy.
    pub cart_depots: Vec<Pos>,
    /// Ô đang FLASH SALE (nên né — bán rẻ hơn).
    pub sale: Vec<Pos>,
    /// Kệ đang có người lấy (`busy`).
    pub busy_shelves: Vec<Pos>,
    /// Bẫy của đội mình đã có hiệu lực.
    pub own_traps: Vec<Pos>,

    pub own_units: Vec<Pos>,
    pub enemy_units: Vec<Pos>,
    pub thieves: Vec<Pos>,
    pub robots: Vec<Pos>,

    /// Tên loại hàng tick này, khớp chỉ số với `goods`.
    pub products: Vec<String>,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    fn idx(&self, p: Pos) -> Option<usize> {
        if p.x < 0 || p.y < 0 || p.x >= self.width || p.y >= self.height {
            return None;
        }
        Some(p.y as usize * self.width as usize + p.x as usize)
    }

    pub fn cell(&self, p: Pos) -> Cell {
        match self.idx(p) {
            Some(i) => Cell::from_byte(self.cells[i]),
            None => Cell::Blocked,
        }
    }

    /// Ô đi được, không tính người đang đứng.
    pub fn walkable(&self, p: Pos) -> bool {
        self.cell(p).walkable()
    }

    /// Đi được và không có ai đang đứng (mỗi ô chỉ 1 người).
    pub fn free_for(&self, p: Pos) -> bool {
        match self.idx(p) {
            Some(i) => self.cells[i] != Cell::Blocked as u8 && !self.occupied[i],
            None => false,
        }
    }

    /// An toàn để đứng: đi được, không nguy hiểm, không sắp bị bo.
    pub fn safe(&self, p: Pos) -> bool {
        match self.idx(p) {
            Some(i) => self.cells[i] != Cell::Blocked as u8 && !self.danger[i] && !self.closing[i],
            None => false,
        }
    }

    #[inline]
    pub fn is_danger(&self, p: Pos) -> bool {
        self.idx(p).map(|i| self.danger[i]).unwrap_or(false)
    }

    #[inline]
    pub fn is_closing(&self, p: Pos) -> bool {
        self.idx(p).map(|i| self.closing[i]).unwrap_or(false)
    }

    fn area(&self) -> usize {
        (self.width * self.height) as usize
    }

    /// Số ô nguy hiểm đang bật — dùng cho scoring.
    pub fn danger_count(&self) -> usize {
        self.danger[..self.area()].iter().filter(|d| **d).count()
    }

    /// Số ô sắp bị bo — dùng cho scoring.
    pub fn closing_count(&self) -> usize {
        self.closing[..self.area()].iter().filter(|d| **d).count()
    }

    /// Cấp đủ chỗ cho lưới hiện tại, **không** cấp phát lại nếu đã đủ lớn.
    fn ensure_capacity(&mut self, width: i32, height: i32) {
        let n = (width * height) as usize;
        if self.cells.len() < n {
            self.cells.resize(n, Cell::Blocked as u8);
            self.danger.resize(n, false);
            self.closing.resize(n, false);
            self.occupied.resize(n, false);
        }
    }

    /// Dựng lại toàn bộ lớp dữ liệu từ `state`, ghi đè buffer cũ.
    pub fn rebuild(&mut self, state: &State) {
        let width = state.width as i32;
        let height = state.height as i32;
        self.width = width;
        self.height = height;
        self.ensure_capacity(width, height);

        let w = width as usize;
        let h = height as usize;
        let n = w * h;

        // --- Lưới ô ---------------------------------------------------------
        for y in 0..h {
            let row = state.map.get(y).map(|s| s.as_bytes()).unwrap_or(&[]);
            let base = y * w;
            for x in 0..w {
                let ch = row.get(x).map(|b| *b as char).unwrap_or('#');
                self.cells[base + x] = Cell::from_char(ch) as u8;
            }
        }

        // --- Nguy hiểm / đóng / có người -------------------------------------
        self.danger[..n].fill(false);
        self.closing[..n].fill(false);
        self.occupied[..n].fill(false);

        let slot = |p: Pos| -> Option<usize> {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < w && (p.y as usize) < h {
                Some(p.y as usize * w + p.x as usize)
            } else {
                None
            }
        };

        for leak in &state.leaks {
            for c in &leak.cells {
                if let Some(i) = slot(*c) {
                    self.danger[i] = true;
                }
            }
        }
        for fire in &state.fires {
            for c in &fire.cells {
                if let Some(i) = slot(*c) {
                    self.danger[i] = true;
                }
            }
        }
        for zap in &state.zaps {
            for dy in -zap.radius..=zap.radius {
                for dx in -zap.radius..=zap.radius {
                    if let Some(i) = slot(Pos::new(zap.x + dx, zap.y + dy)) {
                        self.danger[i] = true;
                    }
                }
            }
        }

        // --- Hàng hoá, kệ cà chua, sale, busy --------------------------------
        self.products.clear();
        self.products.extend(state.products.iter().cloned());

        if self.goods.len() < self.products.len() {
            self.goods.resize_with(self.products.len(), Vec::new);
        }
        for g in self.goods.iter_mut() {
            g.clear();
        }
        self.egg_shelves.clear();
        self.sale.clear();
        self.busy_shelves.clear();

        for s in &state.shelves {
            let p = Pos::new(s.x, s.y);
            if s.sale {
                self.sale.push(p);
            }
            if s.busy {
                self.busy_shelves.push(p);
            }
            if s.egg {
                if s.stock > 0 {
                    self.egg_shelves.push(p);
                }
                continue;
            }
            if s.stock == 0 {
                continue;
            }
            if let Some(i) = self.products.iter().position(|t| *t == s.kind)
                && let Some(g) = self.goods.get_mut(i)
            {
                g.push(p);
            }
        }

        // --- Người, bẫy, trộm, robot -----------------------------------------
        self.own_units.clear();
        self.enemy_units.clear();
        for u in &state.units {
            let p = u.pos();
            if let Some(i) = slot(p) {
                self.occupied[i] = true;
            }
            if u.team == state.you {
                self.own_units.push(p);
            } else {
                self.enemy_units.push(p);
            }
        }

        self.own_traps.clear();
        for t in &state.traps {
            if t.team == state.you && t.armed_in == 0 {
                self.own_traps.push(Pos::new(t.x, t.y));
            }
        }

        self.thieves.clear();
        self.thieves
            .extend(state.thieves.iter().map(|t| Pos::new(t.x, t.y)));

        self.robots.clear();
        self.robots
            .extend(state.robots.iter().map(|r| Pos::new(r.x, r.y)));

        self.cart_depots.clear();
        self.cart_depots.extend(state.cart_depots.iter().copied());

        // `closing` chỉ có nghĩa khi server báo sắp đóng viền.
        if state.zone.warn {
            let level = state.zone.level as i32;
            for y in 0..height {
                for x in 0..width {
                    let on_ring = y == level || x == level || x == width - 1 - level;
                    if on_ring && let Some(i) = slot(Pos::new(x, y)) {
                        self.closing[i] = true;
                    }
                }
            }
        }
    }

    /// Các ô kề **đi được**, kèm hướng.
    pub fn neighbors(&self, p: Pos) -> impl Iterator<Item = (Dir, Pos)> {
        Dir::all().into_iter().filter_map(move |d| {
            let (dx, dy) = d.delta();
            let n = Pos::new(p.x + dx, p.y + dy);
            if self.walkable(n) { Some((d, n)) } else { None }
        })
    }

    /// Món hàng theo chỉ số loại (khớp `products`).
    pub fn goods_of(&self, product_index: usize) -> &[Pos] {
        self.goods
            .get(product_index)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Tổng số món còn trên sân.
    pub fn goods_total(&self) -> usize {
        self.goods.iter().map(|g| g.len()).sum()
    }

    /// Khoảng cách Manhattan — đủ tốt cho lưới 4 hướng, rẻ hơn BFS.
    pub fn h(&self, a: Pos, b: Pos) -> i32 {
        a.dist(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_roundtrip() {
        for ch in ['.', 'S', 'C', '#', 'x', 'K', 'E', '?'] {
            let c = Cell::from_char(ch);
            assert_eq!(Cell::from_byte(c as u8), c);
        }
    }

    #[test]
    fn walkable_set_is_correct() {
        assert!(Cell::Free.walkable());
        assert!(Cell::Box.walkable());
        assert!(!Cell::Shelf.walkable());
        assert!(!Cell::Blocked.walkable());
    }
}
