# AGENTS.md — crate `CodeFestAI`

Bot Rust cho **BOTfest · Giải CEN Retail**. Đọc file này trước khi sửa code trong crate.

Bối cảnh game, luật chơi và giao thức đầy đủ nằm ở **`../Agents.md`** và **`../docs/`**. File này chỉ nói về crate Rust.

---

## 1. Trạng thái hiện tại

```
CodeFestAI/
├── Cargo.toml          # edition 2024, serde + serde_json
├── src/
│   ├── lib.rs          # khai báo module, BOT_VERSION, DECIDE_BUDGET
│   ├── main.rs         # vòng lặp: net → decide → gửi lệnh
│   ├── net.rs          # L1: reader thread + newest-wins slot
│   ├── protocol.rs     # L2: struct map JSON → Rust
│   ├── config.rs       # L2: 100 trường config
│   ├── world.rs        # L2: lưới phẳng 1D, buffer tái sử dụng
│   ├── history.rs      # L2: bộ nhớ ngắn hạn 4 tick
│   ├── rules.rs        # L2: toàn bộ điều kiện luật game
│   ├── actions.rs      # L3: Dir, Action, Commands
│   ├── strategy.rs     # L3: Mode Arbiter farm/hunt/defend + hysteresis
│   ├── pathfind.rs     # L3: Weighted A* (cost map)
│   ├── utility.rs      # L3: Utility AI — chấm điểm hành động bằng consideration
│   ├── decision.rs     # L3: Behavior Tree selector + gọi Utility AI
│   └── guard.rs        # L3: Guardrail hạ cấp lệnh
└── tests/
    ├── protocol_test.rs
    ├── rules_test.rs
    └── fixtures/       # state thật từ server v1.0.5
```

Bot **đã chạy được** logic đầy đủ: nhận đơn → lấy hàng → giao → đóng gói; né nguy hiểm; thuê người; bám chế độ farm/hunt/defend.

---

## 2. Kiến trúc 3 lớp — đọc trước khi sửa bất cứ gì

### Layer 1 — Kết nối & I/O (`net.rs`)

- **Reader thread** sở hữu nửa đọc socket. Parse từng dòng, ghi `state` vào slot.
- **Newest-wins**: state cũ bị ghi đè. Main luôn xử lý state mới nhất, không "đánh lệch nhịp quá khứ".
- **Main thread** chỉ lấy state, tính toán, ghi lệnh.
- Sự kiện (`welcome`/`start`/`end`/`pause`/`resume`/`error`) đi qua `sync_channel` riêng.
- `line_buf` cấp 128 KB **một lần**, tái sử dụng suốt trận.

### Layer 2 — Mô hình hoá & luật

| Module | Trách nhiệm |
|---|---|
| `protocol.rs` | Struct map JSON. Mọi struct `#[serde(default)]`, trường có thể vắng là `Option<T>` |
| `config.rs` | 100 trường luật. **Không hardcode số ở chỗ khác** |
| `world.rs` | Lưới phẳng `Vec<u8>` (`y*width+x`), `rebuild()` tái sử dụng buffer |
| `history.rs` | 4 tick gần nhất: hướng địch, số tick đứng chững |
| `rules.rs` | **Toàn bộ luật**. Tầng quyết định không tự suy luận luật |
| `scoring.rs` | Trọng số suy từ công thức thắng-thua + mô phỏng vùng nổ cà chua |

### Layer 3 — Quyết định

Cấu trúc là **Behavior Tree selector + Utility AI**:

```text
Selector
├─ Sequence [stunned?] → STAY               (phản xạ cứng)
├─ Sequence [đứng ô chết?] → thoát hiểm      (phản xạ cứng)
└─ Utility AI → chọn hành động điểm cao nhất  (đổi chiến thuật mượt)
```

Thứ tự chạy trong tick, **đừng đảo**:

1. `select_action()` — BT selector: choáng → STAY; ô chết → thoát; còn lại → Utility AI.
2. `utility::best_action()` — sinh mọi ứng viên, chấm điểm từng cái:
   `score = Σ weight_mode × consideration`, mỗi consideration 0..=1:
   - **Safety** — hành động có giữ nhân vật sống không (trọng số cao nhất khi defend).
   - **Profit** — có kiếm tiền không (farm).
   - **Threat** — có hạ gục đối thủ không (hunt).
   - **Progress** — có tiến tới mục tiêu vai trò không.
3. `build_cost_map()` — gán chi phí ô theo luật cho weighted A*.
4. `guard::sanitize()` — hạ cấp lệnh không an toàn trước khi gửi.
5. `main.rs` — vượt `DECIDE_BUDGET` (60 ms) thì gửi `STAY` cho tất cả.

---

## 2b. Chọn crate AI — quyết định dựa trên dữ liệu thật

Đã kiểm tra `crates.io` dependency của từng crate trên arewegameyet.rs:

| Crate | Deps thực tế | Phán quyết |
|---|---|---|
| `pathfinding` 4.16 | indexmap, rustc-hash, thiserror, num-traits, integer-sqrt — thuần Rust | **Dùng được** (dự phòng) |
| `big-brain` 0.22 | **`bevy ^0.15` không optional** | **LOẠI** — kéo cả engine game |
| `bonsai-bt` 0.14 | petgraph/serde/tungstenite đều optional | Dùng được nhưng thừa |
| `npc-engine-core` 0.1 | downcast-rs, log, ordered-float, rand, rand_chacha, serde | Loại ở giai đoạn này |
| `navmesh` 0.12 | ngừng 2022, thiết kế NavMesh 3D | Không khớp |
| `steering` 0.1 | 24 star, ngừng 2018 | Không khớp |
| `graco` 0.1 | 3 star, ngừng 2021 | Không khớp |
| `piston-ai_behavior` 0.33 | ngừng 2023 | Không khớp |
| `chess-engine` 0.1 | domain cờ vua | Không khớp |

**Kết luận: tự viết, zero dependency.**

- **A\* tự viết** (`pathfind.rs`, ~230 dòng): lưới chỉ 525 ô, cần kiểm soát chính xác hàm cost gắn với luật (lửa, bẫy, làn an toàn). Dùng `pathfinding` sẽ phải map `Grid` của họ sang luật của mình — nhiều code hơn là tự viết.
- **Utility scoring tự viết** (`scoring.rs` + `strategy.rs`): `big-brain` kéo bevy nên loại thẳng. Mô hình chấm điểm thì giữ — đó là phần giá trị.
- **Không MCTS**: tick 100 ms đã tốn phần lớn cho parse 50–80 KB. Economy đơn giản (đơn +2$, kill +1$) → heuristic tốt hơn MCTS nông trên cùng ngân sách.
- **Không Behavior Tree**: chuỗi ưu tiên chỉ 5 nhánh, `match` lồng nhau đọc rõ hơn và không tốn dependency.

---

## 2. Lệnh build

> **Windows trên máy này bật Smart App Control** (`VerifiedAndReputablePolicyState = 1`), chặn mọi file không ký số — gồm **`rust-lld`** (linker) nên **không build được Rust trên Windows**. Build trong **WSL2**: xem `../tools/wsl/README.md`.

```powershell
wsl -d Ubuntu -- bash /mnt/d/UnityProjects/CodeFest2026/tools/wsl/sync.sh --test
```

Trong WSL (filesystem Linux, nhanh hơn `/mnt/d` nhiều):

| Lệnh | Khi nào dùng |
|---|---|
| `cargo check` | **Mặc định sau mỗi lần sửa** — nhanh nhất, không sinh binary |
| `cargo clippy -- -D warnings` | Bắt buộc trước khi coi là xong |
| `cargo build` | Cần chạy thử |
| `cargo build --release` | Đo hiệu năng / thi đấu |
| `cargo test` | Chạy test (đã có fixture state thật) |
| `cargo fmt` | Format trước khi commit |

**Định nghĩa "xong"** = `cargo check` pass + `cargo clippy -- -D warnings` pass + `cargo fmt` đã chạy.

### Cập nhật bot để launcher chạy code Rust mới

Launcher không chạy trực tiếp source `.rs`; nó khởi chạy binary release trong `target/release/` (`CodeFestAI.exe` trên Windows). Vì vậy, sau mọi thay đổi Rust ảnh hưởng đến bot:

1. Dừng các bot đang chạy trong panel; tiến trình đang chạy không tự nạp code mới.
2. Build lại release binary cho đúng nền tảng launcher:

   ```powershell
   & "$env:USERPROFILE\.cargo\bin\cargo.exe" build --release
   ```

   Chỉ `cargo check`, `cargo test` hoặc `cargo build` debug là chưa đủ để cập nhật binary release mà launcher sử dụng.
3. Khởi chạy lại bot từ panel. Nếu chỉ sửa Rust thì không cần restart Node launcher; nếu sửa `launcher.js` thì cần restart launcher Node.

Mỗi lần biên dịch tạo `BOT_BUILD_ID` mới. Telemetry và decision dump được xếp dưới `logs/<UTC-date>/server-<welcome.version>/bot-<bot-version>/<build-id>/<practice|host|manual>/`, nên dữ liệu được tách theo ngày, phiên bản server thực tế, phiên bản bot, build Rust và chế độ chạy.

Analyzer Rust đọc đệ quy telemetry JSONL, tổng hợp kết quả theo nhóm và xuất dữ liệu từng tick có state, config, command cùng nhãn kết quả trận:

```powershell
& "$env:USERPROFILE\.cargo\bin\cargo.exe" run --release --bin analyze_telemetry -- logs
```

Kết quả mặc định nằm trong `logs/<UTC-date>/analysis/`. Command đã chọn là hành vi của bot hiện tại, không phải nhãn hành động tối ưu; không tự động đổi trọng số từ một tập self-play.

Môi trường đã kiểm chứng trên máy này: rustc 1.100.1, MSVC 14.44.35207, Windows SDK 10.0.22621.0, toolchain `stable-x86_64-pc-windows-msvc`.

---

## 3. Dependency được phép

```toml
[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

- **Chỉ crate thuần Rust.** Crate có build script C/C++ (`*-sys`, `openssl-sys`, `ring`…) sẽ phụ thuộc MSVC toolchain và dễ vỡ khi mang sang máy thi đấu khác.
- Thêm dependency mới thì phải nêu lý do; ưu tiên `std` nếu làm được.

---

## 4. Kiến trúc bắt buộc: tách thread đọc và thread quyết định

Tick là **100 ms**. Không được để việc đọc socket hay parse JSON chặn vòng quyết định.

```
[TCP reader thread]  →  mpsc::channel<State>  →  [main loop: decide]  →  writer
```

- Reader thread: đọc `TcpStream` vào `Vec<u8>`, cắt tại `\n`, `serde_json::from_slice` từng dòng, gửi state mới nhất qua channel.
- Main loop: `recv_timeout` lấy state mới nhất, bỏ qua state cũ còn tồn, tính lệnh, ghi 1 dòng JSON.
- **Không dùng `unwrap()`** trên bất kỳ dữ liệu nào đến từ server. Một panic = mất cả trận. Dùng `?`, `unwrap_or`, hoặc `match`.

---

## 5. Bẫy dữ liệu phải xử lý

Đây là các điểm đã gây lỗi thực tế khi parse `state`:

| Tình huống | Vì sao | Cách xử lý |
|---|---|---|
| Một lần `read()` không phải một message | Dòng `state` dài 50–80 KB, có thể bị chia nhỏ | Buffer `Vec<u8>`, chỉ parse khi thấy `\n` |
| Trường vắng mặt | Cúp điện, đối thủ tàng hình, `trapReady` của đối thủ = `null` | `#[serde(default)]` trên mọi struct |
| `null` xen lẫn kiểu thật | `blastIn`, `boxThrowRange`, `leavesIn`, `trapIn` có thể `null` | Dùng `Option<T>`, không dùng `T` trần |
| Số thực trong trường số nguyên | `moveDelay` = 3.75 (không phải int) | Khai `f32`/`f64` |
| `status` không phải `"running"` | `waiting`/`countdown`/`over`/`paused` | Chỉ gửi lệnh khi `status == "running" && !paused` |
| Server kick / ngắt kết nối | BTC kick đội | **Không tự reconnect liên tục** — log ra stderr rồi thoát với mã lỗi |

**Quy ước log:** ra **stderr**, không stdout, để không lẫn với dữ liệu nếu sau này pipe.

---

## 6. Những gì không được hardcode

- **`config`** — đọc từ `welcome` và mỗi `start`. BTC có thể chỉnh số giữa các vòng.
- **Toạ độ** — map xếp ngẫu nhiên mỗi trận (`kho`, `cartDepots`, `elevators`, `escalators`, `counters`).
- **Tốc độ di chuyển** — đọc `units[].moveDelay`; nó đổi khi đội uống nước tăng lực.
- **Mốc thời gian** — đọc `zone.nextIn`, `blastIn`, `nextRobotIn`; không tính từ tick.
- **Tên nhân vật** — đọc `units[].name` mỗi tick; `staff` có thể chết và người mới thuê tên `staff2`.

---

## 7. Ưu tiên khi code

1. **Không chết.** Bot không panic, không kẹt, không tự disconnect.
2. **Đúng hạn tick.** Mỗi tick gửi 1 dòng lệnh đúng lúc, kể cả khi đang chờ bước.
3. **Kiếm tiền.** Vòng lặp đơn hàng chạy liên tục.
4. **Đối kháng.** Chỉ thêm sau khi 3 mục trên đã ổn định.

Đừng tối ưu chiến thuật khi bot còn có thể panic hoặc trễ tick.

---

## 8. Ba nguyên tắc hiệu năng bắt buộc

Không cần bộ lint/style cầu kỳ ở giai đoạn dò luật — chỉ cần bám ba điều sau.

### 8.1. Không cấp phát bộ nhớ trong vòng lặp tick

Tick là 100 ms và chạy 3000 lần/trận. Cấp phát `Vec`/`HashMap`/`String` mỗi tick sẽ tạo áp lực GC-free nhưng vẫn tốn allocator.

- **Lưới bản đồ là `Vec<u8>` phẳng**, chỉ số `y * width + x`. Không `Vec<Vec<Cell>>`.
- **`World` tái sử dụng buffer**: gọi `world.rebuild(state, cfg.box_speed)` mỗi tick, **không** `World::build()` tạo mới. `rebuild` chỉ `fill(false)` và `clear()` trên `Vec` đã cấp phát.
- **`planner::Searcher` tái sử dụng buffer**: một instance cho cả trận, `toward()` tự `reset()` cờ. Không `HashMap<Pos, _>` trong BFS.
- **Không `HashMap<String, Vec<Pos>>`** cho hàng hoá — dùng chỉ số loại hàng (`products[i]` → `goods_of(i)`).
- Đánh dấu ô đã thăm bằng mảng `Vec<bool>`/`Vec<u32>` theo chỉ số phẳng, không `HashSet<Pos>`.

Kiểm tra: nếu thấy `Vec::new()` / `HashMap::new()` / `.to_string()` bên trong hàm gọi mỗi tick → sai.

### 8.2. Không `unwrap()` ở luồng nhận mạng / parse JSON

Một bản tin bất thường không được làm rớt cả trận.

- Parse dòng lỗi → **log ra stderr rồi bỏ qua dòng đó**, không `panic`.
- `ServerMessage` có `#[serde(other)] Unknown` để message lạ không vỡ parse.
- Mọi struct có `#[serde(default)]`; trường có thể vắng khai `Option<T>`.
- Dữ liệu server (`state`, `config`) không bao giờ `.unwrap()` — dùng `?`, `unwrap_or`, `if let`.
- `unwrap()` chỉ chấp nhận ở `main()` khi khởi động (không đọc được fixture, không bind cổng) và trong test.

### 8.3. Luôn có fallback action

Nếu tính toán sắp chạm ngưỡng thời gian tick, phải trả về hành động mặc định hợp lệ thay vì trễ.

```rust
let budget = Duration::from_millis(60);   // tick 100ms, chừa 40ms cho I/O
let started = Instant::now();
// ...
if started.elapsed() > budget {
    cmds.stay(&unit.name);   // fallback: đứng yên, server luôn chấp nhận
    continue;
}
```

Thang fallback, dùng cái đầu tiên khả thi:

1. Hành động đã tính được một phần (nếu có).
2. **Đứng yên** (`"STAY"`) — luôn hợp lệ, không bao giờ bị loại vì lệnh sai.
3. Hướng hợp lệ đầu tiên trong 4 hướng kề (nếu đang đứng trên ô nguy hiểm).

Không bao giờ: gửi JSON dở dang, gửi 0 dòng khi nhân vật đang chờ bước, hay block chờ tính xong.

