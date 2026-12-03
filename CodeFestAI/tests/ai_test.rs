use CodeFestAI::actions::{Action, Dir};
use CodeFestAI::config::Config;
use CodeFestAI::decision::Brain;
use CodeFestAI::history::History;
use CodeFestAI::order_loop;
use CodeFestAI::pathfind::{CostMap, Flood};
use CodeFestAI::protocol::{Picking, Pos, Projectile, ServerMessage, State, Unit};
use CodeFestAI::strategy::Mode;
use CodeFestAI::utility::{self, Ctx};
use CodeFestAI::world::World;

fn fixture(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    std::fs::read_to_string(format!("{dir}{name}"))
        .unwrap_or_else(|e| panic!("khong doc duoc fixture {name}: {e}"))
}

fn state_from(name: &str) -> State {
    match serde_json::from_str::<ServerMessage>(&fixture(name)).expect("parse state") {
        ServerMessage::State(state) => *state,
        _ => panic!("fixture phai la State"),
    }
}

fn config() -> Config {
    match serde_json::from_str::<ServerMessage>(&fixture("welcome.json")).expect("parse welcome") {
        ServerMessage::Welcome(welcome) => welcome.config,
        _ => panic!("fixture phai la Welcome"),
    }
}

#[test]
fn manager_replaces_lost_staff_from_hire_spot() {
    let mut state = state_from("state-running.json");
    let cfg = config();
    let my_team = state.you;
    state
        .units
        .retain(|unit| !(unit.team == my_team && unit.role == "staff"));
    state
        .teams
        .iter_mut()
        .find(|team| team.id == my_team)
        .expect("team")
        .money = 5.0;

    let mut world = World::new();
    world.rebuild(&state, cfg.box_speed);
    let mut costs = CostMap::new();
    costs.reset(&world);
    let mut flood = Flood::new();
    let manager = state
        .my_units()
        .find(|unit| unit.role == "manager")
        .expect("manager");
    assert_eq!(
        order_loop::plan(&state, &cfg, &world, &costs, &mut flood, manager),
        Some(Action::Move(Dir::Down))
    );

    let manager = state
        .units
        .iter_mut()
        .find(|unit| unit.team == my_team && unit.role == "manager")
        .expect("manager");
    manager.x = 2;
    manager.y = 13;
    let manager = manager.clone();
    world.rebuild(&state, cfg.box_speed);
    costs.reset(&world);
    assert_eq!(
        order_loop::plan(&state, &cfg, &world, &costs, &mut flood, &manager),
        Some(Action::Hire("staff"))
    );
}

#[test]
fn hunt_uses_only_a_legal_adjacent_punch() {
    let mut state = state_from("state-running.json");
    let cfg = config();
    let staff_index = state
        .units
        .iter()
        .position(|unit| unit.team == state.you && unit.role == "staff")
        .expect("staff");
    let target = Pos::new(state.units[staff_index].x + 1, state.units[staff_index].y);
    state.units[staff_index].charges = 1;
    let enemy = state
        .units
        .iter_mut()
        .find(|unit| unit.team != state.you)
        .expect("enemy");
    enemy.x = target.x;
    enemy.y = target.y;

    let mut world = World::new();
    world.rebuild(&state, cfg.box_speed);
    let history = History::new();
    let ctx = Ctx {
        state: &state,
        world: &world,
        cfg: &cfg,
        mode: Mode::Hunt,
        history: &history,
    };
    assert_eq!(
        utility::immediate_combat(&ctx, &state.units[staff_index]),
        Some(Action::Punch(Dir::Right))
    );
}

#[test]
fn guard_seeks_nearby_speed_robot_early() {
    let mut state = state_from("state-running.json");
    let cfg = config();
    state.robots.push(CodeFestAI::protocol::Robot {
        x: 2,
        y: 10,
        item: "SPEED".into(),
        ..Default::default()
    });

    let mut world = World::new();
    world.rebuild(&state, cfg.box_speed);
    let mut costs = CostMap::new();
    costs.reset(&world);
    let mut flood = Flood::new();
    let guard = state
        .my_units()
        .find(|unit| unit.role == "guard")
        .expect("guard");
    assert_eq!(
        order_loop::plan(&state, &cfg, &world, &costs, &mut flood, guard),
        Some(Action::Move(Dir::Right))
    );
}

#[test]
fn rescue_manager_routes_to_order_goods() {
    let mut state = state_from("state-with-order.json");
    let cfg = config();
    let my_team = state.you;
    state
        .units
        .retain(|unit| !(unit.team == my_team && unit.role == "staff"));
    {
        let me = state
            .teams
            .iter_mut()
            .find(|team| team.id == my_team)
            .expect("team");
        me.money = 2.0;
        me.rescue = true;
        if let Some(order) = me.order.as_mut() {
            order.stage = "picking".into();
        }
        if let Some(order) = me.orders.first_mut() {
            order.stage = "picking".into();
        }
    }
    let manager_index = state
        .units
        .iter()
        .position(|unit| unit.team == my_team && unit.role == "manager")
        .expect("manager");
    if let Some(order) = state.units[manager_index].order.as_mut() {
        order.stage = "picking".into();
    }
    let manager = state.units[manager_index].clone();

    let mut world = World::new();
    world.rebuild(&state, cfg.box_speed);
    let mut costs = CostMap::new();
    costs.reset(&world);
    let mut flood = Flood::new();
    let action = order_loop::plan(&state, &cfg, &world, &costs, &mut flood, &manager);
    assert!(matches!(
        action,
        Some(Action::Move(_)) | Some(Action::Pick(_))
    ));
}

#[test]
fn staff_evades_imminent_box_before_finishing_pick() {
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
        x: 4,
        y: 5,
        picking: Some(Picking {
            kind: "coffee_tea".into(),
            ..Default::default()
        }),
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
    let mut cfg = Config::default();
    cfg.box_speed = 2;

    let mut brain = Brain::new();
    let mut commands = CodeFestAI::actions::Commands::new();
    brain.think(&state, &cfg, &mut commands);

    let commands: serde_json::Value =
        serde_json::from_str(&commands.to_json()).expect("valid commands");
    assert_eq!(commands["staff"], "UP");
}

#[test]
fn zone_warning_routes_worker_into_the_surviving_core() {
    let mut state = State {
        width: 35,
        height: 15,
        map: vec![".".repeat(35); 15],
        status: "running".into(),
        you: 1,
        zone: CodeFestAI::protocol::Zone {
            level: 3,
            warn: true,
            ..Default::default()
        },
        ..Default::default()
    };
    state.zones.store_max_y = 11;
    state.zones.checkout_min_y = 12;
    state.units.push(Unit {
        name: "guard".into(),
        team: 1,
        role: "guard".into(),
        x: 4,
        y: 6,
        ..Default::default()
    });

    let mut brain = Brain::new();
    let mut commands = CodeFestAI::actions::Commands::new();
    brain.think(&state, &config(), &mut commands);

    let commands: serde_json::Value =
        serde_json::from_str(&commands.to_json()).expect("valid commands");
    assert_eq!(commands["guard"], "RIGHT");
}
