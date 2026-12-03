//! Layer 3 — Quyết định: Behavior Tree selector + Utility AI.
//!
//! Cấu trúc là **Behavior Tree** dạng selector (chạy nhánh đầu tiên thành công),
//! đúng như mô hình `bonsai-bt` / `piston-ai_behavior`:
//!
//! ```text
//! Selector
//! ├─ stunned / đang thao tác → STAY             (phản xạ cứng)
//! ├─ đứng ô chết → thoát hiểm                    (phản xạ cứng)
//! ├─ Hunt + đòn hợp lệ → đánh                    (cơ hội tức thời)
//! ├─ vòng kinh tế / thuê lại / rescue → hành động vai trò
//! └─ Utility AI → fallback khi không có mục tiêu
//! ```
//!
//! Các nhánh ưu tiên bảo toàn hành động có tiến độ; Utility AI xử lý phần
//! không có mục tiêu kinh tế hoặc chiến thuật rõ ràng.

use serde::Serialize;

use crate::actions::{Action, Commands, Dir};
use crate::config::Config;
use crate::history::History;
use crate::order_loop;
use crate::pathfind::{AStar, BASE_COST, CostMap, Flood, IMPASSABLE};
use crate::protocol::{Pos, State, Unit};
use crate::strategy::{Arbiter, Mode};
use crate::utility::{self, Ctx};
use crate::world::World;

const MOVE_FAILURES_BEFORE_AVOID: u8 = 2;
const TEMP_BLOCKED_TICKS: u32 = 20;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StuckEvent {
    pub tick: u32,
    pub unit: String,
    pub from: Pos,
    pub target: Pos,
    pub direction: &'static str,
    pub failures: u8,
    pub target_unknown: bool,
}

#[derive(Clone, Copy)]
struct PendingMove {
    tick: u32,
    from: Pos,
    target: Pos,
    direction: Dir,
}

#[derive(Default)]
struct MovementTrack {
    name: String,
    pending: Option<PendingMove>,
    failed_target: Pos,
    failures: u8,
}

/// Toàn bộ trạng thái tái sử dụng giữa các tick.
pub struct Brain {
    pub world: World,
    pub costs: CostMap,
    pub a_star: AStar,
    pub flood: Flood,
    pub history: History,
    pub arbiter: Arbiter,
    /// Buffer cho Utility AI — tái sử dụng, không cấp phát mỗi tick.
    action_buf: Vec<Action>,
    movement_tracks: Vec<MovementTrack>,
    stuck_events: Vec<StuckEvent>,
}

impl Default for Brain {
    fn default() -> Self {
        Self::new()
    }
}

impl Brain {
    pub fn new() -> Self {
        Self {
            world: World::new(),
            costs: CostMap::new(),
            a_star: AStar::new(1.25),
            flood: Flood::new(),
            history: History::new(),
            arbiter: Arbiter::default(),
            action_buf: Vec::with_capacity(32),
            movement_tracks: Vec::with_capacity(5),
            stuck_events: Vec::with_capacity(2),
        }
    }

    pub fn reset_match(&mut self) {
        self.world = World::new();
        self.costs = CostMap::new();
        self.a_star = AStar::new(1.25);
        self.flood = Flood::new();
        self.history.reset();
        self.arbiter = Arbiter::default();
        self.action_buf.clear();
        self.movement_tracks.clear();
        self.stuck_events.clear();
    }

    pub fn predicted_enemy_positions(&self) -> impl Iterator<Item = Pos> + '_ {
        self.history.predicted_next()
    }

    pub fn stuck_events(&self) -> &[StuckEvent] {
        &self.stuck_events
    }

    pub fn clear_pending_moves(&mut self) {
        for track in &mut self.movement_tracks {
            track.pending = None;
            track.failures = 0;
        }
    }

    /// Chạy chuỗi quyết định cho một tick (selector BT + utility AI).
    pub fn think(&mut self, state: &State, cfg: &Config, cmds: &mut Commands) {
        self.world.rebuild(state, cfg.box_speed);
        self.reconcile_movement(state);
        self.history.record(state);

        let mode = self.arbiter.update_with(state, cfg);
        self.build_cost_map(state, cfg);

        for unit in state.my_units() {
            let action = self.select_action(state, cfg, mode, unit);
            let ctx = Ctx {
                state,
                world: &self.world,
                cfg,
                mode,
                history: &self.history,
            };
            let moved = apply(&ctx, unit, action, cmds);
            self.record_movement_intent(state, unit, moved);
        }
    }

    fn reconcile_movement(&mut self, state: &State) {
        self.stuck_events.clear();
        for track in &mut self.movement_tracks {
            let Some(pending) = track.pending.take() else {
                continue;
            };
            let Some(unit) = state.unit(&track.name) else {
                track.failures = 0;
                continue;
            };

            let consecutive_tick = state.tick == pending.tick.saturating_add(1);
            let no_progress = consecutive_tick
                && unit.pos() == pending.from
                && unit.move_cooldown <= 0.01
                && unit.stunned == 0
                && !unit.shocked
                && unit.picking.is_none()
                && unit.lifting.is_none()
                && unit.riding.is_none();

            if !no_progress {
                track.failures = 0;
                continue;
            }

            if track.failed_target == pending.target {
                track.failures = track.failures.saturating_add(1);
            } else {
                track.failed_target = pending.target;
                track.failures = 1;
            }

            if track.failures >= MOVE_FAILURES_BEFORE_AVOID {
                let until = state.tick.saturating_add(TEMP_BLOCKED_TICKS);
                self.world.mark_temporarily_blocked(pending.target, until);
                self.stuck_events.push(StuckEvent {
                    tick: state.tick,
                    unit: track.name.clone(),
                    from: pending.from,
                    target: pending.target,
                    direction: pending.direction.as_str(),
                    failures: track.failures,
                    target_unknown: self.world.cell(pending.target) == crate::world::Cell::Unknown
                        || self.world.is_unseen(pending.target),
                });
                track.failures = 0;
            }
        }
    }

    fn record_movement_intent(&mut self, state: &State, unit: &Unit, direction: Option<Dir>) {
        let track_index = self
            .movement_tracks
            .iter()
            .position(|track| track.name == unit.name);
        let index = match track_index {
            Some(index) => index,
            None => {
                self.movement_tracks.push(MovementTrack {
                    name: unit.name.clone(),
                    ..MovementTrack::default()
                });
                self.movement_tracks.len() - 1
            }
        };
        let track = &mut self.movement_tracks[index];
        let eligible = unit.move_cooldown <= 0.01
            && unit.stunned == 0
            && !unit.shocked
            && unit.picking.is_none()
            && unit.lifting.is_none()
            && unit.riding.is_none();

        track.pending = direction
            .filter(|direction| !direction.is_stay() && eligible)
            .map(|direction| {
                let (dx, dy) = direction.delta();
                PendingMove {
                    tick: state.tick,
                    from: unit.pos(),
                    target: Pos::new(unit.x + dx, unit.y + dy),
                    direction,
                }
            });
        if track.pending.is_none() {
            track.failures = 0;
        }
    }

    /// Behavior Tree selector cho một nhân vật.
    fn select_action(&mut self, state: &State, cfg: &Config, mode: Mode, unit: &Unit) -> Action {
        // Nhánh 1: đang choáng → đứng yên (không làm gì được).
        if unit.stunned > 0 {
            return Action::Stay;
        }

        // Nhánh 2: ô sắp bị đánh trúng hoặc sắp bị bo → thoát hiểm trước.
        let here = unit.pos();
        let urgent_zone = state.zone.warn
            && self
                .world
                .is_next_zone_ring(here, state.zone.level, state.zones.store_max_y);
        if (self.world.is_danger(here)
            || self.world.is_closing(here)
            || urgent_zone
            || (!self.world.walkable(here) && unit.in_elevator.is_none()))
            && let Some(dir) =
                escape_step(state, cfg, &self.world, &self.costs, &mut self.flood, unit)
        {
            return Action::Move(dir);
        }

        // Nhánh 3: đang lấy hàng / nhấc thùng → đứng yên nếu không nguy hiểm.
        // Rời ô sẽ huỷ thao tác, nhưng vẫn tốt hơn để nhân vật bị loại.
        if unit.picking.is_some() || unit.lifting.is_some() {
            return Action::Stay;
        }

        // Nhánh 4: ưu tiên đòn đánh chắc chắn khi Hunt, nhưng không bỏ vòng
        // kiếm tiền chỉ vì đối thủ đang gần mốc thắng.
        if mode == Mode::Hunt {
            let ctx = Ctx {
                state,
                world: &self.world,
                cfg,
                mode,
                history: &self.history,
            };
            if let Some(action) = utility::immediate_combat(&ctx, unit) {
                return action;
            }
        }

        if let Some(action) =
            order_loop::plan(state, cfg, &self.world, &self.costs, &mut self.flood, unit)
        {
            return action;
        }

        // Nhánh 5: Utility AI — chấm điểm mọi ứng viên, chọn cao nhất.
        let ctx = Ctx {
            state,
            world: &self.world,
            cfg,
            mode,
            history: &self.history,
        };
        utility::best_action(&ctx, unit, &mut self.action_buf)
    }

    // -----------------------------------------------------------------------
    // Cost map — nối THUẬT TOÁN với LUẬT GAME
    // -----------------------------------------------------------------------

    fn build_cost_map(&mut self, state: &State, _cfg: &Config) {
        self.costs.reset(&self.world);
        let w = self.world.width;
        let h = self.world.height;

        // Nguy hiểm chết người.
        for y in 0..h {
            for x in 0..w {
                let p = Pos::new(x, y);
                if self.costs.at(p) == IMPASSABLE {
                    continue;
                }
                if self.world.is_closing(p) {
                    self.costs.block(p);
                } else if self.world.is_danger(p) {
                    self.costs.set(p, IMPASSABLE - 1);
                }
            }
        }

        // === THANG MÁY HỘP: cấm đi qua ===
        // Ô `E` walkable nhưng bước vào là bị dịch sang hộp đối diện, làm bot
        // "teleport" nửa bản đồ và mất mục tiêu. Không dùng trừ khi thật cần.
        for e in &state.elevators {
            if e.active {
                self.costs.block(e.a);
                self.costs.block(e.b);
            }
        }

        // Áp lực đối thủ + dự đoán 1 bước.
        for e in state.units.iter().filter(|u| u.team != state.you) {
            let ep = e.pos();
            self.costs.add(ep, BASE_COST * 6);
            for d in Dir::all() {
                let (dx, dy) = d.delta();
                self.costs
                    .add(Pos::new(ep.x + dx, ep.y + dy), BASE_COST * 2);
            }
        }
        for p in self.history.predicted_next() {
            self.costs.add(p, BASE_COST * 4);
        }

        // Tia bắn của địch.
        for e in state.units.iter().filter(|u| u.team != state.you) {
            if e.has_egg {
                self.penalize_line(e.pos(), BASE_COST * 3, 8, w, h);
            }
            if e.carrying_box {
                self.penalize_line(e.pos(), BASE_COST, state.box_range as i32, w, h);
            }
        }

        // Làn an toàn rẻ.
        let safe_y = state.zones.store_max_y;
        for x in 0..w {
            self.costs.discount(Pos::new(x, safe_y), BASE_COST / 2);
        }

        // Ô cạnh hàng cần / đồng tiền rẻ.
        for shelf in &state.shelves {
            if shelf.stock == 0 || shelf.egg {
                continue;
            }
            let p = Pos::new(shelf.x, shelf.y);
            for d in Dir::all() {
                let (dx, dy) = d.delta();
                self.costs
                    .discount(Pos::new(p.x + dx, p.y + dy), BASE_COST / 3);
            }
        }
        for coin in &state.coins {
            self.costs.discount(Pos::new(coin.x, coin.y), BASE_COST / 2);
        }
    }

    fn penalize_line(&mut self, from: Pos, cost: u16, range: i32, w: i32, h: i32) {
        for d in Dir::all() {
            let (dx, dy) = d.delta();
            for k in 1..=range {
                let p = Pos::new(from.x + dx * k, from.y + dy * k);
                if p.x < 0 || p.y < 0 || p.x >= w || p.y >= h {
                    break;
                }
                if self.costs.at(p) == IMPASSABLE {
                    break;
                }
                self.costs.add(p, cost);
            }
        }
    }
}

/// Thoát hiểm: trả hướng ra ô an toàn.
fn escape_step(
    state: &State,
    cfg: &Config,
    world: &World,
    costs: &CostMap,
    flood: &mut Flood,
    unit: &Unit,
) -> Option<Dir> {
    let here = unit.pos();
    let rescue = state
        .me()
        .map(|me| crate::rules::in_rescue(state, cfg, me))
        .unwrap_or(false);
    flood.run(costs, here, &|p| {
        order_loop::cell_blocked(state, world, unit, rescue, p)
    });

    let evacuating_zone =
        state.zone.warn && world.is_next_zone_ring(here, state.zone.level, state.zones.store_max_y);
    let mut best: Option<(u32, Pos)> = None;
    for y in 0..world.height {
        for x in 0..world.width {
            let target = Pos::new(x, y);
            if !world.safe(target) || !world.free_for(target) {
                continue;
            }
            if evacuating_zone
                && target.y != state.zones.store_max_y
                && (target.x <= state.zone.level as i32 + 1
                    || target.x >= world.width - 2 - state.zone.level as i32
                    || target.y <= state.zone.level as i32 + 1)
            {
                continue;
            }
            let Some(distance) = flood.dist(target) else {
                continue;
            };
            if distance == 0 {
                continue;
            }
            if best.is_none_or(|(best_distance, _)| distance < best_distance) {
                best = Some((distance, target));
            }
        }
    }
    best.and_then(|(_, target)| flood.first_step(target))
}

/// Chuyển `Action` thành lệnh thực, ghi vào `Commands`. Guardrail chạy ở đây.
fn apply(ctx: &Ctx, unit: &Unit, a: Action, cmds: &mut Commands) -> Option<Dir> {
    match a {
        Action::Move(dir) => {
            let safe_dir = crate::guard::sanitize(ctx.state, ctx.world, unit, dir);
            cmds.move_dir(&unit.name, safe_dir);
            (!safe_dir.is_stay()).then_some(safe_dir)
        }
        // Với hành động không phải di chuyển, guardrail không đổi hướng
        // nhưng vẫn đảm bảo không gửi lệnh tự sát rõ ràng.
        Action::Pick(dir) => {
            let (dx, dy) = dir.delta();
            let t = Pos::new(unit.x + dx, unit.y + dy);
            if crate::rules::can_pick(ctx.state, ctx.cfg, unit, t) {
                cmds.pick(&unit.name, dir);
            } else {
                cmds.stay(&unit.name);
            }
            None
        }
        Action::Lift(dir) => {
            cmds.lift(&unit.name, dir);
            None
        }
        Action::Throw(dir) => {
            cmds.throw(&unit.name, dir);
            None
        }
        Action::Push(dir) => {
            cmds.push(&unit.name, dir);
            None
        }
        Action::TrapHere => {
            cmds.trap_here(&unit.name);
            None
        }
        Action::ThrowTrap(dir, dist) => {
            cmds.throw_trap(&unit.name, dir, Some(dist));
            None
        }
        Action::Punch(dir) => {
            cmds.punch(&unit.name, dir);
            None
        }
        Action::Hire(role) => {
            cmds.hire(&unit.name, role);
            None
        }
        Action::Cancel => {
            cmds.cancel(&unit.name);
            None
        }
        Action::Stay => {
            cmds.stay(&unit.name);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_failed_move_marks_unknown_target_and_emits_trace() {
        let mut state = State {
            width: 8,
            height: 7,
            map: vec!["........".into(); 7],
            status: "running".into(),
            you: 1,
            ..Default::default()
        };
        state.zones.store_max_y = 5;
        let mut row = vec!['.'; 8];
        row[3] = '?';
        state.map[2] = row.into_iter().collect();
        let unit = Unit {
            name: "staff".into(),
            team: 1,
            role: "staff".into(),
            x: 2,
            y: 2,
            ..Default::default()
        };
        state.units.push(unit.clone());
        let target = Pos::new(3, 2);

        let mut brain = Brain::new();
        brain.world.rebuild(&state, 2);
        brain.record_movement_intent(&state, &unit, Some(Dir::Right));

        state.tick = 1;
        brain.world.rebuild(&state, 2);
        brain.reconcile_movement(&state);
        assert!(brain.stuck_events().is_empty());
        brain.record_movement_intent(&state, &unit, Some(Dir::Right));

        state.tick = 2;
        brain.world.rebuild(&state, 2);
        brain.reconcile_movement(&state);

        assert_eq!(brain.stuck_events().len(), 1);
        assert_eq!(brain.stuck_events()[0].target, target);
        assert!(brain.stuck_events()[0].target_unknown);
        assert_eq!(brain.stuck_events()[0].failures, MOVE_FAILURES_BEFORE_AVOID);
        assert!(!brain.world.walkable(target));
    }

    #[test]
    fn skipped_state_does_not_count_as_a_failed_move() {
        let mut state = State {
            width: 8,
            height: 7,
            map: vec!["........".into(); 7],
            status: "running".into(),
            you: 1,
            ..Default::default()
        };
        state.zones.store_max_y = 5;
        let unit = Unit {
            name: "staff".into(),
            team: 1,
            role: "staff".into(),
            x: 2,
            y: 2,
            ..Default::default()
        };
        state.units.push(unit.clone());

        let mut brain = Brain::new();
        brain.world.rebuild(&state, 2);
        brain.record_movement_intent(&state, &unit, Some(Dir::Right));
        state.tick = 2;
        brain.world.rebuild(&state, 2);
        brain.reconcile_movement(&state);

        assert!(brain.stuck_events().is_empty());
        assert!(brain.world.walkable(Pos::new(3, 2)));
    }
}
