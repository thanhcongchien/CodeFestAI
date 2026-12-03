//! Chọn crate AI — quyết định dựa trên dữ liệu thật từ arewegameyet.rs + crates.io.
//!
//! | Crate | Deps thực tế | Phán quyết |
//! |---|---|---|
//! | `pathfinding` 4.16 | indexmap, rustc-hash, thiserror, num-traits, integer-sqrt, deprecate-until — thuần Rust | **Dùng được**, dự phòng |
//! | `big-brain` 0.22 | **`bevy ^0.15` không optional** | **Loại** — kéo cả engine game |
//! | `bonsai-bt` 0.14 | petgraph/serde/serde_json/tungstenite đều **optional** | Dùng được nhưng thừa |
//! | `npc-engine-core` 0.1 | downcast-rs, log, ordered-float, rand, rand_chacha, serde | Loại ở giai đoạn này |
//! | `navmesh` 0.12 | ngừng 2022, thiết kế cho NavMesh 3D | Không khớp |
//! | `steering` 0.1 | 24 star, ngừng 2018 | Không khớp |
//! | `graco` 0.1 | 3 star, ngừng 2021 | Không khớp |
//! | `piston-ai_behavior` 0.33 | ngừng 2023 | Không khớp |
//! | `chess-engine` 0.1 | domain cờ vua | Không khớp |
//!
//! Vì sao tự viết A* thay vì dùng `pathfinding`:
//! - Lưới chỉ 525 ô, A* của ta ~150 dòng, zero dependency.
//! - Ta cần kiểm soát chính xác hàm cost (gắn với luật: lửa, bẫy, làn an toàn).
//! - Tránh rủi ro chuỗi dependency khi mang sang máy thi LAN.
//!
//! Vì sao **không** MCTS (`npc-engine-core`):
//! - Tick 100 ms, đã tốn phần lớn cho parse 50–80 KB.
//! - Trò chơi có cấu trúc economy đơn giản (đơn +2$, kill +1$) — heuristic
//!   tốt hơn MCTS nông trên cùng ngân sách thời gian.
//!
//! Vì sao **không** Behavior Tree (`bonsai-bt`):
//! - Chuỗi ưu tiên chỉ có 5 nhánh (thoát hiểm → đơn → tấn công → farm → thuê).
//!   `match` lồng nhau đọc rõ hơn và không tốn dependency.

use crate::config::Config;
use crate::protocol::State;

// ---------------------------------------------------------------------------
// Trọng số lấy TRỰC TIẾP từ luật thắng-thua, không phải con số tuỳ ý
// ---------------------------------------------------------------------------

/// Giá trị một đơn hàng hoàn thành (mỗi khách đúng 1 món, `itemPriceCents` = 200).
pub fn order_value(cfg: &Config) -> i32 {
    cfg.item_price_cents as i32 / 100
}

/// Giá trị hạ gục một người đối thủ (`killRewardCents` = 100).
pub fn kill_value(cfg: &Config) -> i32 {
    cfg.kill_reward as i32
}

/// Giá trị cất một thùng vào kho (`recycleValue` = 0.5$).
pub fn box_value(cfg: &Config) -> f32 {
    cfg.recycle_value as f32
}

/// Giá trị bắt kẻ trộm (`thiefReward` = 3$).
pub fn thief_value(cfg: &Config) -> i32 {
    cfg.thief_reward as i32
}

/// Trọng số tương đối **ăn thịt so với ăn cỏ**.
///
/// Luật: đơn +2$, kill +1$. Nhưng kill còn **trừ 1$ đối thủ** → chênh lệch
/// thực tế là 2$ (mình +1, họ −1). Vẫn bằng một đơn. Tuy nhiên kill có
/// **rủi ro mất người** (mất 3$ thuê lại + mất thời gian) nên chỉ nên làm
/// khi có lợi thế rõ.
///
/// Kết luận: farm là mặc định, hunt chỉ khi đã dẫn hoặc khi đối thủ sắp chạm 99$.
pub fn hunt_weight(cfg: &Config, state: &State) -> f32 {
    let Some(me) = state.me() else { return 0.0 };
    let Some(opp) = state.opponent() else {
        return 0.0;
    };

    // Tỉ lệ giá trị kill so với đơn, có tính chênh lệch tiền của đối thủ.
    let swing = (kill_value(cfg) + 1) as f32; // +1 mình, −1 họ
    let farm = order_value(cfg) as f32;
    let mut w = swing / farm; // = 1.0 với luật hiện tại

    // Đối thủ sắp thắng → phải cản, kể cả hi sinh.
    // `win_cents` là cents, `money` là dollar → đổi về cùng đơn vị.
    let win_dollars = cfg.win_cents as f64 / 100.0;
    let order_dollars = cfg.item_price_cents as f64 / 100.0;
    let lead_needed = win_dollars - opp.money;
    if lead_needed < order_dollars * 8.0 {
        w *= 2.0;
    }
    // Đang dẫn xa → không cần liều.
    if me.money > opp.money + order_dollars * 10.0 {
        w *= 0.3;
    }
    // Mất người đang nhiều hơn đối thủ → yếu thế, giảm hung hăng.
    if me.lost > opp.lost {
        w *= 0.5;
    }
    // Có giáp → an toàn để ép.
    if me.shield_in > 0 {
        w *= 1.5;
    }
    w
}

/// Trọng số phòng thủ: tăng khi sắp hết giờ và đang dẫn.
pub fn defend_weight(cfg: &Config, state: &State) -> f32 {
    let Some(me) = state.me() else { return 0.0 };
    let Some(opp) = state.opponent() else {
        return 0.0;
    };

    let ticks_left = state.ticks_left as f32;
    let match_len = cfg.match_ticks as f32;
    let progress = 1.0 - (ticks_left / match_len).clamp(0.0, 1.0);

    let mut w = progress * progress; // càng cuối càng quan trọng
    if me.money > opp.money {
        w *= 1.5;
    } else {
        w *= 0.2; // đang thua thì phải tấn công, không thủ
    }
    // Bị bo chặt thì thủ kém hiệu quả hơn.
    if state.zone.warn {
        w *= 0.7;
    }
    w
}

/// Trọng số farm — luôn là nền tảng.
pub fn farm_weight(cfg: &Config, state: &State) -> f32 {
    let Some(me) = state.me() else { return 1.0 };
    let mut w = 1.0;

    // Đang dẫn → farm tiếp là đúng.
    if let Some(opp) = state.opponent()
        && me.money > opp.money
    {
        w *= 1.2;
    }
    // Sân còn nhiều hàng → farm hiệu quả.
    let goods = state.shelves.iter().filter(|s| s.stock > 0).count() as f32;
    let density = goods / 60.0;
    w *= 0.6 + density.clamp(0.0, 1.0) * 0.8;

    // Sắp chạm mốc thắng → dồn farm.
    let to_win = cfg.win_cents as f64 / 100.0 - me.money;
    if to_win < (cfg.item_price_cents as f64 / 100.0) * 5.0 {
        w *= 2.0;
    }
    w
}

// ---------------------------------------------------------------------------
// Vùng nổ cà chua — để không tự sát khi ném
// ---------------------------------------------------------------------------

/// Độ rộng vùng nổ cà chua hiện tại (tính cả ô tâm).
///
/// Luật: đầu trận 3 ô, cứ `eggSplashEveryTicks` (600 tick = 1 phút) mỗi đầu
/// dài thêm 1 ô, không có tối đa: 05:00 → 3, 04:00 → 5, 03:00 → 7, 02:00 → 9,
/// 01:00 → 11.
pub fn egg_splash_width(cfg: &Config, state: &State) -> i32 {
    let elapsed = cfg.match_ticks.saturating_sub(state.ticks_left);
    let steps = (elapsed / cfg.egg_splash_every_ticks.max(1)) as i32;
    cfg.egg_splash_start as i32 + steps * 2
}

/// Các ô sẽ trúng khi cà chua nổ tại `impact`, bay theo `dir`.
///
/// Vùng nổ vuông góc hướng bay, tâm là ô cuối cà chua tới được, mỗi bên lan
/// tới khi gặp vật cản thì dừng.
pub fn egg_splash_cells(
    state: &State,
    cfg: &Config,
    impact: crate::protocol::Pos,
    dir: (i32, i32),
    is_blocked: &dyn Fn(crate::protocol::Pos) -> bool,
) -> Vec<crate::protocol::Pos> {
    use crate::protocol::Pos;

    let width = egg_splash_width(cfg, state);
    let half = (width - 1) / 2;
    // Vuông góc với hướng bay.
    let (px, py) = (-dir.1, dir.0);

    let mut cells = Vec::with_capacity(width as usize);
    cells.push(impact); // ô tâm luôn dính

    for sign in [-1i32, 1] {
        for k in 1..=half {
            let p = Pos::new(impact.x + px * k * sign, impact.y + py * k * sign);
            if is_blocked(p) {
                break;
            }
            cells.push(p);
        }
    }
    cells
}

/// Ném cà chua theo `dir` từ `from` có an toàn cho **chính mình** và đồng đội không.
pub fn egg_throw_is_safe(
    state: &State,
    cfg: &Config,
    from: crate::protocol::Pos,
    dir: (i32, i32),
    is_blocked: &dyn Fn(crate::protocol::Pos) -> bool,
) -> bool {
    use crate::protocol::Pos;

    // Mô phỏng đường bay: 3 ô tick đầu, sau đó 2 ô/tick, tới khi gặp vật cản.
    let mut impact = from;
    let mut step = 3;
    loop {
        let next = Pos::new(impact.x + dir.0 * step, impact.y + dir.1 * step);
        if is_blocked(next) {
            break;
        }
        impact = next;
        step = 2;
        // Chặn vòng lặp vô hạn nếu map hỏng.
        if impact.dist(from) > 40 {
            break;
        }
    }

    // Vùng nổ không được chứa người nhà.
    let splash = egg_splash_cells(state, cfg, impact, dir, is_blocked);
    !splash.iter().any(|p| {
        state
            .units
            .iter()
            .any(|u| u.team == state.you && u.pos() == *p)
    })
}
