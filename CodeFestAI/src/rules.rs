//! Layer 2 — Luật game, đóng gói thành hàm tiện ích.
//!
//! Mọi điều kiện đặc thù của BOTfest nằm ở đây, đối chiếu với
//! `TAI_LIEU_LUAT_CHOI.md` và `NANG_CAP_1.0.4_LEN_1.0.5.md`.
//! Tầng quyết định **không** được tự suy luận luật; gọi hàm ở đây.
//!
//! Quy ước chung: số đo thời gian tính bằng **tick** (1 tick = 100 ms).

use crate::config::Config;
use crate::protocol::{Pos, State, Team, Unit};
use crate::world::{Cell, World};

// ---------------------------------------------------------------------------
// Vùng sân
// ---------------------------------------------------------------------------

/// Khu siêu thị: `y <= store_max_y` (mặc định 11). Chỉ Nhân viên & Bảo vệ.
pub fn in_store(state: &State, p: Pos) -> bool {
    p.y >= 0 && p.y <= state.zones.store_max_y
}

/// Khu thu ngân: `y >= checkout_min_y` (mặc định 12). Chỉ Thu ngân.
pub fn in_checkout(state: &State, p: Pos) -> bool {
    p.y >= state.zones.checkout_min_y
}

/// Làn an toàn `y == store_max_y`: không bị cà chua/xe đẩy trúng,
/// nhưng cũng **không ném/đẩy được** từ đây.
pub fn is_safe_lane(state: &State, p: Pos) -> bool {
    p.y == state.zones.store_max_y
}

/// Thu ngân đang ở trong siêu thị (chế độ cứu đội) thì chịu sát thương.
pub fn manager_in_store(state: &State, unit: &Unit) -> bool {
    unit.role == "manager" && in_store(state, unit.pos())
}

// ---------------------------------------------------------------------------
// Nhận đơn / giao hàng
// ---------------------------------------------------------------------------

/// Thu ngân phải đứng yên tại `counter.spot` đủ `takeOrderTicks` để nhận đơn.
pub fn can_take_order(state: &State, cfg: &Config, manager: &Unit, counter_index: usize) -> bool {
    let Some(counter) = state.counters.get(counter_index) else {
        return false;
    };
    manager.pos() == counter.spot
        && manager.order.is_none()
        && manager.stunned == 0
        && is_counter_free_for(state, counter_index, state.you)
        && !counter.queue.is_empty()
        && cfg.take_order_ticks > 0
}

/// Quầy còn trống hoặc đang do đội mình giữ, và không bị khoá.
fn is_counter_free_for(state: &State, counter_index: usize, team: u8) -> bool {
    let Some(counter) = state.counters.get(counter_index) else {
        return false;
    };
    let mine = counter.taken_by == Some(team);
    let empty = counter.taken_by.is_none();
    let locked_for_me = counter
        .lock
        .as_ref()
        .is_some_and(|l| l.team == team && l.ends_in > 0);
    (mine || empty) && !locked_for_me
}

/// Nhân viên có thể giao bill / giao hàng khi đứng **ngay trái hoặc phải**
/// Thu ngân đội mình (cùng hàng). Không bước vào ô Thu ngân.
pub fn is_handoff_cell(manager: &Unit, p: Pos) -> bool {
    p.y == manager.y && (p.x == manager.x - 1 || p.x == manager.x + 1)
}

/// Ô Nhân viên phải tới để giao hàng cho `manager` này.
pub fn handoff_target(world: &World, manager: &Unit) -> Option<Pos> {
    let left = Pos::new(manager.x - 1, manager.y);
    let right = Pos::new(manager.x + 1, manager.y);
    [left, right]
        .into_iter()
        .find(|p| world.walkable(*p) && world.free_for(*p))
        .or_else(|| [left, right].into_iter().find(|p| world.walkable(*p)))
}

// ---------------------------------------------------------------------------
// Lấy hàng
// ---------------------------------------------------------------------------

/// Nhân viên có thể `pick` ô hàng ở hướng `dir`:
/// đứng sát, ô đó có hàng, không đang có người lấy, và món đó **còn thiếu**
/// trong đơn đội mình đã nhận.
pub fn can_pick(state: &State, cfg: &Config, staff: &Unit, target: Pos) -> bool {
    if staff.stunned > 0 || staff.has_egg || staff.picking.is_some() {
        return false;
    }
    // Giỏ đầy.
    if basket_count(staff) >= cfg.basket_max {
        return false;
    }
    if staff.pos().dist(target) != 1 {
        return false;
    }
    let Some(shelf) = state
        .shelves
        .iter()
        .find(|s| s.x == target.x && s.y == target.y)
    else {
        return false;
    };
    if shelf.stock == 0 || shelf.busy {
        return false;
    }
    if shelf.egg {
        return staff.egg_ready_in == 0;
    }
    needs_item(state, &shelf.kind)
}

/// Món `kind` còn thiếu của đội mình: Σ(cần − đã giao về quầy) − đang mang − đang lấy.
///
/// Phải trừ `collected`: nếu không, sau khi giao xong món cuối của đơn (đang
/// đóng gói 2 giây) Nhân viên vẫn thấy "còn cần" và đi lấy thừa một món.
pub fn remaining_need(state: &State, kind: &str) -> i64 {
    let Some(me) = state.me() else { return 0 };
    let mut need = 0i64;
    for order in &me.orders {
        let want = order.items.get(kind).copied().unwrap_or(0) as i64;
        let got = order.collected.get(kind).copied().unwrap_or(0) as i64;
        need += (want - got).max(0);
    }
    for u in state.my_units() {
        if let Some(b) = &u.basket {
            need -= b.get(kind).copied().unwrap_or(0) as i64;
        }
        if let Some(p) = &u.picking
            && p.kind == kind
        {
            need -= 1;
        }
    }
    need
}

fn needs_item(state: &State, kind: &str) -> bool {
    remaining_need(state, kind) > 0
}

pub fn basket_count(staff: &Unit) -> u32 {
    staff.basket.as_ref().map(|b| b.values().sum()).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Nhận diện nguy hiểm
// ---------------------------------------------------------------------------

/// Ô có nguy hiểm tức thời với `unit` không.
///
/// - Rò rỉ điện / lửa siêu bẫy: hại mọi người trừ người có giáp hoặc miễn nhiễm.
/// - Lưới điện: chỉ hại đội **đối thủ** của người mang.
/// - Làn an toàn miễn nhiễm cà chua/xe đẩy, nhưng **không** miễn lửa/điện.
pub fn is_lethal(state: &State, world: &World, unit: &Unit, p: Pos) -> bool {
    if unit.immune > 0 || unit.team_shielded(state) {
        return false;
    }
    if !world.is_danger(p) {
        return false;
    }
    // Lưới điện của đội mình không hại mình — `world.danger` đã gộp mọi nguồn,
    // nên kiểm tra riêng: nếu ô chỉ nguy hiểm do zap của đội mình thì bỏ qua.
    let mut other_source = false;
    for leak in &state.leaks {
        if leak.cells.contains(&p) {
            other_source = true;
            break;
        }
    }
    if !other_source {
        for fire in &state.fires {
            if fire.cells.contains(&p) {
                other_source = true;
                break;
            }
        }
    }
    if !other_source {
        for zap in &state.zaps {
            if zap.team != unit.team
                && (p.x - zap.x).abs() <= zap.radius
                && (p.y - zap.y).abs() <= zap.radius
            {
                other_source = true;
                break;
            }
        }
    }
    other_source
}

impl Unit {
    fn team_shielded(&self, state: &State) -> bool {
        state
            .teams
            .iter()
            .find(|t| t.id == self.team)
            .map(|t| t.shield_in > 0)
            .unwrap_or(false)
    }
}

/// Ô sắp bị bo trong 5 giây tới — đứng lại là bị loại.
pub fn is_closing_soon(world: &World, p: Pos) -> bool {
    world.is_closing(p)
}

// ---------------------------------------------------------------------------
// Bẫy
// ---------------------------------------------------------------------------

/// Điều kiện đặt/ném bẫy (xét **ô bẫy rơi xuống**, không phải ô đang đứng).
pub fn can_place_trap(state: &State, cfg: &Config, unit: &Unit, trap_cell: Pos) -> bool {
    if unit.role == "manager" || unit.stunned > 0 {
        return false;
    }
    let Some(me) = state.me() else { return false };
    if !me.trap_ready.unwrap_or(false) {
        return false;
    }
    // Không đặt ở làn an toàn hay khu thu ngân.
    if trap_cell.y >= state.zones.checkout_min_y || is_safe_lane(state, trap_cell) {
        return false;
    }
    // Không đặt trên thang cuốn hay bãi xe đẩy.
    if on_escalator(state, trap_cell) || state.cart_depots.contains(&trap_cell) {
        return false;
    }
    // Phải cách bẫy của đội mình ít nhất `trapMinGap` ô (Manhattan).
    let min_gap = cfg.trap_min_gap as i32;
    for t in &state.traps {
        if t.team == state.you {
            let d = (t.x - trap_cell.x).abs() + (t.y - trap_cell.y).abs();
            if d < min_gap {
                return false;
            }
        }
    }
    true
}

/// Ô bẫy rơi xuống khi ném theo `dir` với `dist` ô.
///
/// Bẫy bay qua đầu người, không trúng ai. Gặp vật cản / làn an toàn / vùng đã bo
/// trên đường bay thì rơi ở ô trống cuối cùng trước đó.
pub fn trap_landing(state: &State, world: &World, from: Pos, dir: (i32, i32), dist: u32) -> Pos {
    let mut land = from;
    for step in 1..=dist {
        let p = Pos::new(from.x + dir.0 * step as i32, from.y + dir.1 * step as i32);
        let blocked = !world.walkable(p)
            || world.cell(p) == Cell::Kho
            || is_safe_lane(state, p)
            || in_checkout(state, p);
        if blocked {
            return land;
        }
        land = p;
    }
    land
}

pub fn on_escalator(state: &State, p: Pos) -> bool {
    state.escalators.iter().any(|e| e.cells.contains(&p))
}

// ---------------------------------------------------------------------------
// Thuê người / vai trò
// ---------------------------------------------------------------------------

/// Vai trò có thể thuê: `staff` hoặc `guard`, còn chỗ trên sàn.
pub fn can_hire(state: &State, cfg: &Config, me: &Team, role: &str) -> bool {
    if me.money < cfg.hire_cost as f64 {
        return false;
    }
    let field = state
        .units
        .iter()
        .filter(|u| u.team == me.id && (u.role == "staff" || u.role == "guard"))
        .count() as u32;
    if field >= cfg.field_max {
        return false;
    }
    let same_role = state
        .units
        .iter()
        .filter(|u| u.team == me.id && u.role == role)
        .count() as u32;
    let cap = match role {
        "staff" => cfg.role_max.staff,
        "guard" => cfg.role_max.guard,
        "cashier" => cfg.role_max.manager,
        _ => return false,
    };
    same_role < cap
}

/// Đội đang trong tình trạng cứu đội: hết Nhân viên và không đủ tiền thuê.
pub fn in_rescue(state: &State, cfg: &Config, me: &Team) -> bool {
    let staffs = state
        .units
        .iter()
        .filter(|u| u.team == me.id && u.role == "staff")
        .count();
    staffs == 0 && me.money < cfg.hire_cost as f64
}

// ---------------------------------------------------------------------------
// Tấn công
// ---------------------------------------------------------------------------

/// Đấm: chỉ trúng đối thủ đứng **ngay trái hoặc phải** (cùng hàng).
/// Người đang tàng hình **không** bị đấm trúng.
pub fn can_punch(state: &State, cfg: &Config, staff: &Unit, dir: (i32, i32)) -> bool {
    if staff.charges == 0 || staff.attack_ready_in > 0 || staff.stunned > 0 {
        return false;
    }
    // Chỉ trái/phải.
    if dir.1 != 0 {
        return false;
    }
    let target = Pos::new(staff.x + dir.0, staff.y + dir.1);
    let Some(enemy) = state
        .units
        .iter()
        .find(|u| u.team != staff.team && u.pos() == target)
    else {
        return false;
    };
    let _ = cfg;
    // Tàng hình không bị đấm trúng.
    enemy.invis_seen_invisible(state)
}

impl Unit {
    /// Đối thủ này có đang tàng hình không (suy ra từ `teams[].invisIn`).
    fn invis_seen_invisible(&self, state: &State) -> bool {
        state
            .teams
            .iter()
            .find(|t| t.id == self.team)
            .map(|t| t.invis_in == 0)
            .unwrap_or(true)
    }
}

/// Ném cà chua: chỉ khi **đứng trong siêu thị** (y <= store_max_y - 1),
/// không ở làn an toàn.
pub fn can_throw_egg(state: &State, staff: &Unit) -> bool {
    staff.has_egg && !is_safe_lane(state, staff.pos()) && in_store(state, staff.pos())
}

/// Bảo vệ ném thùng: chỉ khi đang bê thùng, đứng trong siêu thị, không làn an toàn.
pub fn can_throw_box(state: &State, guard: &Unit) -> bool {
    guard.carrying_box && !is_safe_lane(state, guard.pos()) && in_store(state, guard.pos())
}

/// Đẩy xe: chỉ khi đang cầm xe và đứng trong siêu thị, không làn an toàn.
pub fn can_push_cart(state: &State, guard: &Unit) -> bool {
    guard.has_cart && !is_safe_lane(state, guard.pos()) && in_store(state, guard.pos())
}

// ---------------------------------------------------------------------------
// Siêu bẫy
// ---------------------------------------------------------------------------

/// Đội mình sắp nổ siêu bẫy — phải đọc `blastPreview` và kéo người nhà ra.
///
/// **Từ v1.0.5 siêu bẫy hại CẢ 2 ĐỘI.**
pub fn blast_warning(state: &State, cfg: &Config) -> Option<u32> {
    let me = state.me()?;
    let blast_in = me.blast_in?;
    if blast_in == 0 {
        return None;
    }
    let _ = cfg.power_max;
    Some(blast_in)
}

/// `p` có nằm trên tia siêu bẫy sắp nổ không.
pub fn in_blast_preview(state: &State, p: Pos) -> bool {
    state.blast_preview.contains(&p)
}

/// `p` đang là ô lửa siêu bẫy còn cháy.
pub fn in_fire(state: &State, p: Pos) -> bool {
    state.fires.iter().any(|f| f.cells.contains(&p))
}

// ---------------------------------------------------------------------------
// Mục tiêu ưu tiên theo chế độ
// ---------------------------------------------------------------------------

/// Điểm giá trị của một ô, dùng cho scoring tài nguyên.
pub fn cell_value(state: &State, cfg: &Config, p: Pos) -> i32 {
    // Đồng tiền Giám đốc rơi: +1$ mỗi đồng (Tết: $1–$2).
    let mut v = 0;
    for c in &state.coins {
        if c.x == p.x && c.y == p.y {
            v += (c.value as i32) * 100;
        }
    }
    // Hàng rơi: chỉ có giá trị nếu đội mình cần (không xét ở đây — tầng trên lọc).
    for d in &state.drops {
        if d.x == p.x && d.y == p.y {
            v += cfg.item_price_cents as i32 / 2;
        }
    }
    v
}

/// Món hàng này có đang FLASH SALE không (bán rẻ hơn — nên né).
pub fn is_on_sale(state: &State, p: Pos) -> bool {
    state
        .flash_sale
        .as_ref()
        .map(|f| f.x == p.x && f.y == p.y)
        .unwrap_or(false)
}
