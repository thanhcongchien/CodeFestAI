//! Layer 3b — Guardrail: kiểm tra hành động cuối cùng trước khi gửi.
//!
//! Mỗi tick, sau khi tầng quyết định chọn xong lệnh, Guardrail soi lại từng
//! lệnh và **hạ cấp về fallback an toàn** nếu phát hiện:
//! - Bước vào ô sắp bị bo (5 giây cuối) — chắc chắn bị loại.
//! - Bước vào ô lửa siêu bẫy đang cháy.
//! - Bước vào ô đang có người (server sẽ bỏ lệnh, nhưng tốn nhịp).
//! - Bước ra khỏi vùng hợp lệ của vai (Thu ngân xuống sàn khi không cứu đội).
//! - Ném/đẩy từ làn an toàn (lệnh bị bỏ, mất lượt).
//!
//! Guardrail **không** cố sửa chiến thuật — nó chỉ đảm bảo lệnh gửi đi không
//! tự sát và luôn là JSON hợp lệ.

use crate::actions::{Commands, Dir};
use crate::config::Config;
use crate::protocol::{Pos, State, Unit};
use crate::rules;
use crate::world::{Cell, World};

/// Lý do một lệnh bị hạ cấp — dùng để log khi cần gỡ lỗi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Downgrade {
    None,
    /// Ô đích sắp bị bo.
    ClosingSoon,
    /// Ô đích đang cháy hoặc có điện.
    LethalCell,
    /// Ô đích nằm trên quỹ đạo thùng sắp bay qua.
    ProjectilePath,
    /// Ô bị thùng carton chắn.
    BoxObstacle,
    /// Ô đích đã có người.
    Occupied,
    /// Vai không được phép vào vùng đó.
    WrongZone,
    /// Đang bị choáng, không làm gì được.
    Stunned,
}

/// Kết quả kiểm tra một lệnh di chuyển.
pub fn check_move(state: &State, world: &World, unit: &Unit, dir: Dir) -> Result<Pos, Downgrade> {
    if unit.stunned > 0 {
        return Err(Downgrade::Stunned);
    }

    let (dx, dy) = dir.delta();
    if (dx, dy) == (0, 0) {
        return Ok(unit.pos());
    }
    let target = Pos::new(unit.x + dx, unit.y + dy);

    if world.cell(target) == Cell::Box {
        return Err(Downgrade::BoxObstacle);
    }

    // Biên / vật cản cứng.
    if !world.walkable(target) {
        return Err(Downgrade::WrongZone);
    }

    if world.cell(target) == Cell::Kho && (unit.role != "guard" || !unit.carrying_box) {
        return Err(Downgrade::WrongZone);
    }

    // Sắp bị bo: chắc chắn bị loại nếu đứng lại.
    if rules::is_closing_soon(world, target) {
        return Err(Downgrade::ClosingSoon);
    }

    if world.is_projectile_danger(target) {
        return Err(Downgrade::ProjectilePath);
    }

    // Lửa / điện.
    if rules::is_lethal(state, world, unit, target) {
        return Err(Downgrade::LethalCell);
    }

    // Ô đã có người: server bỏ lệnh, tốn nhịp.
    if !world.free_for(target) {
        return Err(Downgrade::Occupied);
    }

    // Ranh giới vai.
    match unit.role.as_str() {
        "manager" => {
            // Thu ngân chỉ xuống sàn khi cứu đội.
            let rescue = state
                .me()
                .map(|me| rules::in_rescue(state, &Config::default(), me))
                .unwrap_or(false);
            if rules::in_store(state, target) && !rescue {
                return Err(Downgrade::WrongZone);
            }
        }
        _ => {
            // Nhân viên/Bảo vệ chỉ ở khu siêu thị (trừ 2 ô giao hàng cạnh Thu ngân).
            if rules::in_checkout(state, target) {
                let handoff = state
                    .my_units()
                    .any(|u| u.role == "manager" && rules::is_handoff_cell(u, target));
                if !handoff {
                    return Err(Downgrade::WrongZone);
                }
            }
        }
    }

    Ok(target)
}

/// Soi toàn bộ lệnh của một tick. Trả về lệnh đã an toàn hoá.
///
/// Chiến lược hạ cấp: thử hướng mong muốn → nếu bị chặn thì thử các hướng còn
/// lại theo thứ tự ưu tiên → cuối cùng là `STAY`.
pub fn sanitize(state: &State, world: &World, unit: &Unit, desired: Dir) -> Dir {
    if check_move(state, world, unit, desired).is_ok() {
        return desired;
    }

    // Thử hướng khác: ưu tiên hướng xa nguy hiểm hiện tại nhất.
    let here = unit.pos();
    let in_danger = world.is_danger(here) || world.is_closing(here);

    let mut best: Option<(i32, Dir)> = None;
    for d in Dir::all() {
        if check_move(state, world, unit, d).is_err() {
            continue;
        }
        let (dx, dy) = d.delta();
        let next = Pos::new(here.x + dx, here.y + dy);

        // Ưu tiên ô an toàn; nếu đang nguy hiểm thì càng xa càng tốt.
        let mut score = 0;
        if world.safe(next) {
            score += 10;
        }
        if in_danger {
            // Ưu tiên thoát khỏi ô nguy hiểm hiện tại.
            score += 5;
        }
        if let Some((b, _)) = best
            && score <= b
        {
            continue;
        }
        best = Some((score, d));
    }

    match best {
        Some((_, d)) => d,
        None => Dir::Stay,
    }
}

/// Ghi đè lệnh của một nhân vật thành `STAY` nếu lệnh hiện tại không an toàn.
///
/// `Commands` không cho đọc lại giá trị đã set, nên tầng quyết định gọi
/// `sanitize()` **trước** khi ghi lệnh. Hàm này chỉ dùng như chốt chặn cuối.
pub fn enforce_stay(cmds: &mut Commands, unit_name: &str) {
    cmds.stay(unit_name);
}
