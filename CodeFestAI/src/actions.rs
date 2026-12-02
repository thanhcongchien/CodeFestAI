//! Lệnh gửi cho server, dựng theo format `{"manager":"LEFT","staff":{"pick":"UP"}}`.
//!
//! Mỗi tick gửi **một dòng** chứa lệnh cho mọi nhân vật. Tên nhân vật phải
//! đúng `units[].name`; tên sai hoặc lệnh sai thì server bỏ qua (không báo lỗi).

use serde_json::{Map, Value};

/// Hành động cấp cao mà tầng quyết định chọn ra, trước khi chuyển thành lệnh
/// gửi server. Dùng chung cho Utility AI (`utility.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Move(Dir),
    Pick(Dir),
    Lift(Dir),
    Throw(Dir),
    Push(Dir),
    TrapHere,
    ThrowTrap(Dir, u8),
    Punch(Dir),
    Hire(&'static str),
    Cancel,
    Stay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Dir {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
    Stay = 4,
}

impl Dir {
    /// Khôi phục từ byte đã lưu trong mảng `prev_dir` của planner.
    pub fn from_byte(b: u8) -> Self {
        match b {
            0 => Dir::Up,
            1 => Dir::Down,
            2 => Dir::Left,
            3 => Dir::Right,
            _ => Dir::Stay,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Dir::Up => "UP",
            Dir::Down => "DOWN",
            Dir::Left => "LEFT",
            Dir::Right => "RIGHT",
            Dir::Stay => "STAY",
        }
    }

    /// `STAY` — không phải hướng di chuyển thật.
    pub fn is_stay(self) -> bool {
        self == Dir::Stay
    }

    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
            Dir::Stay => (0, 0),
        }
    }

    pub fn from_delta(dx: i32, dy: i32) -> Option<Dir> {
        match (dx, dy) {
            (0, -1) => Some(Dir::Up),
            (0, 1) => Some(Dir::Down),
            (-1, 0) => Some(Dir::Left),
            (1, 0) => Some(Dir::Right),
            _ => None,
        }
    }

    pub fn opposite(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
            Dir::Stay => Dir::Stay,
        }
    }

    pub fn all() -> [Dir; 4] {
        [Dir::Up, Dir::Down, Dir::Left, Dir::Right]
    }
}

/// Tập lệnh của một tick, serialize thành đúng một dòng JSON.
#[derive(Debug, Default)]
pub struct Commands {
    entries: Map<String, Value>,
}

impl Commands {
    pub fn new() -> Self {
        Self {
            entries: Map::new(),
        }
    }

    fn insert(&mut self, unit: &str, value: Value) {
        self.entries.insert(unit.to_string(), value);
    }

    pub fn move_dir(&mut self, unit: &str, dir: Dir) {
        self.insert(unit, Value::String(dir.as_str().to_string()));
    }

    pub fn stay(&mut self, unit: &str) {
        self.move_dir(unit, Dir::Stay);
    }

    pub fn pick(&mut self, unit: &str, dir: Dir) {
        let mut m = Map::new();
        m.insert("pick".into(), Value::String(dir.as_str().to_string()));
        self.insert(unit, Value::Object(m));
    }

    pub fn punch(&mut self, unit: &str, dir: Dir) {
        let mut m = Map::new();
        m.insert("punch".into(), Value::String(dir.as_str().to_string()));
        self.insert(unit, Value::Object(m));
    }

    pub fn throw(&mut self, unit: &str, dir: Dir) {
        let mut m = Map::new();
        m.insert("throw".into(), Value::String(dir.as_str().to_string()));
        self.insert(unit, Value::Object(m));
    }

    pub fn lift(&mut self, unit: &str, dir: Dir) {
        let mut m = Map::new();
        m.insert("lift".into(), Value::String(dir.as_str().to_string()));
        self.insert(unit, Value::Object(m));
    }

    pub fn push(&mut self, unit: &str, dir: Dir) {
        let mut m = Map::new();
        m.insert("push".into(), Value::String(dir.as_str().to_string()));
        self.insert(unit, Value::Object(m));
    }

    /// Đặt bẫy dưới chân.
    pub fn trap_here(&mut self, unit: &str) {
        let mut m = Map::new();
        m.insert("trap".into(), Value::Bool(true));
        self.insert(unit, Value::Object(m));
    }

    /// Ném bẫy theo hướng (từ v1.0.5, bay tối đa 3 ô).
    pub fn throw_trap(&mut self, unit: &str, dir: Dir, dist: Option<u8>) {
        let mut m = Map::new();
        m.insert("trap".into(), Value::String(dir.as_str().to_string()));
        if let Some(d) = dist {
            m.insert("trapDist".into(), Value::Number(d.into()));
        }
        self.insert(unit, Value::Object(m));
    }

    pub fn hire(&mut self, unit: &str, role: &str) {
        let mut m = Map::new();
        m.insert("hire".into(), Value::String(role.to_string()));
        self.insert(unit, Value::Object(m));
    }

    pub fn cancel(&mut self, unit: &str) {
        self.insert(unit, Value::String("CANCEL".to_string()));
    }

    /// Gộp thêm một lệnh vào cùng entry của nhân vật (vd đi + đặt bẫy).
    pub fn with_extra(&mut self, unit: &str, key: &str, value: Value) {
        let entry = self
            .entries
            .entry(unit.to_string())
            .or_insert_with(|| Value::Object(Map::new()));

        if !entry.is_object() {
            let dir = entry.take();
            let mut m = Map::new();
            m.insert("move".into(), dir);
            *entry = Value::Object(m);
        }
        if let Some(m) = entry.as_object_mut() {
            m.insert(key.to_string(), value);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Xoá toàn bộ lệnh để tái sử dụng buffer giữa các tick.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Một dòng JSON, không kèm `\n`.
    pub fn to_json(&self) -> String {
        if self.entries.is_empty() {
            return "{}".to_string();
        }
        Value::Object(self.entries.clone()).to_string()
    }
}

impl From<Dir> for Value {
    fn from(d: Dir) -> Value {
        Value::String(d.as_str().to_string())
    }
}
