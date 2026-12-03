//! Bot BOTfest — vòng lặp chính.
//!
//! Nối Layer 1 (net) với Layer 3 (decision), giữ Layer 2 cố định suốt trận.

// Tên crate do yêu cầu đặt, không đổi sang snake_case.
#![allow(non_snake_case)]

use std::io;
use std::time::{Duration, Instant};

use CodeFestAI::actions::Commands;
use CodeFestAI::config::to_dollars;
use CodeFestAI::decision::Brain;
use CodeFestAI::net::{Event, Net};
use CodeFestAI::protocol::{Login, State, Welcome};
use CodeFestAI::report::{
    DecisionLog, MatchSummary, PerfMeter, SessionStats, TelemetryLog, TelemetrySample,
};
use CodeFestAI::{BOT_BUILD_ID, BOT_VERSION};

/// Chờ state bao lâu trước khi coi như mất nhịp.
const STATE_TIMEOUT: Duration = Duration::from_millis(500);

struct Args {
    host: String,
    port: u16,
    team: String,
    code: Option<String>,
    password: Option<String>,
    verbose: bool,
    /// Ghi decision dump ra `logs/`.
    dump: bool,
    /// Ghi state, lệnh và dự đoán mỗi tick ra `logs/`.
    telemetry: bool,
    /// Phân loại log theo cách khởi chạy.
    run_mode: RunMode,
}

#[derive(Clone, Copy)]
enum RunMode {
    Practice,
    Host,
    Manual,
}

impl RunMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Practice => "practice",
            Self::Host => "host",
            Self::Manual => "manual",
        }
    }
}

impl Args {
    fn parse() -> Self {
        let mut a = Self {
            host: "127.0.0.1".into(),
            port: 5000,
            team: "RustBot".into(),
            code: std::env::var("BOTFEST_CODE").ok(),
            password: std::env::var("BOTFEST_PASSWORD").ok(),
            verbose: false,
            dump: false,
            telemetry: false,
            run_mode: RunMode::Manual,
        };

        let argv: Vec<String> = std::env::args().skip(1).collect();
        let mut i = 0;
        while i < argv.len() {
            let next = |i: usize| argv.get(i + 1).cloned();
            match argv[i].as_str() {
                "--host" => {
                    if let Some(v) = next(i) {
                        a.host = v;
                        i += 1;
                    }
                }
                "--port" => {
                    if let Some(v) = next(i) {
                        a.port = v.parse().unwrap_or(5000);
                        i += 1;
                    }
                }
                "--team" => {
                    if let Some(v) = next(i) {
                        a.team = v;
                        i += 1;
                    }
                }
                "--code" => {
                    if let Some(v) = next(i) {
                        a.code = Some(v);
                        i += 1;
                    }
                }
                "--password" => {
                    if let Some(v) = next(i) {
                        a.password = Some(v);
                        i += 1;
                    }
                }
                "--verbose" | "-v" => a.verbose = true,
                "--dump" => a.dump = true,
                "--telemetry" => a.telemetry = true,
                "--log-mode" => {
                    if let Some(v) = next(i) {
                        a.run_mode = match v.as_str() {
                            "practice" => RunMode::Practice,
                            "host" => RunMode::Host,
                            "manual" => RunMode::Manual,
                            _ => {
                                eprintln!(
                                    "[args] log mode khong hop le: {v}; dung practice, host hoac manual"
                                );
                                std::process::exit(2);
                            }
                        };
                        i += 1;
                    }
                }
                "--help" | "-h" => {
                    eprintln!(
                        "Dung: bot [--host <ip>] [--port <n>] [--team <ten>] \
                         [--code <ma>] [--password <mk>] [--verbose] [--dump] [--telemetry] \
                         [--log-mode practice|host|manual]"
                    );
                    std::process::exit(0);
                }
                other => eprintln!("[args] bo qua tham so la: {other}"),
            }
            i += 1;
        }
        a
    }
}

fn main() -> io::Result<()> {
    let args = Args::parse();
    eprintln!(
        "[bot] ket noi toi {}:{} voi doi '{}' (bot v{BOT_VERSION}, build {BOT_BUILD_ID})",
        args.host, args.port, args.team
    );

    let mut net = Net::connect(&args.host, args.port)?;

    let mut login = Login::new(&args.team, BOT_VERSION);
    if let Some(code) = args.code.as_deref() {
        login = login.with_code(code);
    }
    if let Some(pw) = args.password.as_deref() {
        login = login.with_password(pw);
    }
    net.send(&login)?;
    eprintln!("[bot] da gui login, cho welcome...");

    // --- Cho welcome ---------------------------------------------------------
    let welcome: Box<Welcome> = loop {
        match net.recv_event(Duration::from_secs(15)) {
            Some(Event::Welcome(w)) => break w,
            Some(Event::Error(msg)) => {
                eprintln!("[bot] server tu choi: {msg}");
                net.shutdown();
                return Ok(());
            }
            Some(Event::Disconnected) | None => {
                eprintln!("[bot] khong nhan duoc welcome - dung");
                net.shutdown();
                return Ok(());
            }
            Some(_) => continue,
        }
    };

    report_welcome(&welcome);

    // --- Trang thai song suot tran ------------------------------------------
    let mut telemetry = TelemetryLog::open(
        &args.team,
        &welcome.version,
        BOT_VERSION,
        BOT_BUILD_ID,
        args.run_mode.as_str(),
        args.telemetry,
    );
    telemetry.record_welcome(&welcome);
    let mut cfg = welcome.config.clone();
    let mut brain = Brain::new();
    let mut cmds = Commands::new();
    let mut perf = PerfMeter::default();
    let mut session = SessionStats::default();
    let mut dump = DecisionLog::open(
        &args.team,
        &welcome.version,
        BOT_VERSION,
        BOT_BUILD_ID,
        args.run_mode.as_str(),
        args.dump,
    );
    let mut last_tick: Option<u32> = None;
    // Ảnh chụp state cuối trận để tổng hợp báo cáo khi nhận `end`.
    let mut last_state: Option<State> = None;

    loop {
        // Sự kiện điều khiển có ưu tiên cao hơn state.
        while let Some(ev) = net.try_recv_event() {
            match ev {
                Event::Start(s) => {
                    cfg = s.config;
                    telemetry.record_start(&cfg);
                    brain.reset_match();
                    perf = PerfMeter::default();
                    dump.reset_match();
                    last_tick = None;
                    last_state = None;
                    eprintln!(
                        "[bot] === tran moi === map={} theme={} tran {}s",
                        cfg.map_id,
                        cfg.theme,
                        cfg.match_ticks * cfg.tick_ms / 1000
                    );
                }
                Event::End(e) => {
                    telemetry.record_end(e.winner, &e.reason);
                    // Output B: tổng hợp trận, in một dòng, cộng vào session.
                    if let Some(s) = last_state.as_ref() {
                        let summary = summarize(&e.winner, &e.reason, s, perf.ticks);
                        eprintln!("[bot] {}", summary.one_line());
                        session.record(&summary);
                        session.record_perf(perf.total_us, perf.max_us);
                    }
                    eprintln!(
                        "[bot] === het tran === winner={:?} ly do: {}",
                        e.winner, e.reason
                    );
                    last_tick = None;
                    last_state = None;
                }
                Event::Pause => eprintln!("[bot] tran tam dung"),
                Event::Resume => eprintln!("[bot] tran tiep tuc"),
                Event::Error(msg) => eprintln!("[bot] server bao loi: {msg}"),
                Event::Disconnected => {
                    eprintln!("[bot] server dong ket noi - dung");
                    if session.matches > 0 {
                        eprintln!("{}", session.report());
                    }
                    telemetry.flush();
                    net.shutdown();
                    return Ok(());
                }
                Event::Welcome(_) => {}
            }
        }

        let Some(env) = net.next_state(STATE_TIMEOUT) else {
            // Không có state trong 500ms: server chậm hoặc đã đóng.
            continue;
        };

        let state: &State = &env.state;

        // Chỉ xử lý mỗi tick một lần; state trùng tick bỏ qua.
        if last_tick == Some(state.tick) {
            continue;
        }
        last_tick = Some(state.tick);

        if !state.can_act() {
            continue;
        }

        let started = Instant::now();
        cmds.clear();
        brain.think(state, &cfg, &mut cmds);

        // Guardrail cuối: nếu vượt ngân sách thì bỏ hết, đứng yên.
        if started.elapsed() > CodeFestAI::DECIDE_BUDGET {
            cmds.clear();
            for u in state.my_units() {
                cmds.stay(&u.name);
            }
            brain.clear_pending_moves();
        }

        let line = cmds.to_json();
        if let Err(err) = net.send_raw(&line) {
            eprintln!("[bot] loi ghi lenh: {err} - dung");
            telemetry.flush();
            net.shutdown();
            return Ok(());
        }

        let decide_us = started.elapsed().as_micros();
        perf.record(decide_us);

        if telemetry.is_enabled() {
            let predicted = brain.predicted_enemy_positions().collect::<Vec<_>>();
            telemetry.record_tick(
                state,
                TelemetrySample {
                    state_seq: env.seq,
                    state_age_us: env.received_at.elapsed().as_micros(),
                    mode: brain.arbiter.mode().as_str(),
                    decision_us: decide_us,
                    predicted_enemy_positions: &predicted,
                    stuck_events: brain.stuck_events(),
                    command_json: &line,
                },
            );
        }

        // Decision dump: chỉ ghi tick "đáng chú ý" để file không phình.
        let interesting = state.ticks_left < 200
            || state.me().map(|t| t.lost > 0).unwrap_or(false)
            || state.me().map(|t| t.blast_in.is_some()).unwrap_or(false);
        if interesting {
            dump.log_decision(
                state,
                brain.arbiter.mode().as_str(),
                &format!("units:{line}"),
                "",
                true,
            );
        }

        last_state = Some(state.clone());

        if args.verbose {
            report_state(state, state.ticks_left);
            perf.maybe_report();
        }
    }
}

fn report_welcome(w: &Welcome) {
    eprintln!(
        "[bot] welcome: server v{} - phong '{}' - doi id={} ({}){}",
        w.version,
        w.room,
        w.id,
        w.team,
        if w.outdated {
            format!(" PHIEN BAN BOT CU: {}", w.upgrade)
        } else {
            String::new()
        }
    );
    let c = &w.config;
    eprintln!(
        "[bot] config: map={}({}) theme={} tick={}ms tran={} tick win=${:.2} \
         moveDelay={} roleMax={}/{}/{} fieldMax={}",
        c.map_id,
        c.map_name,
        c.theme,
        c.tick_ms,
        c.match_ticks,
        to_dollars(c.win_cents as i64),
        c.start_move_delay,
        c.role_max.manager,
        c.role_max.staff,
        c.role_max.guard,
        c.field_max,
    );
}

fn report_state(s: &State, left: u32) {
    // `teams[].money` server gửi bằng đô la nguyên (3, 4, 5) — KHÔNG chia 100.
    let money = s
        .me()
        .map(|t| format!("${}", t.money))
        .unwrap_or_else(|| "?".into());
    let orders = s.me().map(|t| t.orders.len()).unwrap_or(0);
    eprintln!(
        "[state] tick={} left={} money={} orders={} units={} shelves={} danger={}",
        s.tick,
        left,
        money,
        orders,
        s.units.len(),
        s.shelves.len(),
        s.leaks.len(),
    );
}

/// Tổng hợp một trận từ state cuối + kết quả server.
fn summarize(winner: &Option<u8>, reason: &str, s: &State, ticks: u32) -> MatchSummary {
    let me = s.me();
    let opp = s.opponent();

    let my_money = me.map(|t| t.money).unwrap_or(0.0);
    let opp_money = opp.map(|t| t.money).unwrap_or(0.0);
    let my_revenue = me.map(|t| t.revenue).unwrap_or(0.0);
    let my_stored = me.map(|t| t.stored).unwrap_or(0);
    let my_coins = me.map(|t| t.coins).unwrap_or(0);
    let my_kills = me.map(|t| t.kills).unwrap_or(0);

    MatchSummary {
        winner: *winner,
        my_team_id: s.you,
        reason: reason.to_string(),
        my_money,
        opp_money,
        my_sales: me.map(|t| t.sales).unwrap_or(0),
        opp_sales: opp.map(|t| t.sales).unwrap_or(0),
        my_kills: me.map(|t| t.kills).unwrap_or(0),
        my_lost: me.map(|t| t.lost).unwrap_or(0),
        opp_lost: opp.map(|t| t.lost).unwrap_or(0),
        // Tiền kiếm được, đơn vị **đô la** cho khớp `money`:
        // bán hàng + 0.5$ mỗi thùng + 1$ mỗi đồng + 1$ mỗi kill.
        my_earned: my_revenue + (my_stored as f64 * 0.5) + (my_coins as f64) + (my_kills as f64),
        ticks,
        mode_changes: 0,
    }
}
