//! Output B — báo cáo batch và decision dump để tinh chỉnh trọng số.
//!
//! Các chế độ:
//! - **Summary** (luôn bật): cuối mỗi trận in tỉ số, số đơn, kill/lost, perf.
//! - **Decision dump** (bật bằng `--dump`): ghi trạng thái + lý do chọn nước đi
//!   ở các tick then chốt (khi thua, khi mất người, khi bị loại oan) để soi lại.
//! - **Telemetry** (bật bằng `--telemetry`): ghi state, lệnh và dự đoán mỗi tick.
//!
//! Ghi ra **stderr** và file trong `logs/<bot-version>/<build-id>/<run-mode>/`
//! — không dùng stdout để không lẫn dữ liệu.

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;

use crate::config::Config;
use crate::decision::StuckEvent;
use crate::protocol::{Pos, State, Welcome};

/// Tổng hợp một trận sau khi kết thúc.
#[derive(Debug, Clone, Default)]
pub struct MatchSummary {
    pub winner: Option<u8>,
    pub my_team_id: u8,
    pub reason: String,
    pub my_money: f64,
    pub opp_money: f64,
    pub my_sales: u32,
    pub opp_sales: u32,
    pub my_kills: u32,
    pub my_lost: u32,
    pub opp_lost: u32,
    pub my_earned: f64,
    pub ticks: u32,
    pub mode_changes: u32,
}

impl MatchSummary {
    /// Có thắng không (theo đúng luật: `winner` do server xác định).
    pub fn won(&self) -> bool {
        self.winner == Some(self.my_team_id)
    }

    pub fn one_line(&self) -> String {
        // `money` là đô la nguyên; `my_earned` cũng vậy (đã cộng ở main).
        format!(
            "{} | tien ${} vs ${} | don {} vs {} | kill {} mat {} | kiem ${} | {} tick",
            if self.won() {
                "WIN"
            } else if self.winner.is_none() {
                "DRAW"
            } else {
                "LOSE"
            },
            self.my_money,
            self.opp_money,
            self.my_sales,
            self.opp_sales,
            self.my_kills,
            self.my_lost,
            self.my_earned,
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
    pub money_sum: f64,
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

    pub fn record_perf(&mut self, total_us: u128, max_us: u128) {
        self.total_decide_us += total_us;
        self.max_decide_us = self.max_decide_us.max(max_us);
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
            self.money_sum / self.matches as f64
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
             Tien TB     : ${:.1}\n\
             Don TB      : {:.1}\n\
             Kill/Lost   : {} / {}\n\
             Tick TB     : {:.0}\n\
             Decide TB   : {:.0} us (max {} us)\n\
             =========================",
            self.matches,
            self.wins,
            self.draws,
            self.win_rate() * 100.0,
            avg_money,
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
    /// Mở decision dump riêng theo phiên bản, build, chế độ và tiến trình.
    pub fn open(
        team: &str,
        server_version: &str,
        bot_version: &str,
        bot_build_id: &str,
        run_mode: &str,
        enabled: bool,
    ) -> Self {
        if !enabled {
            return Self::default();
        }
        let started_unix_ms = unix_time_ms();
        let dir = log_directory(
            started_unix_ms,
            server_version,
            bot_version,
            bot_build_id,
            run_mode,
        );
        let path = dir.join(format!(
            "decisions-{}-{}-{}.jsonl",
            safe_component(team),
            started_unix_ms,
            std::process::id()
        ));
        let file = match std::fs::create_dir_all(&dir)
            .and_then(|()| OpenOptions::new().create_new(true).write(true).open(&path))
        {
            Ok(file) => {
                eprintln!("[log] decision dump -> {}", path.display());
                Some(file)
            }
            Err(error) => {
                eprintln!(
                    "[log] không mở được {}: {error}; tiếp tục không ghi decision dump",
                    path.display()
                );
                None
            }
        };
        let enabled = file.is_some();
        Self {
            file,
            enabled,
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

        let money = state.me().map(|t| t.money).unwrap_or(0.0);
        let opp_money = state.opponent().map(|t| t.money).unwrap_or(0.0);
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

#[derive(Default)]
pub struct TelemetryLog {
    writer: Option<BufWriter<File>>,
    ticks_since_flush: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TelemetrySession<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    server_version: &'a str,
    bot_version: &'a str,
    bot_build_id: &'a str,
    run_mode: &'a str,
    team: &'a str,
    started_unix_ms: u128,
    pid: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TelemetryWelcome<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    server_version: &'a str,
    team_id: u8,
    room: &'a str,
    config: &'a Config,
}

#[derive(Serialize)]
struct TelemetryStart<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    config: &'a Config,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TelemetryTick<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    tick: u32,
    state_seq: u64,
    state_age_us: u128,
    mode: &'a str,
    decision_us: u128,
    state: &'a State,
    command: &'a Value,
    predicted_enemy_positions: &'a [Pos],
    stuck_events: &'a [StuckEvent],
}

pub struct TelemetrySample<'a> {
    pub state_seq: u64,
    pub state_age_us: u128,
    pub mode: &'a str,
    pub decision_us: u128,
    pub predicted_enemy_positions: &'a [Pos],
    pub stuck_events: &'a [StuckEvent],
    pub command_json: &'a str,
}

#[derive(Serialize)]
struct TelemetryEnd<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    winner: Option<u8>,
    reason: &'a str,
}

impl TelemetryLog {
    pub fn open(
        team: &str,
        server_version: &str,
        bot_version: &str,
        bot_build_id: &str,
        run_mode: &str,
        enabled: bool,
    ) -> Self {
        if !enabled {
            return Self::default();
        }

        let started_unix_ms = unix_time_ms();
        let dir = log_directory(
            started_unix_ms,
            server_version,
            bot_version,
            bot_build_id,
            run_mode,
        );
        let path = dir.join(format!(
            "telemetry-{}-{started_unix_ms}-{}.jsonl",
            safe_component(team),
            std::process::id()
        ));

        match Self::create(&path) {
            Ok(mut log) => {
                eprintln!("[telemetry] ghi state/lệnh mỗi tick -> {}", path.display());
                log.write_record(&TelemetrySession {
                    kind: "session",
                    server_version,
                    bot_version,
                    bot_build_id,
                    run_mode,
                    team,
                    started_unix_ms,
                    pid: std::process::id(),
                });
                log
            }
            Err(error) => {
                eprintln!(
                    "[telemetry] không mở được {}: {error}; tiếp tục không ghi telemetry",
                    path.display()
                );
                Self::default()
            }
        }
    }

    fn create(path: &std::path::Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(path.parent().unwrap_or_else(|| std::path::Path::new(".")))?;
        let file = OpenOptions::new().create_new(true).write(true).open(path)?;
        Ok(Self {
            writer: Some(BufWriter::with_capacity(256 * 1024, file)),
            ticks_since_flush: 0,
        })
    }

    pub fn record_welcome(&mut self, welcome: &Welcome) {
        self.write_record(&TelemetryWelcome {
            kind: "welcome",
            server_version: &welcome.version,
            team_id: welcome.id,
            room: &welcome.room,
            config: &welcome.config,
        });
        self.flush();
    }

    pub fn record_start(&mut self, config: &Config) {
        self.write_record(&TelemetryStart {
            kind: "start",
            config,
        });
        self.flush();
    }

    pub fn record_tick(&mut self, state: &State, sample: TelemetrySample<'_>) {
        let command = match serde_json::from_str(sample.command_json) {
            Ok(command) => command,
            Err(error) => {
                self.disable(format!(
                    "lệnh tick {} không parse được: {error}",
                    state.tick
                ));
                return;
            }
        };
        self.write_record(&TelemetryTick {
            kind: "tick",
            tick: state.tick,
            state_seq: sample.state_seq,
            state_age_us: sample.state_age_us,
            mode: sample.mode,
            decision_us: sample.decision_us,
            state,
            command: &command,
            predicted_enemy_positions: sample.predicted_enemy_positions,
            stuck_events: sample.stuck_events,
        });
        if self.writer.is_some() {
            self.ticks_since_flush = self.ticks_since_flush.saturating_add(1);
            if self.ticks_since_flush >= 20 {
                self.flush();
            }
        }
    }

    pub fn record_end(&mut self, winner: Option<u8>, reason: &str) {
        self.write_record(&TelemetryEnd {
            kind: "end",
            winner,
            reason,
        });
        self.flush();
    }

    pub fn flush(&mut self) {
        self.ticks_since_flush = 0;
        if let Some(writer) = self.writer.as_mut()
            && let Err(error) = writer.flush()
        {
            self.disable(format!("không flush được file log: {error}"));
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.writer.is_some()
    }

    fn write_record(&mut self, record: &impl Serialize) {
        let Some(writer) = self.writer.as_mut() else {
            return;
        };
        let result = serde_json::to_writer(&mut *writer, record)
            .map_err(std::io::Error::other)
            .and_then(|()| writer.write_all(b"\n"));
        if let Err(error) = result {
            self.disable(format!("không ghi được file log: {error}"));
        }
    }

    fn disable(&mut self, reason: String) {
        eprintln!("[telemetry] {reason}; ngừng ghi để bot tiếp tục thi đấu");
        self.writer = None;
    }
}

fn log_directory(
    started_unix_ms: u128,
    server_version: &str,
    bot_version: &str,
    bot_build_id: &str,
    run_mode: &str,
) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("logs")
        .join(utc_date_from_unix_ms(started_unix_ms))
        .join(format!(
            "server-{}",
            safe_component_or(server_version, "unknown")
        ))
        .join(format!(
            "bot-v{}",
            safe_component_or(bot_version, "unknown")
        ))
        .join(safe_component(bot_build_id))
        .join(safe_component(run_mode))
}

pub fn utc_date_from_unix_ms(timestamp_unix_ms: u128) -> String {
    let days = (timestamp_unix_ms / 86_400_000).min((i64::MAX - 719_468) as u128) as i64;
    let shifted_days = days + 719_468;
    let era = if shifted_days >= 0 {
        shifted_days
    } else {
        shifted_days - 146_096
    } / 146_097;
    let day_of_era = shifted_days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += if month <= 2 { 1 } else { 0 };
    format!("{year:04}-{month:02}-{day:02}")
}

fn safe_component(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn safe_component_or(value: &str, fallback: &str) -> String {
    let value = safe_component(value);
    if value.is_empty() {
        fallback.to_owned()
    } else {
        value
    }
}

fn unix_time_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn match_win_is_relative_to_bot_team() {
        let summary = MatchSummary {
            winner: Some(2),
            my_team_id: 2,
            ..MatchSummary::default()
        };
        assert!(summary.won());

        let opponent_won = MatchSummary {
            winner: Some(1),
            my_team_id: 2,
            ..MatchSummary::default()
        };
        assert!(!opponent_won.won());
    }

    #[test]
    fn telemetry_jsonl_records_state_command_and_enemy_prediction() {
        let test_dir = std::env::temp_dir().join(format!(
            "codefest-telemetry-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&test_dir).expect("create telemetry test directory");
        let path = test_dir.join("sample.jsonl");
        let mut telemetry = TelemetryLog::create(&path).expect("create telemetry file");
        let welcome = Welcome {
            version: "1.0.5".into(),
            bot_version: "1.0.5".into(),
            outdated: false,
            upgrade: String::new(),
            room: "practice".into(),
            id: 1,
            team: "Alpha".into(),
            token: String::new(),
            config: Config::default(),
        };
        let state = State {
            tick: 42,
            you: 1,
            ..State::default()
        };
        let predicted = [Pos::new(4, 5)];

        telemetry.write_record(&TelemetrySession {
            kind: "session",
            server_version: "1.0.5",
            bot_version: "1.0.5",
            bot_build_id: "build-123",
            run_mode: "practice",
            team: "Alpha",
            started_unix_ms: 123,
            pid: 1,
        });
        telemetry.record_welcome(&welcome);
        telemetry.record_start(&welcome.config);
        telemetry.record_tick(
            &state,
            TelemetrySample {
                state_seq: 7,
                state_age_us: 40,
                mode: "farm",
                decision_us: 250,
                predicted_enemy_positions: &predicted,
                stuck_events: &[],
                command_json: r#"{"staff":"UP"}"#,
            },
        );
        telemetry.record_end(Some(1), "test");
        telemetry.flush();

        let records = fs::read_to_string(&path)
            .expect("read telemetry file")
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).expect("valid JSONL record"))
            .collect::<Vec<_>>();
        assert_eq!(records.len(), 5);
        assert_eq!(records[0]["type"], "session");
        assert_eq!(records[0]["serverVersion"], "1.0.5");
        assert_eq!(records[0]["botVersion"], "1.0.5");
        assert_eq!(records[0]["botBuildId"], "build-123");
        assert_eq!(records[0]["runMode"], "practice");
        assert_eq!(records[1]["type"], "welcome");
        assert_eq!(records[2]["type"], "start");
        assert_eq!(records[3]["type"], "tick");
        assert_eq!(records[3]["state"]["tick"], 42);
        assert_eq!(records[3]["stateSeq"], 7);
        assert_eq!(records[3]["stateAgeUs"], 40);
        assert_eq!(records[3]["command"]["staff"], "UP");
        assert_eq!(records[3]["predictedEnemyPositions"][0]["x"], 4);
        assert_eq!(records[3]["predictedEnemyPositions"][0]["y"], 5);
        assert_eq!(
            records[3]["stuckEvents"]
                .as_array()
                .map(|events| events.len()),
            Some(0)
        );
        assert_eq!(records[4]["type"], "end");

        fs::remove_file(path).expect("remove telemetry test file");
        fs::remove_dir(test_dir).expect("remove telemetry test directory");
    }

    #[test]
    fn log_directory_separates_game_version_build_and_run_mode() {
        assert_eq!(
            log_directory(1796300832015, "1.0.5", "1.0.5", "build-123", "practice"),
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("logs")
                .join("2026-12-03")
                .join("server-1_0_5")
                .join("bot-v1_0_5")
                .join("build-123")
                .join("practice")
        );
    }

    #[test]
    fn utc_log_date_conversion_handles_epoch_and_leap_day() {
        assert_eq!(utc_date_from_unix_ms(0), "1970-01-01");
        assert_eq!(utc_date_from_unix_ms(1_709_164_800_000), "2024-02-29");
    }

    #[test]
    fn batch_perf_uses_total_time_for_average_and_tracks_max_separately() {
        let mut stats = SessionStats::default();
        let first = MatchSummary {
            ticks: 10,
            ..MatchSummary::default()
        };
        let second = MatchSummary {
            ticks: 10,
            ..MatchSummary::default()
        };
        stats.record(&first);
        stats.record_perf(1_000, 700);
        stats.record(&second);
        stats.record_perf(3_000, 2_500);

        assert!(
            stats
                .report()
                .contains("Decide TB   : 200 us (max 2500 us)")
        );
    }
}
