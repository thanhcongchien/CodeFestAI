//! Thông số luật do server gửi trong `welcome` và mỗi `start`.
//!
//! KHÔNG hardcode các giá trị này ở nơi khác — luôn đọc từ `Config` nhận được
//! lúc đăng nhập, vì BTC có thể chỉnh sửa trước giải.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub map_id: String,
    pub map_name: String,
    pub theme: String,
    pub theme_name: String,

    pub tick_ms: u32,
    pub match_ticks: u32,

    pub start_move_delay: f64,
    pub speed_bonus: f64,
    pub speed_max_stacks: u32,
    pub carry_box_penalty: f64,

    pub min_bill: u32,
    pub max_bill: u32,
    pub item_price_cents: u32,

    pub take_order_ticks: u32,
    pub call_customer_ticks: u32,
    pub cancel_lock_ticks: u32,
    pub pick_ticks: u32,
    pub refill_ticks: u32,
    pub pack_ticks: u32,
    pub basket_max: u32,

    pub sale_every_ticks: u32,
    pub escalator_against: u32,
    pub cancel_penalty: f64,
    pub patience_min: u32,
    pub patience_max: u32,

    pub role_max: RoleMax,
    pub field_max: u32,
    pub start_cents: u32,
    pub win_cents: u32,
    pub hire_cost: u32,
    pub recycle_value: f64,

    pub box_throw_range: Option<u32>,
    pub box_range_start: u32,
    pub box_range_every_ticks: u32,
    pub box_speed: u32,
    pub box_every_ticks: u32,
    pub max_boxes: u32,

    pub egg_pick_ticks: u32,
    pub egg_refill_ticks: u32,
    pub egg_reload_ticks: u32,
    pub egg_splash_start: u32,
    pub egg_splash_every_ticks: u32,

    pub cart_reload_ticks: u32,
    pub cart_knock: u32,
    pub cart_stun_ticks: u32,
    pub lift_ticks: u32,

    pub stun_ticks: u32,
    pub spawn_immune_ticks: u32,

    pub attack_charge_ticks: u32,
    pub attack_max_charges: u32,
    pub attack_gap_ticks: u32,
    pub attack_fine: u32,
    pub kill_reward: u32,

    pub robot_every_ticks: u32,
    pub robot_items: RobotItems,
    pub invis_ticks: u32,
    pub zap_ticks: u32,
    pub zap_radius: u32,
    pub shield_ticks: u32,

    pub trap_every_ticks: u32,
    pub trap_arm_ticks: u32,
    pub trap_life_ticks: u32,
    pub trap_min_gap: u32,
    pub trap_throw_range: u32,
    pub blast_fire_ticks: u32,
    pub power_max: u32,
    pub power_blink_ticks: u32,

    pub leak_mode: bool,
    pub leak_min_per_min: u32,
    pub leak_max_per_min: u32,
    pub leak_ticks: u32,
    pub leak_stun_ticks: u32,

    pub blackout_mode: bool,
    pub blackout_count: u32,
    pub blackout_min_ticks: u32,
    pub blackout_max_ticks: u32,
    pub vision_radius: u32,
    pub flashlight_range: u32,

    pub zone_mode: bool,
    pub zone_start_ticks_left: u32,
    pub zone_every_ticks: u32,

    pub director_at_ticks_left: u32,
    pub director_move_ticks: u32,
    pub director_coins_min: u32,
    pub director_coins_max: u32,

    pub elevator_ticks: u32,
    pub elevator_door_ticks: u32,
    pub elevator_door_hold_ticks: u32,
    pub elevator_door_close_ticks: u32,

    pub thief_life_ticks: u32,
    pub thief_move_delay: u32,
    pub thief_reward: u32,

    pub customer_arrive_ticks: u32,
    pub drop_ticks: u32,
    pub restock_below_items: u32,
    pub restock_count: u32,
    pub goods_fill: f64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RoleMax {
    pub manager: u32,
    pub staff: u32,
    pub guard: u32,
}

/// Tỉ lệ phần trăm vật phẩm robot mang theo.
/// JSON dùng khoá viết hoa, nên phải rename từng field.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RobotItems {
    #[serde(rename = "SPEED")]
    pub speed: u32,
    #[serde(rename = "SHIELD")]
    pub shield: u32,
    #[serde(rename = "INVIS")]
    pub invis: u32,
    #[serde(rename = "ZAP")]
    pub zap: u32,
}

impl Config {
    /// Số tick mỗi bước, tính từ tốc độ gốc và số lon tăng lực của đội.
    pub fn move_delay_for(&self, speed_level: u32) -> f64 {
        let stacks = speed_level.min(self.speed_max_stacks) as f64;
        self.start_move_delay / (1.0 + self.speed_bonus * stacks)
    }
}

/// Đổi **cents** sang đô la. Chỉ dùng cho các trường thực sự là cents
/// (`itemPriceCents`, `winCents`, `startCents`…).
///
/// LƯU Ý: `teams[].money` / `revenue` server gửi thẳng bằng **đô la nguyên**
/// (3, 4, 5), KHÔNG phải cents — đừng chia 100 cho các trường đó.
pub fn to_dollars(cents: i64) -> f64 {
    cents as f64 / 100.0
}
