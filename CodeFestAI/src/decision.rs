//! Layer 3 — Quyết định: Behavior Tree selector + Utility AI.
//!
//! Cấu trúc là **Behavior Tree** dạng selector (chạy nhánh đầu tiên thành công),
//! đúng như mô hình `bonsai-bt` / `piston-ai_behavior`:
//!
//! ```text
//! Selector
//! ├─ Sequence [stunned?] → STAY               (phản xạ cứng)
//! ├─ Sequence [đứng ô chết?] → thoát hiểm      (phản xạ cứng)
//! └─ Utility AI → chọn hành động điểm cao nhất  (đổi chiến thuật mượt)
//! ```
//!
//! Hai nhánh đầu là **phản xạ không cần chấm điểm** — đúng vai trò của BT.
//! Nhánh cuối dùng **Utility AI** (mô hình `big-brain`) để chọn hành động,
//! không còn `if/else` mệnh lệnh theo vai.

use crate::actions::{Action, Commands, Dir};
use crate::config::Config;
use crate::history::History;
use crate::pathfind::{AStar, BASE_COST, CostMap, IMPASSABLE};
use crate::protocol::{Pos, State, Unit};
use crate::strategy::{Arbiter, Mode};
use crate::utility::{self, Ctx};
use crate::world::World;

/// Toàn bộ trạng thái tái sử dụng giữa các tick.
pub struct Brain {
    pub world: World,
    pub costs: CostMap,
    pub a_star: AStar,
    pub history: History,
    pub arbiter: Arbiter,
    /// Buffer cho Utility AI — tái sử dụng, không cấp phát mỗi tick.
    action_buf: Vec<Action>,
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
            history: History::new(),
            arbiter: Arbiter::default(),
            action_buf: Vec::with_capacity(32),
        }
    }

    pub fn reset_match(&mut self) {
        self.world = World::new();
        self.costs = CostMap::new();
        self.a_star = AStar::new(1.25);
        self.history.reset();
        self.arbiter = Arbiter::default();
        self.action_buf.clear();
    }

    /// Chạy chuỗi quyết định cho một tick (selector BT + utility AI).
    pub fn think(&mut self, state: &State, cfg: &Config, cmds: &mut Commands) {
        self.world.rebuild(state);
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
            apply(&ctx, unit, action, cmds);
        }
    }

    /// Behavior Tree selector cho một nhân vật.
    fn select_action(&mut self, state: &State, cfg: &Config, mode: Mode, unit: &Unit) -> Action {
        // Nhánh 1: đang choáng → đứng yên (không làm gì được).
        if unit.stunned > 0 {
            return Action::Stay;
        }

        // Nhánh 2: đang lấy hàng / nhấc thùng → PHẢI đứng yên.
        // Luật: rời ô là huỷ lượt lấy. Utility AI không được di chuyển lúc này.
        if unit.picking.is_some() || unit.lifting.is_some() {
            return Action::Stay;
        }

        // Nhánh 3: đứng ô chết → thoát hiểm ngay, không bàn chiến thuật.
        let here = unit.pos();
        if self.world.is_danger(here) || self.world.is_closing(here) {
            let ctx = Ctx {
                state,
                world: &self.world,
                cfg,
                mode,
                history: &self.history,
            };
            if let Some(dir) = escape_step(&ctx, unit) {
                return Action::Move(dir);
            }
        }

        // Nhánh 4: Utility AI — chấm điểm mọi ứng viên, chọn cao nhất.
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
fn escape_step(ctx: &Ctx, unit: &Unit) -> Option<Dir> {
    let here = unit.pos();

    for (dir, next) in ctx.world.neighbors(here) {
        if ctx.world.safe(next) && ctx.world.free_for(next) {
            return Some(dir);
        }
    }
    ctx.world
        .neighbors(here)
        .max_by_key(|(_, p)| {
            let mut s = 0;
            if ctx.world.safe(*p) {
                s += 10;
            }
            if ctx.world.free_for(*p) {
                s += 5;
            }
            s
        })
        .map(|(d, _)| d)
}

/// Chuyển `Action` thành lệnh thực, ghi vào `Commands`. Guardrail chạy ở đây.
fn apply(ctx: &Ctx, unit: &Unit, a: Action, cmds: &mut Commands) {
    match a {
        Action::Move(dir) => {
            let safe_dir = crate::guard::sanitize(ctx.state, ctx.world, unit, dir);
            cmds.move_dir(&unit.name, safe_dir);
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
        }
        Action::Lift(dir) => cmds.lift(&unit.name, dir),
        Action::Throw(dir) => cmds.throw(&unit.name, dir),
        Action::Push(dir) => cmds.push(&unit.name, dir),
        Action::TrapHere => cmds.trap_here(&unit.name),
        Action::ThrowTrap(dir, dist) => cmds.throw_trap(&unit.name, dir, Some(dist)),
        Action::Punch(dir) => cmds.punch(&unit.name, dir),
        Action::Hire(role) => cmds.hire(&unit.name, role),
        Action::Cancel => cmds.cancel(&unit.name),
        Action::Stay => cmds.stay(&unit.name),
    }
}
