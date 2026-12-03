//! Bot BOTfest — thư viện cho bot.
//!
//! Kiến trúc 3 lớp, mỗi lớp là một nhóm module:
//!
//! **Layer 1 — Kết nối & I/O**
//! - [`net`] — reader thread + newest-wins slot, buffer tái sử dụng
//!
//! **Layer 2 — Mô hình hoá trạng thái & luật**
//! - [`protocol`] — struct map từ JSON server
//! - [`config`] — thông số luật, đọc từ `welcome`/`start`
//! - [`world`] — lưới phẳng 1D, buffer tái sử dụng
//! - [`history`] — bộ nhớ ngắn hạn 4 tick (hướng địch, đứng chững)
//! - [`rules`] — toàn bộ điều kiện luật game, đóng gói thành hàm
//!
//! **Layer 3 — Quyết định**
//! - [`strategy`] — Mode Arbiter: farm / hunt / defend + hysteresis
//! - [`planner`] — BFS tìm đường, buffer tái sử dụng
//! - [`decision`] — Action Scorer theo vai và chế độ
//! - [`guard`] — Guardrail: hạ cấp lệnh không an toàn
//! - [`actions`] — lệnh gửi cho server

// Tên crate do yêu cầu đặt, không đổi sang snake_case.
#![allow(non_snake_case)]

pub mod actions;
pub mod config;
pub mod decision;
pub mod guard;
pub mod history;
pub mod net;
pub mod order_loop;
pub mod pathfind;
pub mod protocol;
pub mod report;
pub mod rules;
pub mod scoring;
pub mod strategy;
pub mod utility;
pub mod world;

/// Phiên bản tài liệu bot được viết theo.
pub const BOT_VERSION: &str = "1.0.5";

/// ID duy nhất cho lần build này, do `build.rs` tạo.
pub const BOT_BUILD_ID: &str = env!("BOT_BUILD_ID");

/// Ngân sách thời gian cho tầng quyết định trong một tick.
pub const DECIDE_BUDGET: std::time::Duration = std::time::Duration::from_millis(60);
