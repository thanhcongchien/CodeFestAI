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
use crate::strategy::Mode;
use crate::world::World;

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
pub fn candidates(state: &State, world: &World, unit: &Unit) -> Vec<Action> {
    let mut out = Vec::with_capacity(16);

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

    let _ = (state, world);
    out
}

// ---------------------------------------------------------------------------
// 2. Consideration — mỗi cái trả 0.0..=1.0
// ---------------------------------------------------------------------------

/// Ô đích của một hành động di chuyển.
fn move_target(unit: &Unit, d: Dir) -> Pos {
    let (dx, dy) = d.delta();
    Pos::new(unit.x + dx, unit.y + dy)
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
            let Some(goal) = profit_goal(ctx, unit) else {
                return 0.3; // không có mục tiêu rõ: đi đâu cũng được
            };
            let now = unit.pos().dist(goal) as f32;
            let after = t.dist(goal) as f32;
            let gain = now - after;
            // Chuẩn hoá: +1 ô gần hơn = 0.15 điểm, tối đa 1.0.
            (0.5 + gain * 0.15).clamp(0.0, 1.0)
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
            let Some(goal) = role_goal(ctx, unit) else {
                return 0.3;
            };
            let now = unit.pos().dist(goal) as f32;
            let after = t.dist(goal) as f32;
            (0.5 + (now - after) * 0.15).clamp(0.0, 1.0)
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
    buf.clear();
    buf.extend(candidates(ctx.state, ctx.world, unit));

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
                && me
                    .orders
                    .iter()
                    .any(|o| o.items.get(&s.kind).copied().unwrap_or(0) > o.collected)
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
