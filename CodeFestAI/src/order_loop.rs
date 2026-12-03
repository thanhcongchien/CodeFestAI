//! Vòng đơn hàng mệnh lệnh — baseline kiếm tiền, **không** qua chấm điểm.
//!
//! Utility AI chấm điểm từng bước đi nên dễ hoà điểm và dao động; với quy trình
//! cố định (nhận đơn → lấy hàng → giao → đóng gói) cần một đường đi chắc chắn:
//!
//! ```text
//! Thu ngân : nhận/đóng đơn; thuê bù nhân viên bị mất; tự lấy hàng khi rescue
//! Nhân viên: tới kệ còn thiếu → pick → mang xuống ô cạnh Thu ngân → quay lại
//! Bảo vệ   : SPEED sớm / bắt trộm / nhặt tiền → nhấc thùng vào kho
//! ```
//!
//! Mọi đích được chọn bằng **một lượt Dijkstra** ([`Flood`]) theo cost map, nên
//! chi phí là đường đi thật (có né nguy hiểm), không phải Manhattan.
//! Trả `None` khi không có việc để làm → caller rơi về Utility AI.

use crate::actions::{Action, Dir};
use crate::config::Config;
use crate::pathfind::{CostMap, Flood};
use crate::protocol::{Counter, Order, Pos, State, Unit};
use crate::rules;
use crate::utility::egg_throw_safe;
use crate::world::{Cell, World};

/// Chi phí tối đa (đơn vị cost map, `BASE_COST` = 10/bước) để đuổi theo kẻ trộm.
const THIEF_CHASE_COST: u32 = 120;
/// Đuổi theo SPEED chỉ khi còn đủ thời gian hưởng lợi trên toàn đội.
const SPEED_CHASE_COST: u32 = 100;
/// Đồng tiền có giá trị thấp hơn đơn hàng nên chỉ nhận khi ở gần.
const COIN_CHASE_COST: u32 = 60;
/// Phạt khi lấy hàng ở kệ đang FLASH SALE (bill bị trừ 0,5$/món).
const SALE_PENALTY: u32 = 60;

/// Quyết định cho một nhân vật theo vòng đơn hàng.
pub fn plan(
    state: &State,
    cfg: &Config,
    world: &World,
    costs: &CostMap,
    flood: &mut Flood,
    unit: &Unit,
) -> Option<Action> {
    let rescue = state
        .me()
        .map(|me| rules::in_rescue(state, cfg, me))
        .unwrap_or(false);
    let blocked = |p: Pos| cell_blocked(state, world, unit, rescue, p);
    flood.run(costs, unit.pos(), &blocked);

    match unit.role.as_str() {
        "manager" => manager(state, cfg, flood, unit),
        "staff" => staff(state, cfg, world, flood, unit),
        "guard" => guard(state, cfg, world, flood, unit),
        _ => None,
    }
}

/// Ô mà nhân vật này **không được** đi qua (ngữ cảnh, ngoài cost map).
pub(crate) fn cell_blocked(
    state: &State,
    world: &World,
    unit: &Unit,
    rescue: bool,
    p: Pos,
) -> bool {
    if !world.free_for(p) {
        return true;
    }
    match world.cell(p) {
        // Thùng chặn đường (world.walkable cho qua vì Bảo vệ nhấc được).
        Cell::Box => return true,
        // Chỉ Bảo vệ đang bê thùng được vào kho.
        Cell::Kho if !unit.carrying_box => return true,
        _ => {}
    }
    if unit.role == "manager" {
        !rescue && rules::in_store(state, p)
    } else {
        rules::in_checkout(state, p)
            && !state
                .my_units()
                .any(|m| m.role == "manager" && rules::is_handoff_cell(m, p))
    }
}

/// Bước tới `goal`, hoặc đứng yên nếu đã ở đó. `None` nếu không tới được.
fn go_or_stay(flood: &Flood, here: Pos, goal: Pos) -> Option<Action> {
    if here == goal {
        return Some(Action::Stay);
    }
    flood.first_step(goal).map(Action::Move)
}

/// Chọn ô có chi phí thấp nhất trong `cands` (kèm phạt), trả `(chi phí, ô)`.
fn cheapest(flood: &Flood, cands: impl Iterator<Item = (Pos, u32)>) -> Option<(u32, Pos)> {
    cands
        .filter_map(|(p, penalty)| flood.dist(p).map(|d| (d + penalty, p)))
        .min_by_key(|(d, _)| *d)
}

// ---------------------------------------------------------------------------
// Thu ngân
// ---------------------------------------------------------------------------

/// Quầy còn khách, chưa bị đội khác giữ và không bị khoá do mình huỷ đơn.
fn counter_open_for(c: &Counter, team: u8) -> bool {
    let free_or_mine = matches!(c.taken_by, None | Some(0)) || c.taken_by == Some(team);
    let locked = c.lock.is_some_and(|l| l.team == team && l.ends_in > 0);
    !c.queue.is_empty() && free_or_mine && !locked
}

fn manager(state: &State, cfg: &Config, flood: &Flood, unit: &Unit) -> Option<Action> {
    // Đang giữ đơn: ở yên tại quầy của đơn (đóng gói cần đứng yên liên tục).
    if let Some(order) = &unit.order {
        let spot = state
            .counters
            .iter()
            .find(|c| c.id == order.counter)
            .or_else(|| state.counters.get(order.counter as usize))
            .map(|c| c.spot)?;
        if state
            .me()
            .is_some_and(|me| rules::in_rescue(state, cfg, me))
            && order.stage != "taking"
        {
            return rescue_manager(state, cfg, flood, unit, order, spot);
        }
        return go_or_stay(flood, unit.pos(), spot);
    }

    if let Some(role) = replacement_role(state, cfg) {
        let hire_spot = state.me()?.hire_spot;
        if unit.pos() == hire_spot {
            return Some(Action::Hire(role));
        }
        return go_or_stay(flood, unit.pos(), hire_spot);
    }

    // Chưa có đơn: tới quầy gần nhất còn khách và còn trống.
    let team = unit.team;
    let (_, spot) = cheapest(
        flood,
        state
            .counters
            .iter()
            .filter(|c| counter_open_for(c, team))
            .map(|c| (c.spot, 0)),
    )?;
    go_or_stay(flood, unit.pos(), spot)
}

fn replacement_role(state: &State, cfg: &Config) -> Option<&'static str> {
    let me = state.me()?;
    if rules::can_hire(state, cfg, me, "staff") {
        Some("staff")
    } else if rules::can_hire(state, cfg, me, "guard") {
        Some("guard")
    } else {
        None
    }
}

fn rescue_manager(
    state: &State,
    cfg: &Config,
    flood: &Flood,
    unit: &Unit,
    order: &Order,
    counter_spot: Pos,
) -> Option<Action> {
    let basket = unit.basket.as_ref();
    let needs_more = order.items.iter().any(|(kind, amount)| {
        let collected = order.collected.get(kind).copied().unwrap_or(0);
        let carried = basket.and_then(|b| b.get(kind)).copied().unwrap_or(0);
        let picking = unit.picking.as_ref().is_some_and(|p| p.kind == *kind);
        *amount
            > collected
                .saturating_add(carried)
                .saturating_add(u32::from(picking))
    });

    if needs_more
        && rules::basket_count(unit) < cfg.basket_max
        && let Some(action) = rescue_fetch(state, cfg, flood, unit, order)
    {
        return Some(action);
    }

    go_or_stay(flood, unit.pos(), counter_spot)
}

fn rescue_fetch(
    state: &State,
    cfg: &Config,
    flood: &Flood,
    unit: &Unit,
    order: &Order,
) -> Option<Action> {
    for dir in Dir::all() {
        let (dx, dy) = dir.delta();
        let target = Pos::new(unit.x + dx, unit.y + dy);
        let Some(shelf) = state
            .shelves
            .iter()
            .find(|s| s.x == target.x && s.y == target.y && !s.egg)
        else {
            continue;
        };
        if order.items.contains_key(&shelf.kind) && rules::can_pick(state, cfg, unit, target) {
            return Some(Action::Pick(dir));
        }
    }

    let stands = state
        .shelves
        .iter()
        .filter(|s| {
            !s.egg
                && s.stock > 0
                && !s.busy
                && order.items.contains_key(&s.kind)
                && order.collected.get(&s.kind).copied().unwrap_or(0)
                    + unit
                        .basket
                        .as_ref()
                        .and_then(|b| b.get(&s.kind))
                        .copied()
                        .unwrap_or(0)
                    < order.items.get(&s.kind).copied().unwrap_or(0)
        })
        .flat_map(|s| {
            Dir::all().into_iter().map(move |dir| {
                let (dx, dy) = dir.delta();
                (Pos::new(s.x + dx, s.y + dy), 0)
            })
        });
    let (_, stand) = cheapest(flood, stands)?;
    go_or_stay(flood, unit.pos(), stand)
}

// ---------------------------------------------------------------------------
// Nhân viên
// ---------------------------------------------------------------------------

/// Đội còn món nào chưa có ai lấy/mang không.
fn need_any(state: &State) -> bool {
    let Some(me) = state.me() else { return false };
    me.orders.iter().any(|o| {
        o.items
            .keys()
            .any(|kind| rules::remaining_need(state, kind) > 0)
    })
}

fn staff(state: &State, cfg: &Config, world: &World, flood: &Flood, unit: &Unit) -> Option<Action> {
    let need = need_any(state);

    // Đang cầm cà chua mà cần lấy hàng: ném đi cho trống tay (cà chua chặn pick).
    if unit.has_egg && need {
        if rules::can_throw_egg(state, unit) {
            for d in Dir::all() {
                if egg_throw_safe(state, unit.pos(), d) {
                    return Some(Action::Throw(d));
                }
            }
        } else if rules::is_safe_lane(state, unit.pos()) {
            // Làn an toàn không ném được: lùi vào lối đi rồi ném.
            return Some(Action::Move(Dir::Up));
        }
    }

    let carrying = rules::basket_count(unit);

    if need
        && !unit.has_egg
        && carrying < cfg.basket_max
        && let Some(a) = fetch(state, cfg, world, flood, unit)
    {
        return Some(a);
    }

    if carrying > 0
        && let Some(a) = deliver(state, world, flood, unit)
    {
        return Some(a);
    }

    // Rảnh: không đứng chắn ô giao hàng trong khu thu ngân.
    if rules::in_checkout(state, unit.pos()) {
        return Some(Action::Move(Dir::Up));
    }
    Some(Action::Stay)
}

/// Pick nếu đang sát kệ cần, không thì đi tới ô đứng gần nhất của kệ cần.
fn fetch(state: &State, cfg: &Config, world: &World, flood: &Flood, unit: &Unit) -> Option<Action> {
    let here = unit.pos();

    for d in Dir::all() {
        let (dx, dy) = d.delta();
        let t = Pos::new(here.x + dx, here.y + dy);
        let is_goods = state
            .shelves
            .iter()
            .any(|s| s.x == t.x && s.y == t.y && !s.egg);
        if is_goods && rules::can_pick(state, cfg, unit, t) {
            return Some(Action::Pick(d));
        }
    }

    let stands = state
        .shelves
        .iter()
        .filter(|s| !s.egg && s.stock > 0 && !s.busy && rules::remaining_need(state, &s.kind) > 0)
        .flat_map(|s| {
            let penalty = if s.sale { SALE_PENALTY } else { 0 };
            Dir::all().into_iter().map(move |d| {
                let (dx, dy) = d.delta();
                let n = Pos::new(s.x + dx, s.y + dy);
                (n, penalty)
            })
        })
        .filter(|(n, _)| world.walkable(*n));

    let (_, stand) = cheapest(flood, stands)?;
    go_or_stay(flood, here, stand)
}

/// Mang hàng xuống ô ngay trái/phải Thu ngân đang giữ đơn.
fn deliver(state: &State, world: &World, flood: &Flood, unit: &Unit) -> Option<Action> {
    let cells = state
        .my_units()
        .filter(|m| m.role == "manager" && m.order.is_some())
        .flat_map(|m| [Pos::new(m.x - 1, m.y), Pos::new(m.x + 1, m.y)])
        .filter(|p| world.walkable(*p))
        .map(|p| (p, 0));
    let (_, target) = cheapest(flood, cells)?;
    if target == unit.pos() {
        return None;
    }
    flood.first_step(target).map(Action::Move)
}

// ---------------------------------------------------------------------------
// Bảo vệ
// ---------------------------------------------------------------------------

fn guard(state: &State, cfg: &Config, world: &World, flood: &Flood, unit: &Unit) -> Option<Action> {
    let here = unit.pos();

    // Đang bê thùng: mang vào kho (+0,5$).
    if unit.carrying_box {
        let (_, kho) = cheapest(flood, state.kho.cells().map(|p| (p, 0)))?;
        return go_or_stay(flood, here, kho);
    }

    // SPEED tăng tốc vĩnh viễn cho cả đội; giá trị lớn nhất ở đầu trận.
    if state.ticks_left > cfg.match_ticks / 3
        && let Some((cost, target)) = cheapest(
            flood,
            state
                .robots
                .iter()
                .filter(|robot| robot.item == "SPEED")
                .map(|robot| (Pos::new(robot.x, robot.y), 0)),
        )
        && cost <= SPEED_CHASE_COST
    {
        return go_or_stay(flood, here, target);
    }

    // Kẻ trộm gần: +3$ (bằng 1,5 đơn), đứng cùng ô là bắt được.
    if let Some((d, spot)) = cheapest(flood, world.thieves.iter().map(|p| (*p, 0)))
        && d <= THIEF_CHASE_COST
    {
        return go_or_stay(flood, here, spot);
    }

    // Tiền rơi đáng giá gấp đôi một thùng, nhưng không nên đi vòng xa để nhặt.
    if let Some((cost, coin)) = cheapest(
        flood,
        state.coins.iter().map(|coin| (Pos::new(coin.x, coin.y), 0)),
    ) && cost <= COIN_CHASE_COST
    {
        return go_or_stay(flood, here, coin);
    }

    // Đang sát thùng: nhấc.
    for d in Dir::all() {
        let (dx, dy) = d.delta();
        if world.cell(Pos::new(here.x + dx, here.y + dy)) == Cell::Box {
            return Some(Action::Lift(d));
        }
    }

    // Đi tới ô đứng gần nhất cạnh một thùng.
    let stands = (0..world.height)
        .flat_map(|y| (0..world.width).map(move |x| Pos::new(x, y)))
        .filter(|p| world.cell(*p) == Cell::Box)
        .flat_map(|b| {
            Dir::all().into_iter().map(move |d| {
                let (dx, dy) = d.delta();
                (Pos::new(b.x + dx, b.y + dy), 0)
            })
        })
        .filter(|(n, _)| world.walkable(*n) && world.cell(*n) != Cell::Box);
    match cheapest(flood, stands) {
        Some((_, stand)) => go_or_stay(flood, here, stand),
        None => Some(Action::Stay),
    }
}
