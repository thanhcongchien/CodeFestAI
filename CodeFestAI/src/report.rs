//! Output B — báo cáo batch và decision dump để tinh chỉnh trọng số.
//!
//! Hai chế độ:
//! - **Summary** (luôn bật): cuối mỗi trận in tỉ số, số đơn, kill/lost, perf.
//! - **Decision dump** (bật bằng `--dump`): ghi trạng thái + lý do chọn nước đi
//!   ở các tick then chốt (khi thua, khi mất người, khi bị loại oan) để soi lại.
//!
//! Ghi ra **stderr** và file trong `logs/` — không dùng stdout để không lẫn dữ liệu.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use crate::config::to_dollars;
use crate::protocol::State;

/// Tổng hợp một trận sau khi kết thúc.
#[derive(Debug, Clone, Default)]
pub struct MatchSummary {
    pub winner: Option<u8>,
    pub reason: String,
    pub my_money: i64,
    pub opp_money: i64,
    pub my_sales: u32,
    pub opp_sales: u32,
    pub my_kills: u32,
    pub my_lost: u32,
    pub opp_lost: u32,
    pub my_earned: i64,
    pub ticks: u32,
    pub mode_changes: u32,
}

impl MatchSummary {
    /// Có thắng không (theo đúng luật: `winner` do server xác định).
    pub fn won(&self) -> bool {
        self.winner == Some(1)
    }

    pub fn one_line(&self) -> String {
        format!(
            "{} | tien ${:.2} vs ${:.2} | don {} vs {} | kill {} mat {} | chenh ${:.2} | {} tick",
            if self.won() {
                "WIN"
            } else if self.winner.is_none() {
                "DRAW"
            } else {
                "LOSE"
            },
            to_dollars(self.my_money),
            to_dollars(self.opp_money),
            self.my_sales,
            self.opp_sales,
            self.my_kills,
            self.my_lost,
            to_dollars(self.my_earned),
            self.ticks,
        )
    }
}

/// Tổng hợp nhiều trận — dùng khi chạy batch với `tournament.js`.
#[derive(Debug, Default)]
pub struct SessionStats {
    pub matches: u32,
    pub wins: u32,
    pub draws: u32,
    pub money_sum: i64,
    pub sales_sum: u32,
    pub kills_sum: u32,
    pub lost_sum: u32,
    pub max_decide_us: u128,
    pub total_decide_us: u128,
    pub ticks_sum: u64,
}

impl SessionStats {
    pub fn record(&mut self, s: &MatchSummary) {
        self.matches += 1;
        if s.won() {
            self.wins += 1;
        } else if s.winner.is_none() {
            self.draws += 1;
        }
        self.money_sum += s.my_money;
        self.sales_sum += s.my_sales;
        self.kills_sum += s.my_kills;
        self.lost_sum += s.my_lost;
        self.ticks_sum += s.ticks as u64;
    }

    pub fn record_perf(&mut self, decide_us: u128) {
        self.total_decide_us += decide_us;
        self.max_decide_us = self.max_decide_us.max(decide_us);
    }

    pub fn win_rate(&self) -> f32 {
        if self.matches == 0 {
            0.0
        } else {
            self.wins as f32 / self.matches as f32
        }
    }

    /// In báo cáo batch — đây là output B bạn cần sau khi tự đấu nhiều ván.
    pub fn report(&self) -> String {
        let avg_money = if self.matches > 0 {
            self.money_sum as f64 / self.matches as f64
        } else {
            0.0
        };
        let avg_sales = if self.matches > 0 {
            self.sales_sum as f64 / self.matches as f64
        } else {
            0.0
        };
        let avg_ticks = if self.matches > 0 {
            self.ticks_sum as f64 / self.matches as f64
        } else {
            0.0
        };
        let avg_decide_us = if self.ticks_sum > 0 {
            self.total_decide_us as f64 / self.ticks_sum as f64
        } else {
            0.0
        };
        format!(
            "\n===== BAO CAO BATCH =====\n\
             Tran        : {} (thang {} / hoa {} = {:.1}%)\n\
             Tien TB     : ${:.2}\n\
             Don TB      : {:.1}\n\
             Kill/Lost   : {} / {}\n\
             Tick TB     : {:.0}\n\
             Decide TB   : {:.0} us (max {} us)\n\
             =========================",
            self.matches,
            self.wins,
            self.draws,
            self.win_rate() * 100.0,
            avg_money / 100.0,
            avg_sales,
            self.kills_sum,
            self.lost_sum,
            avg_ticks,
            avg_decide_us,
            self.max_decide_us,
        )
    }
}

/// Ghi decision dump ra file để soi lại pha ra quyết định sai.
pub struct DecisionLog {
    file: Option<File>,
    enabled: bool,
    /// Chỉ ghi tối đa N dòng mỗi trận để không phình file.
    written: u32,
    max_per_match: u32,
}

impl Default for DecisionLog {
    fn default() -> Self {
        Self {
            file: None,
            enabled: false,
            written: 0,
            max_per_match: 500,
        }
    }
}

impl DecisionLog {
    /// Mở `logs/decisions-<team>.jsonl`. Bỏ qua lỗi để không làm chết bot.
    pub fn open(team: &str, enabled: bool) -> Self {
        if !enabled {
            return Self::default();
        }
        let dir = PathBuf::from("logs");
        let _ = std::fs::create_dir_all(&dir);
        let safe_team: String = team
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let path = dir.join(format!("decisions-{safe_team}.jsonl"));
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok();
        if file.is_some() {
            eprintln!("[log] decision dump -> {}", path.display());
        }
        Self {
            file,
            enabled: true,
            written: 0,
            max_per_match: 500,
        }
    }

    pub fn reset_match(&mut self) {
        self.written = 0;
    }

    /// Ghi một quyết định. Chỉ ghi khi `interesting` để giữ file nhỏ.
    pub fn log_decision(
        &mut self,
        state: &State,
        mode: &str,
        reason: &str,
        units_snapshot: &str,
        interesting: bool,
    ) {
        if !self.enabled || !interesting || self.written >= self.max_per_match {
            return;
        }
        let Some(file) = self.file.as_mut() else {
            return;
        };

        let money = state.me().map(|t| t.money).unwrap_or(0);
        let opp_money = state.opponent().map(|t| t.money).unwrap_or(0);
        let line = format!(
            "{{\"tick\":{},\"mode\":\"{}\",\"money\":{},\"opp\":{},\"ticksLeft\":{},\"zone\":{},\
             \"units\":\"{}\",\"reason\":\"{}\"}}\n",
            state.tick,
            mode,
            money,
            opp_money,
            state.ticks_left,
            state.zone.level,
            units_snapshot,
            reason.replace('"', "'"),
        );
        let _ = file.write_all(line.as_bytes());
        self.written += 1;
    }
}

/// Theo dõi perf trong một trận.
#[derive(Default)]
pub struct PerfMeter {
    pub ticks: u32,
    pub max_us: u128,
    pub total_us: u128,
    last_report: Option<Instant>,
}

impl PerfMeter {
    pub fn record(&mut self, us: u128) {
        self.ticks += 1;
        self.total_us += us;
        self.max_us = self.max_us.max(us);
    }

    pub fn avg_us(&self) -> u128 {
        if self.ticks == 0 {
            0
        } else {
            self.total_us / self.ticks as u128
        }
    }

    /// In mỗi 5 giây khi verbose.
    pub fn maybe_report(&mut self) {
        let now = Instant::now();
        let last = *self.last_report.get_or_insert(now);
        if now.duration_since(last) < std::time::Duration::from_secs(5) {
            return;
        }
        eprintln!(
            "[perf] {} tick | decide avg {}us max {}us",
            self.ticks,
            self.avg_us(),
            self.max_us
        );
        self.last_report = Some(now);
    }
}
