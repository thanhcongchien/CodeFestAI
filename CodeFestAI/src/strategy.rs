//! Layer 3b — Mode Arbiter: chấm điểm farm / hunt / defend.
//!
//! Điểm KHÔNG phải con số tuỳ ý — lấy từ [`crate::scoring`] mà ở đó mỗi trọng số
//! suy trực tiếp từ công thức thắng-thua trong `TAI_LIEU_LUAT_CHOI.md`:
//!
//! - Đơn hàng: **+2$** (`itemPriceCents` = 200)
//! - Hạ gục: **+1$** mình, **−1$** đối thủ → chênh lệch thực tế 2$
//! - Bắt trộm: **+3$** — món hời nhất
//! - Cất thùng: **+0.5$**
//! - Thắng: chạm 99$ trước, hoặc nhiều tiền hơn, hoặc bằng tiền thì nhiều đơn hơn
//!
//! Vì vậy **farm là mặc định**, hunt chỉ khi có lợi thế rõ hoặc đối thủ sắp thắng,
//! defend chỉ khi sắp hết giờ và đang dẫn.

use crate::protocol::State;
use crate::scoring;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Tích tiền an toàn: nhận/giao đơn, cất thùng, bắt trộm.
    Farm,
    /// Săn hạ gục: đối thủ bất lợi hoặc đứng chỗ hẹp.
    Hunt,
    /// Giữ vị thế cuối trận: không mạo hiểm, bảo toàn tiền dẫn trước.
    Defend,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Farm => "farm",
            Mode::Hunt => "hunt",
            Mode::Defend => "defend",
        }
    }
}

pub struct Arbiter {
    mode: Mode,
    /// Điểm phải vượt ngưỡng này mới đổi chế độ — chống dao động giữa 2 tick.
    hysteresis: f32,
    /// Số tick đã giữ chế độ hiện tại — chặn đổi quá sớm.
    held_ticks: u32,
}

impl Default for Arbiter {
    fn default() -> Self {
        Self {
            mode: Mode::Farm,
            hysteresis: 0.25,
            held_ticks: 0,
        }
    }
}

impl Arbiter {
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Cập nhật với `Config` thật (dùng trong `Brain::think`).
    pub fn update_with(&mut self, state: &State, cfg: &crate::config::Config) -> Mode {
        self.held_ticks = self.held_ticks.saturating_add(1);

        let scores = [
            (Mode::Farm, scoring::farm_weight(cfg, state)),
            (Mode::Hunt, scoring::hunt_weight(cfg, state)),
            (Mode::Defend, scoring::defend_weight(cfg, state)),
        ];

        let (best_mode, best_score) = scores
            .iter()
            .copied()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or((Mode::Farm, 0.0));

        let current_score = scores
            .iter()
            .find(|(m, _)| *m == self.mode)
            .map(|(_, s)| *s)
            .unwrap_or(0.0);

        if best_mode != self.mode
            && self.held_ticks >= 20
            && best_score - current_score >= self.hysteresis
        {
            self.mode = best_mode;
            self.held_ticks = 0;
        }

        self.mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn mode_starts_as_farm() {
        assert_eq!(Arbiter::default().mode(), Mode::Farm);
    }

    #[test]
    fn weights_are_rule_derived() {
        let cfg = Config {
            item_price_cents: 200,
            kill_reward: 1,
            thief_reward: 3,
            recycle_value: 0.5,
            win_cents: 9900,
            match_ticks: 3000,
            egg_splash_start: 3,
            egg_splash_every_ticks: 600,
            ..Default::default()
        };

        // Đơn = 2$, kill = 1$.
        assert_eq!(scoring::order_value(&cfg), 2);
        assert_eq!(scoring::kill_value(&cfg), 1);
        assert_eq!(scoring::thief_value(&cfg), 3);
        assert!((scoring::box_value(&cfg) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn egg_splash_grows_over_time() {
        let cfg = Config {
            match_ticks: 3000,
            egg_splash_start: 3,
            egg_splash_every_ticks: 600,
            ..Default::default()
        };
        let mut state = crate::protocol::State {
            ticks_left: 3000,
            ..Default::default()
        };
        // 05:00 → 3 ô
        assert_eq!(scoring::egg_splash_width(&cfg, &state), 3);
        // 04:00 → 5 ô
        state.ticks_left = 2400;
        assert_eq!(scoring::egg_splash_width(&cfg, &state), 5);
        // 03:00 → 7 ô
        state.ticks_left = 1800;
        assert_eq!(scoring::egg_splash_width(&cfg, &state), 7);
        // 01:00 → 11 ô
        state.ticks_left = 600;
        assert_eq!(scoring::egg_splash_width(&cfg, &state), 11);
    }
}
