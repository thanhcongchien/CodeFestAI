//! Utility AI — mô hình "big-brain", tự viết không kéo bevy.
//!
//! Khác với `if/else` mệnh lệnh (chọn đúng 1 hành động theo luật cứng), Utility AI:
//! 1. **Sinh** mọi hành động ứng viên khả dĩ.
//! 2. **Chấm điểm** từng ứng viên bằng tổng có trọng số của các *consideration*
//!    (mỗi consideration trả về 0.0..=1.0).
//! 3. **Chọn** ứng viên điểm cao nhất.
//!
//! Ưu điểm đúng như `big-brain` quảng cáo: đổi chiến thuật mượt (đổi trọng số
//! theo chế độ), không bị bắt bài vì không hardcode một lối chơi.
//!
//! `consideration` = cách nhìn vào tình huống, độc lập nhau, ghép được.

use crate::actions::{Action, Dir};
use crate::config::Config;
use crate::history::History;
use crate::protocol::{Pos, State, Unit};
use crate::rules;
use crate::scoring;
use crate::strategy::Mode;
use crate::world::{Cell, World};

/// Bối cảnh để chấm điểm.
pub struct Ctx<'a> {
    pub state: &'a State,
    pub world: &'a World,
    pub cfg: &'a Config,
    pub mode: Mode,
    pub history: &'a History,
}

// ---------------------------------------------------------------------------
// 1. Sinh ứng viên hành động
// ---------------------------------------------------------------------------

/// Mọi hành động khả dĩ của một nhân vật. `Action` là `Copy` nên Vec rẻ.
///
/// **Ưu tiên cứng:** nếu Nhân viên đang đứng sát kệ có món mình cần thì chỉ
/// sinh `Pick` cho hướng đó. Di chuyển lúc này sẽ làm mất cơ hội lấy hàng —
/// `pick` phải gửi lại mỗi tick cho tới khi server xong.
pub fn candidates_into(
    state: &State,
    world: &World,
    cfg: &Config,
    unit: &Unit,
    out: &mut Vec<Action>,
) {
    out.clear();

    // --- Ưu tiên cứng: đang cầm cà chua nhưng cần lấy hàng → ném cho trống tay ---
    // Luật: đang cầm cà chua thì KHÔNG lấy được hàng ở kệ khác. Khi đội còn đơn
    // cần soạn, phải ném cà chua đi (chỉ ném được trong siêu thị, không ở làn
    // an toàn) rồi mới lấy hàng.
    if unit.role == "staff"
        && unit.has_egg
        && has_order_to_fill(state, unit)
        && rules::can_throw_egg(state, unit)
    {
        // Ném về hướng không có người nhà trong vùng nổ.
        for d in Dir::all() {
            if egg_throw_safe(state, unit.pos(), d) {
                out.push(Action::Throw(d));
                return;
            }
        }
    }

    // --- Ưu tiên cứng: đang đứng cạnh kệ cần lấy ---
    if unit.role == "staff" && unit.picking.is_none() && !unit.has_egg {
        for d in Dir::all() {
            let (dx, dy) = d.delta();
            let t = Pos::new(unit.x + dx, unit.y + dy);
            if rules::can_pick(state, cfg, unit, t) {
                // Chỉ trả về đúng một hành động: pick. Không cho di chuyển.
                out.push(Action::Pick(d));
                return;
            }
        }
    }

    // --- Ưu tiên cứng: đang đứng cạnh thùng và tay không ---
    if unit.role == "guard" && !unit.carrying_box && unit.lifting.is_none() {
        for d in Dir::all() {
            let (dx, dy) = d.delta();
            let t = Pos::new(unit.x + dx, unit.y + dy);
            if world.cell(t) == crate::world::Cell::Box {
                out.push(Action::Lift(d));
                return;
            }
        }
    }

    // --- Ưu tiên cứng: Thu ngân đang giữ đơn và đứng đúng spot ---
    if let Some(order) = &unit.order
        && unit.role == "manager"
        && state
            .counters
            .get(order.counter as usize)
            .map(|c| c.spot == unit.pos())
            .unwrap_or(false)
    {
        // Đứng yên để server nhận đơn / đóng gói.
        out.push(Action::Stay);
        return;
    }

    // Di chuyển: 4 hướng + đứng yên.
    for d in Dir::all() {
        out.push(Action::Move(d));
    }

    match unit.role.as_str() {
        "manager" => {
            // Thuê người (chỉ hợp lệ ở điểm thuê — scoring sẽ loại nếu sai chỗ).
            for role in ["cashier", "staff", "guard"] {
                out.push(Action::Hire(role));
            }
            out.push(Action::Cancel);
        }
        "staff" => {
            for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
                out.push(Action::Pick(d));
                out.push(Action::Throw(d));
                out.push(Action::Punch(d));
            }
            out.push(Action::TrapHere);
            for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
                out.push(Action::ThrowTrap(d, 3));
            }
        }
        "guard" => {
            for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
                out.push(Action::Lift(d));
                out.push(Action::Push(d));
                out.push(Action::Throw(d));
            }
            out.push(Action::TrapHere);
            for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
                out.push(Action::ThrowTrap(d, 3));
            }
        }
        _ => {}
    }
}

/// Chọn đòn chỉ khi có mục tiêu hiện tại và luật xác nhận đòn hợp lệ.
pub fn immediate_combat(ctx: &Ctx, unit: &Unit) -> Option<Action> {
    if unit.role == "staff" {
        for dir in [Dir::Left, Dir::Right] {
            let (dx, dy) = dir.delta();
            if rules::can_punch(ctx.state, ctx.cfg, unit, (dx, dy)) {
                return Some(Action::Punch(dir));
            }
        }
    }

    if unit.has_egg && rules::can_throw_egg(ctx.state, unit) {
        for dir in Dir::all() {
            let delta = dir.delta();
            let blocked = |p| projectile_blocked(ctx.world, p);
            if !scoring::egg_throw_is_safe(ctx.state, ctx.cfg, unit.pos(), delta, &blocked) {
                continue;
            }
            if egg_path_hits_ally(ctx, unit.pos(), delta) {
                continue;
            }
            let impact = egg_impact(ctx.world, unit.pos(), delta);
            if egg_splash_hits_enemy(ctx, impact, delta) {
                return Some(Action::Throw(dir));
            }
        }
    }

    if unit.carrying_box && rules::can_throw_box(ctx.state, unit) {
        for dir in Dir::all() {
            if ray_has_enemy(ctx, unit.pos(), dir, ctx.state.box_range) {
                return Some(Action::Throw(dir));
            }
        }
    }

    None
}

fn projectile_blocked(world: &World, p: Pos) -> bool {
    !matches!(world.cell(p), Cell::Free)
}

fn egg_impact(world: &World, from: Pos, (dx, dy): (i32, i32)) -> Pos {
    let mut impact = from;
    let mut distance = 3;
    loop {
        let next = Pos::new(impact.x + dx * distance, impact.y + dy * distance);
        if projectile_blocked(world, next) {
            return impact;
        }
        impact = next;
        distance = 2;
        if impact.dist(from) > 40 {
            return impact;
        }
    }
}

fn egg_path_hits_ally(ctx: &Ctx, from: Pos, (dx, dy): (i32, i32)) -> bool {
    let mut position = from;
    let mut distance = 3;
    loop {
        let next = Pos::new(position.x + dx * distance, position.y + dy * distance);
        if projectile_blocked(ctx.world, next) {
            return false;
        }
        if ctx
            .state
            .units
            .iter()
            .any(|unit| unit.team == ctx.state.you && unit.pos() == next)
        {
            return true;
        }
        position = next;
        distance = 2;
        if position.dist(from) > 40 {
            return false;
        }
    }
}

fn egg_splash_hits_enemy(ctx: &Ctx, impact: Pos, (dx, dy): (i32, i32)) -> bool {
    let half = (scoring::egg_splash_width(ctx.cfg, ctx.state) - 1) / 2;
    if ctx
        .state
        .units
        .iter()
        .any(|u| u.team != ctx.state.you && u.pos() == impact)
    {
        return true;
    }
    let (px, py) = (-dy, dx);
    for sign in [-1, 1] {
        for distance in 1..=half {
            let p = Pos::new(
                impact.x + px * distance * sign,
                impact.y + py * distance * sign,
            );
            if projectile_blocked(ctx.world, p) {
                break;
            }
            if ctx
                .state
                .units
                .iter()
                .any(|u| u.team != ctx.state.you && u.pos() == p)
            {
                return true;
            }
        }
    }
    false
}

fn ray_has_enemy(ctx: &Ctx, from: Pos, dir: Dir, range: u32) -> bool {
    let (dx, dy) = dir.delta();
    for distance in 1..=range.min(40) as i32 {
        let p = Pos::new(from.x + dx * distance, from.y + dy * distance);
        if projectile_blocked(ctx.world, p) {
            return false;
        }
        if let Some(unit) = ctx.state.units.iter().find(|unit| unit.pos() == p) {
            return unit.team != ctx.state.you;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// 2. Consideration — mỗi cái trả 0.0..=1.0
// ---------------------------------------------------------------------------

/// Ô đích của một hành động di chuyển.
fn move_target(unit: &Unit, d: Dir) -> Pos {
    let (dx, dy) = d.delta();
    Pos::new(unit.x + dx, unit.y + dy)
}

/// Đội còn đơn cần soạn mà Nhân viên này có thể giúp (chưa đủ món).
fn has_order_to_fill(state: &State, unit: &Unit) -> bool {
    let Some(me) = state.me() else {
        return false;
    };
    let _ = unit;
    me.orders.iter().any(|o| {
        o.items
            .iter()
            .any(|(kind, need)| *need > o.collected.get(kind).copied().unwrap_or(0))
    })
}

/// Ném cà chua theo `d` có an toàn (không trúng người nhà) không.
pub fn egg_throw_safe(state: &State, from: Pos, d: Dir) -> bool {
    let (dx, dy) = d.delta();
    // Mô phỏng thô: bay 3 ô rồi 2 ô/tick tới khi gặp tường/kệ; sau đó lan 1 ô
    // mỗi bên vuông góc. Ở đây chỉ cần chắc chắn không có người nhà trên tia
    // và trong 1 ô lan — đủ để tránh tự loại.
    let (px, py) = (-dy, dx);
    for k in 1..=8 {
        for spread in [-1, 0, 1] {
            let p = Pos::new(from.x + dx * k + px * spread, from.y + dy * k + py * spread);
            if state
                .units
                .iter()
                .any(|u| u.team == state.you && u.pos() == p)
            {
                return false;
            }
        }
    }
    true
}

/// **Safety** — hành động có giữ cho nhân vật sống không.
/// Trọng số luôn cao; ở chế độ defend thì cao nhất.
fn safety(ctx: &Ctx, unit: &Unit, a: Action) -> f32 {
    match a {
        Action::Move(d) => {
            if d == Dir::Stay {
                // Đứng yên ở ô hiện tại: an toàn nếu ô hiện tại an toàn.
                return if ctx.world.is_danger(unit.pos()) || ctx.world.is_closing(unit.pos()) {
                    0.0
                } else {
                    1.0
                };
            }
            let t = move_target(unit, d);
            if !ctx.world.walkable(t) {
                return 0.0; // tường/kệ
            }
            if ctx.world.is_closing(t) {
                return 0.0; // sắp bị bo: chắc chắn chết
            }
            if rules::is_lethal(ctx.state, ctx.world, unit, t) {
                return 0.0; // lửa/điện
            }
            if ctx.world.is_danger(t) {
                return 0.2; // nguy hiểm nhưng chưa chắc chết
            }
            if !ctx.world.free_for(t) {
                return 0.4; // có người đứng: server bỏ lệnh
            }
            // Ưu tiên ô có lối thoát (không tự dồn vào góc).
            let escapes = ctx
                .world
                .neighbors(t)
                .filter(|(_, n)| ctx.world.safe(*n))
                .count();
            match escapes {
                0 => 0.5,
                1 => 0.8,
                _ => 1.0,
            }
        }
        // Hành động phi di chuyển: an toàn nếu không đứng trên ô chết.
        _ => {
            if ctx.world.is_danger(unit.pos()) || ctx.world.is_closing(unit.pos()) {
                0.0
            } else {
                0.9
            }
        }
    }
}

/// **Profit** — hành động có kiếm tiền không.
/// Trọng số cao ở chế độ farm.
fn profit(ctx: &Ctx, unit: &Unit, a: Action) -> f32 {
    match a {
        // Càng gần mục tiêu kiếm tiền càng tốt.
        Action::Move(d) => {
            let t = move_target(unit, d);
            if !ctx.world.walkable(t) {
                return 0.0;
            }
            let Some(goal) = profit_goal(ctx, unit) else {
                return 0.3; // không có mục tiêu rõ: đi đâu cũng được
            };
            // Dùng khoảng cách **đi được thật** (Manhattan sẽ hoà khi có tường
            // chắn giữa, gây dao động lên-xuống vô tận).
            let now = walk_dist(ctx.world, unit.pos(), goal);
            let after = walk_dist(ctx.world, t, goal);
            let gain = now - after;
            // +1 ô gần hơn = 0.25 điểm; xa hơn thì trừ.
            (0.5 + gain * 0.25).clamp(0.0, 1.0)
        }
        Action::Pick(_) => {
            // Lấy hàng = tiến tới đơn hàng (+2$).
            if rules::can_pick(ctx.state, ctx.cfg, unit, pick_target(unit, a)) {
                1.0
            } else {
                0.0
            }
        }
        Action::Lift(_) => 0.7, // bê thùng = +0.5$ tiềm năng
        Action::TrapHere | Action::ThrowTrap(_, _) => 0.3,
        Action::Hire(_) => 0.2,
        Action::Cancel => 0.1,
        _ => 0.0,
    }
}

/// Khoảng cách đi được ngắn nhất giữa 2 ô, **tính vật cản**.
///
/// Dùng xấp xỉ nhanh: nếu 2 ô cùng hàng hoặc cùng cột và không bị chắn thì
/// trả Manhattan; ngược lại trả Manhattan + phạt. Rẻ hơn BFS mỗi ứng viên
/// (mỗi tick có ~22 ứng viên × 3 nhân vật).
fn walk_dist(world: &World, from: Pos, to: Pos) -> f32 {
    let man = from.dist(to) as f32;
    if man == 0.0 {
        return 0.0;
    }
    // Kiểm tra đường thẳng: cùng hàng/cột và không có vật cản.
    if from.y == to.y {
        let (x0, x1) = if from.x < to.x {
            (from.x + 1, to.x)
        } else {
            (to.x, from.x - 1)
        };
        let clear = (x0..=x1).all(|x| world.walkable(Pos::new(x, from.y)));
        return if clear { man } else { man * 1.6 };
    }
    if from.x == to.x {
        let (y0, y1) = if from.y < to.y {
            (from.y + 1, to.y)
        } else {
            (to.y, from.y - 1)
        };
        let clear = (y0..=y1).all(|y| world.walkable(Pos::new(from.x, y)));
        return if clear { man } else { man * 1.6 };
    }
    // Chéo: phải vòng, ước lượng Manhattan × 1.2.
    man * 1.2
}

/// **Threat** — hành động có gây áp lực / hạ gục đối thủ không.
/// Trọng số cao ở chế độ hunt.
fn threat(ctx: &Ctx, unit: &Unit, a: Action) -> f32 {
    match a {
        Action::Move(d) => {
            let t = move_target(unit, d);
            let Some(enemy) = nearest_enemy(ctx.state, unit) else {
                return 0.0;
            };
            let now = unit.pos().dist(enemy) as f32;
            let after = t.dist(enemy) as f32;
            let gain = now - after;
            (0.5 + gain * 0.2).clamp(0.0, 1.0)
        }
        Action::Throw(d) => {
            // Ném cà chua/thùng: chỉ giá trị nếu có mục tiêu trên tia và an toàn.
            if rules::can_throw_egg(ctx.state, unit) || rules::can_throw_box(ctx.state, unit) {
                let on_ray = ctx
                    .state
                    .units
                    .iter()
                    .any(|e| e.team != unit.team && on_ray(unit.pos(), d, e.pos()));
                if on_ray { 1.0 } else { 0.1 }
            } else {
                0.0
            }
        }
        Action::Punch(d) => {
            let (dx, _) = d.delta();
            if rules::can_punch(ctx.state, ctx.cfg, unit, (dx, 0)) {
                1.0
            } else {
                0.0
            }
        }
        Action::TrapHere | Action::ThrowTrap(_, _) => {
            u8::from(rules::can_place_trap(ctx.state, ctx.cfg, unit, unit.pos())) as f32 * 0.6
        }
        _ => 0.0,
    }
}

/// **Progress** — hành động có tiến tới mục tiêu vai trò hiện tại không.
/// Khác với `profit` ở chỗ: giữ cho vòng lặp đơn hàng chạy liên tục.
fn progress(ctx: &Ctx, unit: &Unit, a: Action) -> f32 {
    match a {
        Action::Move(d) => {
            let t = move_target(unit, d);
            if !ctx.world.walkable(t) {
                return 0.0;
            }
            let Some(goal) = role_goal(ctx, unit) else {
                return 0.3;
            };
            let now = walk_dist(ctx.world, unit.pos(), goal);
            let after = walk_dist(ctx.world, t, goal);
            (0.5 + (now - after) * 0.25).clamp(0.0, 1.0)
        }
        _ => 0.0,
    }
}

// ---------------------------------------------------------------------------
// 3. Trọng số theo chế độ
// ---------------------------------------------------------------------------

/// Trọng số từng consideration theo chế độ. Tổng = 1 để dễ so sánh.
fn weights(mode: Mode) -> (f32, f32, f32, f32) {
    match mode {
        Mode::Farm => (0.40, 0.40, 0.05, 0.15),
        Mode::Hunt => (0.35, 0.10, 0.45, 0.10),
        Mode::Defend => (0.55, 0.15, 0.10, 0.20),
    }
}

// ---------------------------------------------------------------------------
// 4. Tổng điểm
// ---------------------------------------------------------------------------

/// Chấm điểm một hành động = Σ weight × consideration.
pub fn score(ctx: &Ctx, unit: &Unit, a: Action) -> f32 {
    let (w_safety, w_profit, w_threat, w_progress) = weights(ctx.mode);
    w_safety * safety(ctx, unit, a)
        + w_profit * profit(ctx, unit, a)
        + w_threat * threat(ctx, unit, a)
        + w_progress * progress(ctx, unit, a)
}

/// Chọn hành động tốt nhất bằng cách duyệt toàn bộ ứng viên.
///
/// Buffer `buf` tái sử dụng để không cấp phát mỗi tick.
pub fn best_action(ctx: &Ctx, unit: &Unit, buf: &mut Vec<Action>) -> Action {
    candidates_into(ctx.state, ctx.world, ctx.cfg, unit, buf);

    let mut best: Option<(f32, Action)> = None;
    for &a in buf.iter() {
        let s = score(ctx, unit, a);
        if best.map(|(b, _)| s > b).unwrap_or(true) {
            best = Some((s, a));
        }
    }
    best.map(|(_, a)| a).unwrap_or(Action::Stay)
}

// ---------------------------------------------------------------------------
// Mục tiêu
// ---------------------------------------------------------------------------

/// Mục tiêu kiếm tiền gần nhất của nhân vật (đơn vị dollar, không phải ô).
fn profit_goal(ctx: &Ctx, unit: &Unit) -> Option<Pos> {
    match unit.role.as_str() {
        "manager" => nearest_counter_spot(ctx, unit),
        "staff" => {
            // Mang hàng về nếu đang cầm; không thì tới kệ cần.
            if unit.basket.as_ref().map(|b| !b.is_empty()).unwrap_or(false) {
                nearest_manager(ctx, unit)
            } else {
                nearest_needed_shelf(ctx, unit)
            }
        }
        _ => nearest_box(ctx, unit),
    }
}

/// Mục tiêu vai trò — giữ vòng lặp liên tục.
fn role_goal(ctx: &Ctx, unit: &Unit) -> Option<Pos> {
    match unit.role.as_str() {
        "manager" => {
            if unit.order.is_some() {
                ctx.state
                    .counters
                    .iter()
                    .find(|c| {
                        unit.order.as_ref().map(|o| o.counter as usize) == Some(c.id as usize)
                    })
                    .map(|c| c.spot)
            } else {
                nearest_counter_spot(ctx, unit)
            }
        }
        "staff" => {
            if unit.basket.as_ref().map(|b| !b.is_empty()).unwrap_or(false) {
                nearest_manager(ctx, unit)
            } else {
                nearest_needed_shelf(ctx, unit)
            }
        }
        _ => {
            if unit.carrying_box {
                ctx.state.kho.cells().next()
            } else {
                nearest_box(ctx, unit)
            }
        }
    }
}

fn nearest_counter_spot(ctx: &Ctx, unit: &Unit) -> Option<Pos> {
    ctx.state
        .counters
        .iter()
        .filter(|c| {
            !c.queue.is_empty()
                && c.taken_by.is_none_or(|t| t == unit.team)
                && !c
                    .lock
                    .as_ref()
                    .is_some_and(|l| l.team == unit.team && l.ends_in > 0)
        })
        .min_by_key(|c| unit.pos().dist(c.spot))
        .map(|c| c.spot)
}

fn nearest_manager(ctx: &Ctx, unit: &Unit) -> Option<Pos> {
    ctx.state
        .my_units()
        .filter(|u| u.role == "manager" && u.order.is_some())
        .filter_map(|m| rules::handoff_target(ctx.world, m))
        .min_by_key(|p| unit.pos().dist(*p))
}

fn nearest_needed_shelf(ctx: &Ctx, unit: &Unit) -> Option<Pos> {
    let me = ctx.state.me()?;
    ctx.state
        .shelves
        .iter()
        .filter(|s| {
            s.stock > 0
                && !s.egg
                && !s.busy
                && me.orders.iter().any(|o| {
                    let need = o.items.get(&s.kind).copied().unwrap_or(0);
                    let got = o.collected.get(&s.kind).copied().unwrap_or(0);
                    need > got
                })
        })
        .map(|s| Pos::new(s.x, s.y))
        .min_by_key(|p| unit.pos().dist(*p))
}

fn nearest_box(ctx: &Ctx, unit: &Unit) -> Option<Pos> {
    let mut best: Option<(i32, Pos)> = None;
    for y in 0..ctx.world.height {
        for x in 0..ctx.world.width {
            let p = Pos::new(x, y);
            if ctx.world.cell(p) == crate::world::Cell::Box {
                let d = unit.pos().dist(p);
                if best.map(|(bd, _)| d < bd).unwrap_or(true) {
                    best = Some((d, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn nearest_enemy(state: &State, unit: &Unit) -> Option<Pos> {
    state
        .units
        .iter()
        .filter(|e| e.team != unit.team)
        .map(|e| e.pos())
        .min_by_key(|p| unit.pos().dist(*p))
}

fn pick_target(unit: &Unit, a: Action) -> Pos {
    let dir = match a {
        Action::Pick(d) => d,
        _ => Dir::Stay,
    };
    let (dx, dy) = dir.delta();
    Pos::new(unit.x + dx, unit.y + dy)
}

fn on_ray(from: Pos, dir: Dir, p: Pos) -> bool {
    let (dx, dy) = dir.delta();
    if dx != 0 {
        p.y == from.y && (p.x - from.x).signum() == dx
    } else {
        p.x == from.x && (p.y - from.y).signum() == dy
    }
}
