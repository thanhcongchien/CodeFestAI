//! Test cho Layer 2 (luật, lịch sử) và Layer 3 (guardrail), dùng `state` thật.

use CodeFestAI::actions::Dir;
use CodeFestAI::config::Config;
use CodeFestAI::guard;
use CodeFestAI::history::{HISTORY, History};
use CodeFestAI::protocol::{Pos, Projectile, ServerMessage, State, Unit};
use CodeFestAI::rules;
use CodeFestAI::world::World;

fn fixture(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    std::fs::read_to_string(format!("{dir}{name}"))
        .unwrap_or_else(|e| panic!("khong doc duoc fixture {name}: {e}"))
}

fn state() -> State {
    match serde_json::from_str::<ServerMessage>(&fixture("state-running.json"))
        .expect("parse state")
    {
        ServerMessage::State(s) => *s,
        _ => panic!("can State"),
    }
}

fn cfg() -> Config {
    match serde_json::from_str::<ServerMessage>(&fixture("welcome.json")).expect("parse welcome") {
        ServerMessage::Welcome(w) => w.config,
        _ => panic!("can Welcome"),
    }
}

fn world_of(s: &State) -> World {
    let mut w = World::new();
    w.rebuild(s, cfg().box_speed);
    w
}

// --- Layer 2: vùng sân -----------------------------------------------------

#[test]
fn zone_boundaries_match_rules() {
    let s = state();

    // Khu siêu thị: y <= 11; khu thu ngân: y >= 12.
    assert!(rules::in_store(&s, Pos::new(5, 0)));
    assert!(rules::in_store(&s, Pos::new(5, 11)));
    assert!(!rules::in_store(&s, Pos::new(5, 12)));

    assert!(rules::in_checkout(&s, Pos::new(5, 12)));
    assert!(!rules::in_checkout(&s, Pos::new(5, 11)));

    // Làn an toàn đúng 1 hàng.
    assert!(rules::is_safe_lane(&s, Pos::new(20, 11)));
    assert!(!rules::is_safe_lane(&s, Pos::new(20, 10)));
}

// --- Layer 2: nhận đơn ------------------------------------------------------

#[test]
fn manager_cannot_take_order_from_wrong_cell() {
    let s = state();
    let c = cfg();
    let manager = s.my_units().find(|u| u.role == "manager").expect("manager");

    // Đứng sai chỗ → không nhận được đơn.
    for (i, counter) in s.counters.iter().enumerate() {
        if manager.pos() != counter.spot {
            assert!(
                !rules::can_take_order(&s, &c, manager, i),
                "khong duoc nhan don khi dung sai o"
            );
        }
    }
}

#[test]
fn handoff_cell_is_left_or_right_only() {
    let s = state();
    let manager = s.my_units().find(|u| u.role == "manager").expect("manager");

    let left = Pos::new(manager.x - 1, manager.y);
    let right = Pos::new(manager.x + 1, manager.y);
    let above = Pos::new(manager.x, manager.y - 1);

    assert!(rules::is_handoff_cell(manager, left));
    assert!(rules::is_handoff_cell(manager, right));
    assert!(
        !rules::is_handoff_cell(manager, above),
        "khong giao qua tren"
    );
    assert!(
        !rules::is_handoff_cell(manager, manager.pos()),
        "khong dung chung o"
    );
}

// --- Layer 2: pick ----------------------------------------------------------

#[test]
fn cannot_pick_when_not_adjacent() {
    let s = state();
    let c = cfg();
    let staff = s.my_units().find(|u| u.role == "staff").expect("staff");

    for shelf in &s.shelves {
        let p = Pos::new(shelf.x, shelf.y);
        if staff.pos().dist(p) != 1 {
            assert!(
                !rules::can_pick(&s, &c, staff, p),
                "xa qua thi khong pick duoc"
            );
        }
    }
}

#[test]
fn cannot_pick_when_carrying_egg() {
    let s = state();
    let c = cfg();
    let mut staff = s
        .my_units()
        .find(|u| u.role == "staff")
        .expect("staff")
        .clone();
    staff.has_egg = true;

    // Tìm một kệ bất kỳ kề bên.
    for shelf in &s.shelves {
        let p = Pos::new(shelf.x, shelf.y);
        assert!(!rules::can_pick(&s, &c, &staff, p), "dang cam ca chua");
    }
}

// --- Layer 2: bẫy -----------------------------------------------------------

#[test]
fn trap_forbidden_on_safe_lane_and_checkout() {
    let s = state();
    let c = cfg();
    let guard = s.my_units().find(|u| u.role == "guard").expect("guard");

    // Làn an toàn y=11 không đặt được.
    assert!(!rules::can_place_trap(&s, &c, guard, Pos::new(20, 11)));
    // Khu thu ngân cũng không.
    assert!(!rules::can_place_trap(&s, &c, guard, Pos::new(20, 12)));
    // Thu ngân không đặt bẫy được.
    let manager = s.my_units().find(|u| u.role == "manager").expect("manager");
    assert!(!rules::can_place_trap(&s, &c, manager, Pos::new(20, 5)));
}

#[test]
fn trap_landing_stops_at_obstacle() {
    let s = state();
    let w = world_of(&s);

    // Từ một ô trống, ném sang phải: phải dừng trước tường hoặc vật cản.
    let start = Pos::new(1, 10);
    let land = rules::trap_landing(&s, &w, start, (1, 0), 3);
    assert!(land.x >= start.x, "khong bay nguoc");
    assert!(land.x <= start.x + 3, "khong vuot tam nem");
    // Ô rơi phải không phải làn an toàn.
    assert!(!rules::is_safe_lane(&s, land) || start == land);
}

// --- Layer 2: tấn công ------------------------------------------------------

#[test]
fn punch_only_left_or_right() {
    let s = state();
    let c = cfg();
    let staff = s.my_units().find(|u| u.role == "staff").expect("staff");

    // Hướng lên/xuống luôn không hợp lệ (chỉ trái/phải).
    assert!(!rules::can_punch(&s, &c, staff, (0, -1)));
    assert!(!rules::can_punch(&s, &c, staff, (0, 1)));
}

#[test]
fn cannot_throw_egg_on_safe_lane() {
    let s = state();
    let mut staff = s
        .my_units()
        .find(|u| u.role == "staff")
        .expect("staff")
        .clone();
    staff.has_egg = true;
    staff.y = s.zones.store_max_y; // làn an toàn

    assert!(
        !rules::can_throw_egg(&s, &staff),
        "lan an toan khong nem duoc"
    );
}

// --- Layer 2: thuê người ---------------------------------------------------

#[test]
fn cannot_hire_beyond_field_max() {
    let s = state();
    let c = cfg();
    let me = s.me().expect("me");

    // Trong fixture đã có 2 người trên sàn (staff + guard) = field_max.
    let field = s
        .units
        .iter()
        .filter(|u| u.team == me.id && (u.role == "staff" || u.role == "guard"))
        .count() as u32;
    assert_eq!(field, c.field_max, "fixture phai co day san");
    assert!(
        !rules::can_hire(&s, &c, me, "staff"),
        "san day thi khong thue"
    );
}

// --- Layer 2b: lịch sử -----------------------------------------------------

#[test]
fn history_records_and_detects_stillness() {
    let mut s = state();
    let mut h = History::new();

    // Tick đầu: ghi mẫu.
    h.record(&s);
    assert!(!h.ready() || h.enemy_count() > 0);

    // Không có đối thủ nào di chuyển → phải phát hiện đứng chững sau vài tick.
    for _ in 1..=4u32 {
        s.tick += 1;
        h.record(&s);
    }
    let still: Vec<_> = h.stationary_enemies(2).collect();
    assert!(!still.is_empty(), "dung yen nhieu tick phai duoc phat hien");
    assert_eq!(HISTORY, 4);
}

#[test]
fn history_ignores_duplicate_tick() {
    let s = state();
    let mut h = History::new();
    h.record(&s);
    let before = h.enemy_count();
    h.record(&s); // cùng tick
    assert_eq!(h.enemy_count(), before, "khong ghi 2 lan cung tick");
}

// --- Layer 3: guardrail ----------------------------------------------------

#[test]
fn guard_rejects_walking_into_wall() {
    let s = state();
    let w = world_of(&s);
    let guard_unit = s.my_units().find(|u| u.role == "guard").expect("guard");

    // Đi ra ngoài biên bị từ chối.
    let corner = Pos::new(0, 0);
    let mut u = guard_unit.clone();
    u.x = 1;
    u.y = 0;
    let _ = corner;
    let err = guard::check_move(&s, &w, &u, Dir::Left);
    assert!(err.is_err(), "khong duoc di vao tuong");
}

#[test]
fn guard_rejects_box_and_kho_without_carrying_box() {
    let mut state = State {
        width: 10,
        height: 8,
        map: vec!["..........".into(); 8],
        status: "running".into(),
        you: 1,
        ..Default::default()
    };
    state.zones.store_max_y = 5;
    state.zones.checkout_min_y = 6;
    let mut row = state.map[3].chars().collect::<Vec<_>>();
    row[4] = 'x';
    row[6] = 'K';
    state.map[3] = row.into_iter().collect();
    let guard_unit = Unit {
        name: "guard".into(),
        team: 1,
        role: "guard".into(),
        x: 3,
        y: 3,
        ..Default::default()
    };
    state.units.push(guard_unit.clone());
    let mut world = World::new();
    world.rebuild(&state, 2);

    assert_eq!(
        guard::check_move(&state, &world, &guard_unit, Dir::Right),
        Err(guard::Downgrade::BoxObstacle)
    );

    let mut at_kho = guard_unit.clone();
    at_kho.x = 5;
    assert_eq!(
        guard::check_move(&state, &world, &at_kho, Dir::Right),
        Err(guard::Downgrade::WrongZone)
    );

    at_kho.carrying_box = true;
    assert!(guard::check_move(&state, &world, &at_kho, Dir::Right).is_ok());
}

#[test]
fn guard_rejects_entering_imminent_box_path() {
    let mut state = State {
        width: 35,
        height: 15,
        map: vec![".".repeat(35); 15],
        status: "running".into(),
        you: 1,
        ..Default::default()
    };
    state.zones.store_max_y = 11;
    state.zones.checkout_min_y = 12;
    state.units.push(Unit {
        name: "staff".into(),
        team: 1,
        role: "staff".into(),
        x: 3,
        y: 5,
        ..Default::default()
    });
    state.flying_boxes.push(Projectile {
        team: 2,
        x: 2,
        y: 5,
        dir: "RIGHT".into(),
        left: Some(2),
        ..Default::default()
    });

    let cfg = Config {
        box_speed: 2,
        ..Default::default()
    };
    let mut world = World::new();
    world.rebuild(&state, cfg.box_speed);

    assert_eq!(
        guard::check_move(&state, &world, &state.units[0], Dir::Right),
        Err(guard::Downgrade::ProjectilePath)
    );
}

#[test]
fn guard_rejects_occupied_cell() {
    let s = state();
    let w = world_of(&s);

    // Staff đứng cạnh đồng đội đang chiếm ô.
    let staff = s.my_units().find(|u| u.role == "staff").expect("staff");
    let other = s
        .my_units()
        .find(|u| u.pos() != staff.pos())
        .expect("nguoi khac");

    if staff.pos().dist(other.pos()) == 1 {
        let (dx, dy) = (other.x - staff.x, other.y - staff.y);
        if let Some(dir) = Dir::from_delta(dx, dy) {
            assert!(
                guard::check_move(&s, &w, staff, dir).is_err(),
                "khong duoc buoc vao o co nguoi"
            );
        }
    }
}

#[test]
fn guard_sanitize_always_returns_a_valid_direction() {
    let s = state();
    let w = world_of(&s);

    for u in s.my_units() {
        for desired in Dir::all() {
            let got = guard::sanitize(&s, &w, u, desired);
            // Kết quả phải là hướng đi được hoặc STAY, không bao giờ panic.
            if got != Dir::Stay {
                assert!(
                    guard::check_move(&s, &w, u, got).is_ok(),
                    "sanitize tra ve huong khong hop le: {got:?}"
                );
            }
        }
    }
}

#[test]
fn stunned_unit_is_rejected() {
    let s = state();
    let w = world_of(&s);
    let mut u = s.my_units().next().expect("unit").clone();
    u.stunned = 50;

    assert_eq!(
        guard::check_move(&s, &w, &u, Dir::Up),
        Err(guard::Downgrade::Stunned)
    );
}

// --- Layer 3: toàn vẹn quyết định ------------------------------------------

#[test]
fn decide_never_panics_on_real_state() {
    use CodeFestAI::actions::Commands;
    use CodeFestAI::decision::Brain;

    let s = state();
    let c = cfg();
    let mut brain = Brain::new();
    let mut cmds = Commands::new();

    // Chạy 20 tick liên tiếp trên cùng state (mô phỏng trận thật).
    for _ in 0..20 {
        cmds.clear();
        brain.think(&s, &c, &mut cmds);

        // Luôn sinh lệnh cho mọi nhân vật của mình.
        let line = cmds.to_json();
        assert!(!line.is_empty());
        assert!(!line.contains('\n'), "1 tick = 1 dong");
        let v: serde_json::Value = serde_json::from_str(&line).expect("json hop le");
        for u in s.my_units() {
            assert!(v.get(&u.name).is_some(), "phai co lenh cho {}", u.name);
        }
    }
}
