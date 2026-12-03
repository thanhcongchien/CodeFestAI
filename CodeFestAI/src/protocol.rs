//! Struct map phía server → bot, dựng từ `state` thật của server v1.0.5.
//!
//! Mọi struct ở đây dùng `#[serde(default)]` và `Option`/`Vec` cho trường có thể
//! vắng mặt — server ẩn dữ liệu khi cúp điện, khi đối thủ tàng hình, và luôn đặt
//! các trường chiến thuật của đối thủ (`trapReady`, `power`, `blastIn`) thành `null`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::config::Config;

// ---------------------------------------------------------------------------
// Message server gửi về
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ServerMessage {
    Welcome(Welcome),
    State(Box<State>),
    Start(Start),
    End(End),
    Error(ErrorMsg),
    /// BTC tạm dừng / cho trận tiếp tục. Không có payload.
    Pause,
    Resume,
    /// Message chưa biết — bỏ qua thay vì vỡ parse.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Welcome {
    #[serde(default)]
    pub version: String,
    /// Phiên bản bot khai lúc login; server so với bản của nó.
    #[serde(default)]
    pub bot_version: String,
    #[serde(default)]
    pub outdated: bool,
    #[serde(default)]
    pub upgrade: String,
    #[serde(default)]
    pub room: String,
    /// 1 = Xanh, 2 = Đỏ.
    #[serde(default)]
    pub id: u8,
    #[serde(default)]
    pub team: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub config: Config,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    #[serde(default)]
    pub config: Config,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct End {
    #[serde(default)]
    pub winner: Option<u8>,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorMsg {
    #[serde(default)]
    pub message: String,
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct State {
    pub mode: String,
    pub tick: u32,
    pub ticks_left: u32,
    pub status: String,
    /// BTC đang tạm dừng trận — mọi lệnh bị bỏ qua.
    pub paused: bool,
    pub countdown: u32,
    pub winner: Option<u8>,

    pub width: u32,
    pub height: u32,
    pub map: Vec<String>,

    pub zone: Zone,
    pub zones: ZonesBounds,
    pub blackout: Blackout,

    pub products: Vec<String>,
    pub shelves: Vec<Shelf>,
    pub stock: HashMap<String, u32>,
    pub flash_sale: Option<FlashSale>,

    pub counters: Vec<Counter>,
    pub kho: Rect,
    pub kho_lane: Vec<DirCell>,
    pub escalators: Vec<Escalator>,
    pub elevators: Vec<Elevator>,

    pub teams: Vec<Team>,
    pub units: Vec<Unit>,

    pub robots: Vec<Robot>,
    pub items: Vec<FloorItem>,
    pub thieves: Vec<Thief>,
    pub leaks: Vec<Leak>,
    pub traps: Vec<Trap>,
    pub fires: Vec<Fire>,
    pub zaps: Vec<Zap>,
    pub blast_preview: Vec<Pos>,
    pub director: Option<Director>,
    pub coins: Vec<Coin>,
    pub eggs: Vec<Projectile>,
    pub flying_boxes: Vec<Projectile>,
    pub carts: Vec<Projectile>,
    pub drops: Vec<Drop>,

    pub cart_depots: Vec<Pos>,
    pub cart_depot_areas: Vec<Rect>,

    pub next_robot_in: Option<u32>,
    pub egg_splash: u32,
    pub egg_splash_next_in: u32,
    pub box_range: u32,
    pub box_range_next_in: Option<u32>,

    /// Số đội của bot này (1 hoặc 2).
    pub you: u8,
}

impl State {
    /// Lệnh chỉ có tác dụng khi trận đang chạy và không bị tạm dừng.
    pub fn can_act(&self) -> bool {
        self.status == "running" && !self.paused
    }

    pub fn me(&self) -> Option<&Team> {
        self.teams.iter().find(|t| t.id == self.you)
    }

    pub fn opponent(&self) -> Option<&Team> {
        self.teams.iter().find(|t| t.id != self.you)
    }

    /// Nhân vật của đội mình.
    pub fn my_units(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(move |u| u.team == self.you)
    }

    pub fn unit(&self, name: &str) -> Option<&Unit> {
        self.my_units().find(|u| u.name == name)
    }

    /// Ô có đi được không: trong biên, không phải tường/ô đã bo, không phải kệ.
    pub fn walkable(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return false;
        }
        match self
            .map
            .get(y as usize)
            .and_then(|row| row.chars().nth(x as usize))
        {
            // `S` = kệ hàng, `C` = quầy, `#` = tường hoặc vùng đã bo.
            // `.` `?` (chưa thấy) và `E`/`K` đi được trong ngữ cảnh phù hợp.
            Some('.') | Some('?') | Some('E') | Some('K') => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Zone {
    pub level: u32,
    pub next_in: Option<u32>,
    /// 5 giây cuối trước khi đóng viền tiếp theo.
    pub warn: bool,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ZonesBounds {
    pub store_max_y: i32,
    pub checkout_min_y: i32,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Blackout {
    pub mode: bool,
    pub active: bool,
    pub ends_in: u32,
    pub vision_radius: u32,
    pub flashlight_range: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Shelf {
    pub x: i32,
    pub y: i32,
    /// `type` = loại hàng, hoặc `"eggs"` với kệ cà chua.
    #[serde(rename = "type")]
    pub kind: String,
    /// Kệ cà chua (4 ô dùng chung 1 khay).
    pub egg: bool,
    pub station: Option<Rect>,
    pub stock: u32,
    pub refill_in: u32,
    pub refill_total: u32,
    pub busy: bool,
    pub sale: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FlashSale {
    pub x: i32,
    pub y: i32,
    #[serde(rename = "type")]
    pub kind: String,
    pub ends_in: u32,
    pub discount: f64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Counter {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    /// Ô Thu ngân phải đứng để nhận đơn.
    pub spot: Pos,
    /// Đội đang giữ quầy (0/None = trống).
    pub taken_by: Option<u8>,
    /// Quầy bị khoá sau khi đội huỷ đơn lúc đang nhận.
    pub lock: Option<CounterLock>,
    pub queue: Vec<Customer>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CounterLock {
    pub team: u8,
    pub ends_in: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Customer {
    pub amount: u32,
    pub items: HashMap<String, u32>,
    pub look: u32,
    /// Khách bỏ về khi `anger >= patience`.
    pub anger: u32,
    pub patience: u32,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(default, rename_all = "camelCase")]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Khoảng cách Manhattan.
    pub fn dist(self, other: Pos) -> i32 {
        (self.x - other.x).abs() + (self.y - other.y).abs()
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn cells(&self) -> impl Iterator<Item = Pos> {
        let (x, y, w, h) = (self.x, self.y, self.w, self.h);
        (0..h).flat_map(move |dy| (0..w).map(move |dx| Pos::new(x + dx, y + dy)))
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DirCell {
    pub x: i32,
    pub y: i32,
    pub dir: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Escalator {
    pub dir: String,
    pub cells: Vec<Pos>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Elevator {
    pub id: u32,
    pub a: Pos,
    pub b: Pos,
    pub active: bool,
    pub busy: Vec<bool>,
    pub doors: Vec<ElevatorDoor>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ElevatorDoor {
    pub state: String,
    pub open_in: u32,
    pub close_in: u32,
    pub closed_in: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Team {
    pub id: u8,
    pub team: String,
    /// Tiền hiện có, đơn vị **dollar**.
    ///
    /// Phải là `f64`, không phải `i64`: server trừ 10% khi huỷ đơn và +0.5$
    /// khi cất thùng nên giá trị có phần lẻ (`2.6`). Khai `i64` gây
    /// `invalid type: floating point, expected i64` và bot bỏ qua **mọi**
    /// state sau lần phạt đầu tiên.
    pub money: f64,
    pub score: f64,
    pub revenue: f64,
    pub boxes: u32,
    pub sales: u32,
    pub cancels: u32,
    pub attacks: u32,
    pub hires: u32,
    pub corner: String,
    pub lost: u32,
    pub kills: u32,
    pub thieves: u32,
    pub stored: u32,
    pub rescue: bool,

    // Các trường dưới đây luôn `None` với đội đối thủ.
    pub trap_ready: Option<bool>,
    pub trap_in: Option<u32>,
    pub traps_set: Option<u32>,
    pub trap_kills: Option<u32>,
    pub power: Option<u32>,
    pub power_max: Option<u32>,
    pub blast_in: Option<u32>,

    pub speed_level: u32,
    pub invis_in: u32,
    pub shield_in: u32,
    pub coins: u32,

    pub spawn: Pos,
    pub manager_spawn: Pos,
    pub hire_spot: Pos,
    pub connected: bool,
    pub order: Option<Order>,
    pub orders: Vec<Order>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Order {
    /// Tên Thu ngân giữ đơn: `manager` hoặc `manager2`.
    pub cashier: String,
    pub counter: u32,
    pub amount: u32,
    pub items: HashMap<String, u32>,
    /// Số món đã mang về quầy, **theo loại hàng**.
    ///
    /// Tài liệu ghi "collected (đã mang về quầy)" dễ hiểu nhầm thành số đếm,
    /// nhưng JSON thật là object: `{"coffee_tea": 1}`. Từng khai `u32` nên
    /// parse thất bại (`invalid type: map, expected u32`) khi trận có đơn.
    pub collected: HashMap<String, u32>,
    pub sale_items: u32,
    /// `taking` → `waitStaff` → `picking` → `packing`
    pub stage: String,
    pub progress: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Unit {
    pub id: String,
    /// Tên dùng để gửi lệnh: `manager`, `manager2`, `staff`, `staff2`, `guard`.
    pub name: String,
    pub team: u8,
    pub role: String,
    pub x: i32,
    pub y: i32,
    pub facing: String,
    /// Số tick mỗi bước — lẻ (vd 3.75), đổi khi đội uống nước tăng lực.
    pub move_delay: f64,
    pub move_cooldown: f64,
    pub speed: u32,
    pub riding: Option<String>,
    pub order: Option<Order>,
    pub stunned: u32,
    pub shocked: bool,
    pub immune: u32,
    pub charges: u32,
    pub attack_ready_in: u32,
    pub basket: Option<HashMap<String, u32>>,
    pub sale_items: u32,
    pub carrying_box: bool,
    pub has_cart: bool,
    pub has_egg: bool,
    pub egg_ready_in: u32,
    pub cart_ready_in: u32,
    pub picking: Option<Picking>,
    pub lifting: Option<Lifting>,
    /// Đang trong thang máy hộp (chỉ đội mình thấy).
    pub in_elevator: Option<InElevator>,
}

impl Unit {
    pub fn pos(&self) -> Pos {
        Pos::new(self.x, self.y)
    }

    /// Đang chờ bước — lệnh đi gửi tick này sẽ bị bỏ.
    pub fn waiting_step(&self) -> bool {
        self.move_cooldown > 0.0
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Picking {
    #[serde(rename = "type")]
    pub kind: String,
    pub progress: u32,
    pub total: u32,
    pub shelf: Pos,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Lifting {
    pub x: i32,
    pub y: i32,
    pub progress: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InElevator {
    pub to: Pos,
    pub out_in: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Robot {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub dir: String,
    /// `SPEED` | `SHIELD` | `INVIS` | `ZAP`
    pub item: String,
    pub stunned: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FloorItem {
    pub x: i32,
    pub y: i32,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Thief {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub dir: String,
    /// `None` = không tự trốn.
    pub leaves_in: Option<u32>,
    pub stunned: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Leak {
    pub id: u32,
    pub shelf: Pos,
    pub cells: Vec<Pos>,
    pub ends_in: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Trap {
    pub id: u32,
    pub team: u8,
    pub x: i32,
    pub y: i32,
    /// Còn bao nhiêu tick nữa bẫy có hiệu lực.
    pub armed_in: u32,
    pub expires_in: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Fire {
    pub team: u8,
    pub cells: Vec<Pos>,
    pub ends_in: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Zap {
    pub team: u8,
    pub unit: String,
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub ends_in: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Director {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub dir: String,
    pub stunned: u32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Coin {
    pub x: i32,
    pub y: i32,
    pub value: u32,
}

/// Cà chua / thùng / xe đẩy đang bay.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Projectile {
    pub id: u32,
    pub team: u8,
    pub x: i32,
    pub y: i32,
    pub dir: String,
    pub left: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Drop {
    pub x: i32,
    pub y: i32,
    pub items: HashMap<String, u32>,
    pub expires_in: u32,
}

// ---------------------------------------------------------------------------
// Message bot gửi đi
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct Login<'a> {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub team: &'a str,
    /// Phiên bản tài liệu bot được viết theo (không bắt buộc).
    pub version: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<&'a str>,
}

impl<'a> Login<'a> {
    pub fn new(team: &'a str, version: &'a str) -> Self {
        Self {
            kind: "login",
            team,
            version,
            code: None,
            password: None,
        }
    }

    pub fn with_code(mut self, code: &'a str) -> Self {
        self.code = Some(code);
        self
    }

    pub fn with_password(mut self, password: &'a str) -> Self {
        self.password = Some(password);
        self
    }
}
