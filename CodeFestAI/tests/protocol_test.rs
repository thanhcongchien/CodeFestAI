//! Kiem chung parse/serialize tren `state` THAT cua server v1.0.5.
//!
//! Fixture trong `tests/fixtures/` duoc bat truc tiep tu server local, nen test
//! nay bat duoc loi sai ten truong ma `#[serde(default)]` se nuot mat.

use CodeFestAI::actions::{Commands, Dir};
use CodeFestAI::config::Config;
use CodeFestAI::pathfind::{AStar, CostMap};
use CodeFestAI::protocol::{Pos, ServerMessage, State};
use CodeFestAI::strategy::{Arbiter, Mode};
use CodeFestAI::world::{Cell, World};

fn fixture(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    std::fs::read_to_string(format!("{dir}{name}"))
        .unwrap_or_else(|e| panic!("khong doc duoc fixture {name}: {e}"))
}

fn parse_state() -> State {
    let raw = fixture("state-running.json");
    match serde_json::from_str::<ServerMessage>(&raw).expect("parse state that") {
        ServerMessage::State(s) => *s,
        other => panic!("can State, nhan {other:?}"),
    }
}

fn cfg() -> Config {
    let raw = fixture("welcome.json");
    match serde_json::from_str::<ServerMessage>(&raw).expect("parse welcome that") {
        ServerMessage::Welcome(w) => w.config,
        other => panic!("can Welcome, nhan {other:?}"),
    }
}

/// Dung `World` mot lan — test khong can tai su dung buffer.
fn build_world(s: &State) -> World {
    let mut w = World::new();
    w.rebuild(s, cfg().box_speed);
    w
}

#[test]
fn welcome_parses_real_config() {
    let raw = fixture("welcome.json");
    let msg = serde_json::from_str::<ServerMessage>(&raw).expect("parse welcome that");
    let ServerMessage::Welcome(w) = msg else {
        panic!("can Welcome")
    };

    assert_eq!(w.version, "1.0.5", "server phai la 1.0.5");
    assert_eq!(w.id, 1);
    assert!(!w.outdated, "khai dung version thi khong bi outdated");
    assert!(!w.token.is_empty(), "phai lay duoc token de reconnect");

    let c = &w.config;
    assert_eq!(c.map_id, "vong1");
    assert_eq!(c.tick_ms, 100);
    assert_eq!(c.match_ticks, 3000);
    assert_eq!(c.win_cents, 9900);
    assert_eq!(c.start_cents, 300);
    assert_eq!(c.field_max, 2);
    assert_eq!(c.role_max.manager, 2);
    assert_eq!(c.role_max.staff, 2);
    assert_eq!(c.trap_throw_range, 3);
    assert_eq!(c.cancel_lock_ticks, 30);
    assert_eq!(c.basket_max, 10);
    assert_eq!(c.theme, "basic");

    // Khoa JSON viet HOA phai map dung - loi nay tung bi bo sot.
    assert_eq!(c.robot_items.speed, 40);
    assert_eq!(c.robot_items.shield, 30);
    assert_eq!(c.robot_items.invis, 20);
    assert_eq!(c.robot_items.zap, 10);

    // Toc do giam khi uong nuoc tang luc, chan o 5 lon.
    assert!((c.move_delay_for(0) - 3.75).abs() < 1e-9);
    assert!(c.move_delay_for(1) < c.move_delay_for(0));
    assert!((c.move_delay_for(5) - c.move_delay_for(9)).abs() < 1e-9);
}

#[test]
fn state_parses_every_section() {
    let s = parse_state();

    assert!(s.can_act(), "status phai la running");
    assert!(!s.paused);
    assert_eq!(s.you, 1);

    assert_eq!(s.map.len(), s.height as usize, "map phai du so hang");
    assert_eq!(s.width, 35);
    assert_eq!(s.height, 15);
    assert_eq!(s.products.len(), 10);

    assert_eq!(s.teams.len(), 2);
    assert_eq!(s.me().map(|t| t.id), Some(1));
    assert!(s.opponent().is_some());

    let opp = s.opponent().expect("doi thu");
    assert_eq!(opp.trap_ready, None, "bay doi thu phai bi an");
    assert_eq!(opp.power, None, "power doi thu phai bi an");
    assert_eq!(opp.blast_in, None);

    assert_eq!(s.my_units().count(), 3, "vao tran co 3 nguoi");
    for u in s.my_units() {
        assert_eq!(u.team, s.you);
        assert!(!u.name.is_empty(), "phai co ten de gui lenh");
        assert!(u.move_delay > 0.0, "moveDelay phai duong");
    }

    assert_eq!(s.zones.store_max_y, 11);
    assert_eq!(s.zones.checkout_min_y, 12);
    assert!(s.blackout.vision_radius > 0);
    assert_eq!(s.zone.level, 0);

    assert!(!s.shelves.is_empty());
    assert!(!s.counters.is_empty(), "phai co quay");
    assert!(s.counters.iter().any(|c| c.spot.y == 12));

    assert_eq!(s.kho.w, 2);
    assert_eq!(s.kho.h, 2);
    assert!(!s.cart_depots.is_empty());
    assert_eq!(s.cart_depot_areas.len(), 2);
    assert_eq!(s.escalators.len(), 4);
}

#[test]
fn world_builds_from_real_state() {
    let s = parse_state();
    let w = build_world(&s);

    assert_eq!(w.width, s.width as i32);
    assert_eq!(w.height, s.height as i32);

    assert_eq!(w.cell(Pos::new(0, 0)), Cell::Blocked);
    assert_eq!(w.cell(Pos::new(-1, 5)), Cell::Blocked);

    let mut shelf_cells = 0;
    for y in 0..s.height as i32 {
        for x in 0..s.width as i32 {
            if w.cell(Pos::new(x, y)) == Cell::Shelf {
                shelf_cells += 1;
            }
        }
    }
    assert!(shelf_cells > 0, "map phai co ke hang");

    assert_eq!(w.own_units.len(), 3);
    assert_eq!(w.enemy_units.len(), 3, "ca 2 doi vao tran du nguoi");

    assert!(w.goods_total() > 0, "phai co hang tren san");

    let occupied = w.own_units[0];
    assert!(!w.free_for(occupied), "moi o chi 1 nguoi");
}

#[test]
fn commands_serialize_to_valid_json() {
    let mut c = Commands::new();
    c.stay("manager");
    c.pick("staff", Dir::Up);
    c.throw_trap("guard", Dir::Left, Some(2));

    let v: serde_json::Value = serde_json::from_str(&c.to_json()).expect("json hop le");
    assert_eq!(v["manager"], "STAY");
    assert_eq!(v["staff"]["pick"], "UP");
    assert_eq!(v["guard"]["trap"], "LEFT");
    assert_eq!(v["guard"]["trapDist"], 2);

    let mut c2 = Commands::new();
    c2.move_dir("guard", Dir::Up);
    c2.with_extra("guard", "trap", serde_json::Value::Bool(true));
    let v2: serde_json::Value = serde_json::from_str(&c2.to_json()).expect("json hop le");
    assert_eq!(v2["guard"]["move"], "UP");
    assert_eq!(v2["guard"]["trap"], true);

    assert_eq!(Commands::new().to_json(), "{}");
}

#[test]
fn every_command_is_one_json_line_without_newline() {
    let mut c = Commands::new();
    c.move_dir("manager", Dir::Left);
    c.hire("manager2", "staff");
    let line = c.to_json();
    assert!(!line.contains('\n'), "1 tick = 1 dong");
    assert!(serde_json::from_str::<serde_json::Value>(&line).is_ok());
}

#[test]
fn planner_walks_the_real_map() {
    let s = parse_state();
    let w = build_world(&s);

    let staff = s
        .my_units()
        .find(|u| u.role == "staff")
        .expect("phai co Nhan vien");
    let counter = s
        .counters
        .iter()
        .min_by_key(|c| c.spot.dist(staff.pos()))
        .expect("phai co quay");

    let mut costs = CostMap::new();
    costs.reset(&w);
    let mut a = AStar::new(1.25);
    let step = a.find(&costs, staff.pos(), counter.spot, &|p| !w.free_for(p));
    assert!(step.is_some(), "phai tim duoc duong toi quay");
    let path = step.expect("co duong");
    assert!(path.steps > 0);
    assert!(Dir::all().contains(&path.first));
    assert!(!path.first.is_stay());
}

#[test]
fn astar_avoids_blocked_cells() {
    let s = parse_state();
    let w = build_world(&s);

    let mut costs = CostMap::new();
    costs.reset(&w);
    let mut a = AStar::new(1.25);
    // Ô ngoài biên không tồn tại -> không có đường.
    let res = a.find(&costs, Pos::new(5, 5), Pos::new(-1, -1), &|_| false);
    assert!(res.is_none(), "khong the di ra ngoai bien");
}

#[test]
fn astar_reaches_adjacent_cell() {
    // Hồi quy: A* từng luôn thất bại vì gọi `idx()` TRƯỚC `reset()`,
    // lúc đó self.width = 0 nên idx trả None ngay.
    let s = parse_state();
    let w = build_world(&s);
    let mut costs = CostMap::new();
    costs.reset(&w);
    let mut a = AStar::new(1.25);

    let staff = s.my_units().find(|u| u.role == "staff").expect("staff");
    let goal = s
        .counters
        .iter()
        .map(|c| c.spot)
        .min_by_key(|p| staff.pos().dist(*p))
        .expect("counter");

    // Không block gì: phải tìm được đường.
    let path = a.find(&costs, staff.pos(), goal, &|_| false);
    assert!(
        path.is_some(),
        "A* phai tim duoc duong tu {:?} toi {:?}",
        staff.pos(),
        goal
    );
    let path = path.expect("co duong");
    assert!(path.steps >= 1);
    assert!(!path.first.is_stay(), "buoc dau phai la huong that");
}

#[test]
fn strategy_never_panics_on_real_state() {
    let s = parse_state();
    let c = cfg();
    let mut arb = Arbiter::default();

    assert_eq!(arb.mode(), Mode::Farm);
    for _ in 0..50 {
        let m = arb.update_with(&s, &c);
        assert!(matches!(m, Mode::Farm | Mode::Hunt | Mode::Defend));
    }
}

#[test]
fn parses_state_with_active_order() {
    // Hồi quy: `Order.collected` từng khai `u32`, nhưng JSON thật là
    // `HashMap<String, u32>` (`{"coffee_tea": 1}`) → parse fail khi có đơn.
    let raw = fixture("state-with-order.json");
    let s = match serde_json::from_str::<ServerMessage>(&raw).expect("parse state co order") {
        ServerMessage::State(s) => *s,
        other => panic!("can State, nhan {other:?}"),
    };

    // Phải có ít nhất một đơn đang xử lý.
    let order = s
        .teams
        .iter()
        .filter_map(|t| t.order.clone().or_else(|| t.orders.first().cloned()))
        .next()
        .expect("fixture phai co order");

    assert!(!order.cashier.is_empty(), "order phai co cashier");
    assert!(order.amount > 0);
    assert_eq!(order.stage, "taking");
    // `progress` chạy 0..=total trong lúc nhận đơn (1 giây = 10 tick).
    assert!(
        order.progress <= order.total,
        "progress {} phai <= total {}",
        order.progress,
        order.total
    );
    assert_eq!(order.total, 10, "takeOrderTicks = 10");
    // `collected` là map theo loại hàng, không phải số đếm.
    assert!(
        order.collected.is_empty(),
        "don moi chua giao mon nao -> map rong"
    );
}

#[test]
fn parses_fractional_money() {
    // Hồi quy: `money` từng khai `i64`, nhưng server gửi số thực (`2.6`)
    // sau khi phạt −10% hoặc cộng +0.5$ thùng vào kho. Parse fail làm bot
    // bỏ qua MỌI state sau lần phạt đầu tiên.
    let json = r#"{"type":"state","tick":10,"status":"running","you":1,
        "teams":[{"id":1,"team":"A","money":2.6,"score":2.6,"revenue":1.5},
                 {"id":2,"team":"B","money":3,"score":3,"revenue":0}]}"#;
    let s = match serde_json::from_str::<ServerMessage>(json).expect("parse money le") {
        ServerMessage::State(s) => *s,
        other => panic!("can State, nhan {other:?}"),
    };
    let me = s.me().expect("co doi");
    assert!((me.money - 2.6).abs() < 1e-9, "money = {}", me.money);
    assert!((me.revenue - 1.5).abs() < 1e-9);
    // Số nguyên vẫn parse được (server gửi 3, không phải 3.0).
    assert!((s.opponent().unwrap().money - 3.0).abs() < 1e-9);
}

#[test]
fn parses_nullable_state_timers() {
    let json = r#"{"type":"state","nextRobotIn":null,"boxRangeNextIn":null,
        "zone":{"nextIn":null}}"#;
    let s = match serde_json::from_str::<ServerMessage>(json).expect("parse nullable timers") {
        ServerMessage::State(s) => *s,
        other => panic!("can State, nhan {other:?}"),
    };

    assert_eq!(s.next_robot_in, None);
    assert_eq!(s.box_range_next_in, None);
    assert_eq!(s.zone.next_in, None);
}

#[test]
fn unknown_message_does_not_break_parse() {
    let msg = serde_json::from_str::<ServerMessage>(r#"{"type":"somethingNew","a":1}"#)
        .expect("message la khong duoc lam vo parse");
    assert!(matches!(msg, ServerMessage::Unknown));
}

#[test]
fn minimal_state_uses_defaults() {
    let minimal = r#"{"type":"state","tick":5,"status":"waiting"}"#;
    let s = match serde_json::from_str::<ServerMessage>(minimal).expect("parse toi thieu") {
        ServerMessage::State(s) => *s,
        other => panic!("can State, nhan {other:?}"),
    };
    assert_eq!(s.tick, 5);
    assert!(!s.can_act(), "status waiting thi khong duoc gui lenh");
    assert!(s.teams.is_empty());
    assert!(s.my_units().count() == 0);
}

#[test]
fn garbage_is_rejected() {
    assert!(serde_json::from_str::<ServerMessage>("not json").is_err());
    assert!(serde_json::from_str::<ServerMessage>(r#"{"type":"state"}"#).is_ok());
}
