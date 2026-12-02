# AGENTS.md — BOTfest · Giải CEN Retail

Hướng dẫn cho AI agent làm việc trong repo này. Đọc file này trước khi sửa code, viết bot hoặc trả lời câu hỏi về dự án.

---

## 1. Mục tiêu tổng thể

Viết **1 chương trình bot** kết nối TCP/JSON tới server thi đấu, điều khiển các nhân vật siêu thị của đội để **kiếm nhiều tiền nhất trong 5 phút**. Đội nào chạm **99$** trước là thắng ngay; hết giờ thì đội nhiều tiền hơn thắng.

- Thi đấu LAN nội bộ, **64 đội**, loại trực tiếp theo nhánh.
- **Vòng 1: 07–09/12/2026** (BO1). Tài liệu và gói luyện tập hiện tại **chỉ dành cho VÒNG 1**.
- Phiên bản hiện hành: **v1.0.5** (02/12/2026).

> Mọi công việc hiện tại xoay quanh **VÒNG 1 / v1.0.5**.

> Website `botfest-cen-retail.vercel.app` có thể còn cache `version.json` ở bản cũ; **nguồn chuẩn là gói luyện tập trong repo** (`BOTfest-LuyenTap-v1.0.5/`).

---

## 2. Bản đồ thư mục quan trọng

| Đường dẫn | Vai trò |
|---|---|
| `BOTfest-LuyenTap-v1.0.5/` | **Gói luyện tập hiện hành** (server giống hệt server thi đấu) — nguồn chuẩn |
| `BOTfest-LuyenTap-v1.0.5/server.js` | **Engine game cốt lõi** (~119 KB, đã minify) |
| `BOTfest-LuyenTap-v1.0.5/tournament.js` | Logic đấu giải / nhánh đấu |
| `BOTfest-LuyenTap-v1.0.5/maps/vong1.json` | Bản đồ mẫu Vòng 1 |
| `BOTfest-LuyenTap-v1.0.5/TAI_LIEU_LUAT_CHOI.md` | **Luật + giao thức đầy đủ** (nguồn chuẩn nhất) |
| `BOTfest-LuyenTap-v1.0.5/THAY_DOI.md` | Lịch sử thay đổi phiên bản |
| `BOTfest-LuyenTap-v1.0.5/NANG_CAP_*.md` | Hướng dẫn nâng cấp bot giữa các bản |
| `BOTfest-LuyenTap-v1.0.5/public/` | Viewer/màn hình xem trận (render.js, index.html, admin.html, sound.js, demo.js) |
| `BOTfest-LuyenTap-v1.0.4/` | Gói cũ — chỉ giữ để đối chiếu, **không dùng để phát triển** |
| `docs/` | Tài liệu đã crawl từ website, chia nhỏ theo chủ đề (đọc mục 3) |
| `graphify-out/` | Knowledge graph của source (graph.html, graph.json, GRAPH_REPORT.md) |
| `chien_luoc_phat_trien_bot_botfest.md` | Phân tích chiến lược & kiến trúc (Gemini) — đọc mục 6 |

---

## 3. Thứ tự đọc tài liệu khi cần hiểu sâu

1. **`BOTfest-LuyenTap-v1.0.4/TAI_LIEU_LUAT_CHOI.md`** — nguồn chuẩn về luật, giao thức, cấu trúc state, lệnh.
2. **`docs/`** — bản chia nhỏ dễ tra cứu:
   - `docs/01-tong-quan-giai.md` — tổng quan, lịch, thể thức.
   - `docs/02-luat-choi-day-du.md` — luật chơi đầy đủ.
   - `docs/03-giao-thuc-ket-noi.md` — TCP/JSON, login, bảng lệnh.
   - `docs/04-cau-truc-du-lieu-state.md` — ý nghĩa từng trường state/welcome.
   - `docs/05-thong-so-config.md` — bảng thông số `config`.
   - `docs/06-che-do-tran.md` — 4 chế độ trận.
   - `docs/07-lich-su-thay-doi.md` — changelog.
   - `docs/08-nang-cap-bot.md` — nâng cấp bot giữa các bản.
   - `docs/09-bang-dau-lich-thi.md` — bảng đấu/lịch/kết quả.
   - `docs/10-faq.md` — lỗi thường gặp.
   - `docs/12-version-tai-ve.md` — phiên bản & link tải.
3. **`server.js` + `tournament.js`** — đọc khi cần xác minh cơ chế chính xác.
4. **`graphify-out/GRAPH_REPORT.md`** và mở **`graphify-out/graph.html`** — xem cấu trúc liên kết code.

> Lưu ý: `server.js` bị **minify** (tên biến rút gọn), nên ưu tiên đọc tài liệu + `docs/` trước; chỉ dùng code để đối chiếu.

---

## 4. Giao thức kết nối (tóm tắt nhanh)

- **TCP**, cổng mặc định **5000**. JSON **mỗi message một dòng**, kết thúc `\n`, mã hoá **UTF-8**.
- Server gửi `state` **mỗi 100 ms** (1 tick = 100 ms). Mỗi dòng state dài **50–80 KB** → phải đọc trọn tới `\n` (buffer + cắt dòng), không giả định 1 lần đọc = 1 message.
- Mỗi tick gửi **tối đa 1 dòng lệnh**. Lệnh có hiệu lực ở tick kế tiếp; server **không xếp hàng lệnh** → mỗi tick phải gửi lại hướng muốn đi.
- Không gửi gì = nhân vật đứng yên.

### Login

```json
// Luyện tập (không cần mã)
{"type":"login","team":"Ten Doi"}

// Thi đấu (BTC cấp mã SKU 3 số + mật khẩu)
{"type":"login","team":"CEN1","code":"123","password":"..."}
```

Server trả `welcome` (chứa `id`, `token`, `config`). **Lưu `token`** để kết nối lại khi rớt mạng.

### Message server gửi

| type | Ý nghĩa |
|---|---|
| `welcome` | Đăng nhập thành công (`id` = 1 Xanh / 2 Đỏ, `token`, `config`) |
| `state` | Mỗi 100 ms. Lệnh chỉ có hiệu lực khi `status == "running"` |
| `start` | Trận bắt đầu (kèm `config`) |
| `end` | Hết trận (`winner`, `reason`) |
| `error` | Lỗi (`message` tiếng Việt) |

### Lệnh theo nhân vật

```json
{"manager":"LEFT","staff":{"pick":"UP"},"guard":{"lift":"RIGHT"}}
```

| Ai | Lệnh |
|---|---|
| Tất cả | `"UP" "DOWN" "LEFT" "RIGHT" "STAY"` hoặc `{"move":"..."}` |
| Thu ngân (`manager`) | `"CANCEL"` · `{"hire":"cashier"\|"staff"\|"guard"}` |
| Nhân viên (`staff`) | `{"pick":hướng}` · `{"punch":hướng/true}` · `{"throw":hướng}` |
| Bảo vệ (`guard`) | `{"lift":hướng}` · `{"push":hướng}` · `{"throw":hướng}` |
| Nhân viên & Bảo vệ | `{"trap":true}` hoặc `"TRAP"` |

---

## 5. Luật chơi cốt lõi (tóm tắt nhanh)

### 3 vai nhân vật

| Vai | Tên lệnh | Nhiệm vụ |
|---|---|---|
| Thu ngân | `manager` (thêm: `manager2`) | Nhận đơn, đóng gói, giao hàng, huỷ đơn, thuê người |
| Nhân viên | `staff` (thêm: `staff2`) | Nhận bill, lấy hàng, giao hàng, ném cà chua, đấm, đặt bẫy |
| Bảo vệ | `guard` | Bê thùng vào kho (+0.5$) hoặc ném, đẩy xe, bắt trộm (+3$), đặt bẫy |

### Tiền

| Khoản | Tiền |
|---|---|
| Giao xong 1 đơn (mỗi khách 1 món) | **+2$** |
| Cất 1 thùng carton vào kho | +0.5$ |
| Bảo vệ bắt kẻ trộm | +3$ |
| Nhặt tiền Giám đốc rơi | +1$/đồng (Tết: $1–$2/bao) |
| Loại 1 người đối thủ | +1$ (đội bị loại −1$) |
| Huỷ đơn / khách bỏ về | −10% giá trị đơn |
| Thuê 1 người | −3$ |

Vào trận: **3$**, 1 Thu ngân + 1 Nhân viên + 1 Bảo vệ. Trên sàn tối đa **2 người** (Nhân viên + Bảo vệ, tự chọn vai) + 2 Thu ngân.

### Bản đồ

- 33×13 ô (mảng `map` 35×15 kể cả tường). `x` sang phải, `y` xuống dưới, `map[y][x]`.
- Đối xứng trái–phải qua cột `x=17`. 2 đội 2 bên (ngẫu nhiên).
- Khu siêu thị `y=1..11` (Nhân viên & Bảo vệ); khu thu ngân `y=12..13` (Thu ngân). `zones.storeMaxY=11`, `zones.checkoutMinY=12`.
- Hàng hoá `S` trên hàng lẻ (1,3,5,7,9); lối đi hàng chẵn; `y=11` là làn an toàn.
- Kho `K` 2x2 ở (17,1)-(18,2); bãi xe đẩy 2x2 ở 2 góc trên; 4 kệ cà chua 2x2; 4 thang cuốn; 1 cặp thang máy hộp `E`.

### Quy trình 1 đơn

Thu ngân nhận đơn (đứng yên 1s) → Nhân viên giao bill (đứng cạnh trái/phải Thu ngân) → lấy hàng (`pick`, đứng yên 1s) → mang về → đóng gói (2s) → +2$.

### Sự kiện & cơ chế quan trọng

- **Cúp điện** 3 lần (15–20s): chỉ thấy trong tầm nhìn 5×5 + đèn pin + khu thu ngân.
- **Bo hẹp sân** từ 03:30, cứ 45s (5 lần): viền ngoài thành `#`, đứng trong viền khi đóng = bị loại.
- **Rò rỉ điện** 1–3 lần/phút quanh kệ: bước vào = choáng 5s.
- **Robot** 15s/con: SPEED 40% / SHIELD 30% / INVIS 20% / ZAP 10%.
- **Kẻ trộm**: Bảo vệ đứng cùng ô mới bắt được (+3$).
- **Giám đốc**: phút 2 rơi tiền (chế độ Tết phát lì xì 4 lần; Mùa đông không có).
- **FLASH SALE** 20s/ô: lấy hàng sale thì bill bị −0.5$.
- **Bẫy ngầm** 15s/cái: **ném** bằng `{"trap":"RIGHT"}` (3 ô, `trapDist` 1–3) hoặc `{"trap":true}` đặt dưới chân; **siêu bẫy** khi đủ 10 power (đấm/cà chua/xe đẩy +1 power).
- ⚠️ **Siêu bẫy hại cả 2 đội** — người nhà đứng trên tia/lửa cũng bị loại; dùng `blastPreview` + `blastIn` để kéo người nhà ra.
- **Thùng carton**: đầu trận 3 thùng, cứ 10s +3, tối đa 10; tầm ném tăng dần (5→11 ô).
- **Cà chua**: nổ lan rộng dần (3→11 ô).
- **Cứu đội**: hết Nhân viên + hết tiền → Thu ngân tự vào siêu thị lấy hàng. Mất Thu ngân cuối = thua.
- **Tạm dừng:** BTC có thể `pause`/`resume`; lúc dừng `state.paused = true`, mọi lệnh bị bỏ qua.

Chi tiết đầy đủ: đọc `docs/02-luat-choi-day-du.md` và `docs/04-cau-truc-du-lieu-state.md`.

---

## 6. Chiến lược & kiến trúc đề xuất (từ `chien_luoc_phat_trien_bot_botfest.md`)

### Chọn công nghệ

- **Ưu tiên Rust thuần** nếu muốn mô phỏng nhiều nhánh tương lai / đấu tập headless với độ ổn định cao nhất khi thi LAN.
- **Dùng JS/TS (Node.js)** nếu muốn đồng bộ cấu trúc dữ liệu với `server.js` và lặp chiến thuật nhanh.
- **Kiến trúc kết hợp (JS/Python + Rust)** chỉ khi thực sự cần tách tầng offline/online và đã đo kỹ chi phí IPC.

### Kiến trúc bot 3 tầng (thích nghi, không bị bắt bài)

1. **World & Threat Layer** — mỗi tick chuẩn hoá `state` thành grid layers: danger map theo thời gian, resource/objective map, opponent model.
2. **Strategic Utility / Mode Arbiter** — chấm điểm utility để chuyển chế độ động:
   - **"Ăn cỏ"** (farm/giữ nhịp) khi an toàn, đang dẫn điểm, chưa đủ vị thế.
   - **"Ăn thịt"** (săn hạ gục/ép giao tranh) khi đối thủ yếu, ở góc hẹp, hoặc mình đang nắm vật phẩm kết liễu.
   - **Phòng thủ/kiểm soát** khi bị bao vây, thiếu tài nguyên, cần bảo toàn lợi thế cuối trận.
   - Dùng **hysteresis** để tránh đổi chế độ liên tục.
3. **Tactical Planner & Short-horizon Simulator** — sinh ứng viên hành động, mô phỏng ngắn vài bước để loại nước đi tự sát/kẹt đường, chọn hành động kỳ vọng cao nhất.

### Lộ trình gợi ý

1. Mổ xẻ luật & giao thức.
2. Baseline bot an toàn (kết nối LAN ổn định, di chuyển không kẹt, né nguy hiểm cơ bản).
3. Nâng cấp bộ não 3 tầng + tự đấu (sparring) với các bot giả lập chuyên biệt.
4. Tối ưu biên + chuẩn bị thi LAN (log, hiệu năng, theo dõi bản vá).

---

## 7. Quy tắc khi làm việc

- **Bám theo `state`/`config`, không viết cứng số.** Đọc `config` mỗi khi nhận `welcome` và `start`.
- **Đọc trọn từng dòng JSON** (tới `\n`), đừng giả định 1 lần đọc socket = 1 message.
- **Gửi lệnh lại mỗi tick** khi nhân vật đang chờ bước (`moveCooldown > 0`).
- **Không phụ thuộc `public/render.js`** — đó chỉ là lớp hiển thị; logic bot bám theo state + `TAI_LIEU_LUAT_CHOI.md`.
- **`server.js` đã minify** — đọc tài liệu/`docs/` trước, code chỉ để đối chiếu cơ chế.
- Bot do đội tự viết thuộc quyền sở hữu của đội; **không chia sẻ gói luyện tập ra ngoài** (xem `BAN_QUYEN.txt`).
- Khi sửa code, giữ nguyên quy ước đang có; sau khi đổi code thì chạy test/typecheck/build để xác minh.

---

## 8. Build Rust (toolchain & lệnh)

Bot Rust nằm ở **`CodeFestAI/`** (crate `CodeFestAI`, `edition = "2024"`). Hướng dẫn riêng cho crate này ở `CodeFestAI/AGENTS.md`.

### Môi trường đã xác minh

| Thành phần | Giá trị |
|---|---|
| rustc / cargo | **1.100.1** |
| Toolchain mặc định | `stable-x86_64-pc-windows-msvc` |
| MSVC toolset | 14.44.35207 (Build Tools 2022) |
| Windows SDK | 10.0.22621.0 |
| Edition hỗ trợ | 2024 (cần Rust ≥ 1.85) |

**Cargo không nằm trên PATH của shell không tương tác.** Luôn dùng đường dẫn đầy đủ:

```powershell
$env:Path = "$env:Path;$env:USERPROFILE\.cargo\bin"
# hoặc gọi trực tiếp
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build
```

### Lệnh build / kiểm tra

Chạy trong `CodeFestAI/`:

```powershell
cargo build                 # build debug
cargo build --release       # build release — dùng bản này khi thi đấu
cargo run                   # chạy thử
cargo check                 # kiểm tra nhanh, không sinh binary (nhanh nhất khi đang sửa)
cargo clippy -- -D warnings # lint (đã cài sẵn cargo-clippy)
cargo fmt                   # format (đã cài sẵn rustfmt)
cargo test                  # chạy test
```

**Sau mỗi lần sửa code phải chạy tối thiểu `cargo check`** (hoặc `cargo build`) và `cargo clippy -- -D warnings` trước khi coi là xong.

### Dependency

Crate hiện **chưa có dependency nào**. Cho bot BOTfest cần thêm:

```toml
[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

Chỉ dùng crate thuần Rust để tránh rắc rối linker. Tránh crate cần build C/C++ (`*-sys`) trừ khi thật cần — chúng phụ thuộc MSVC toolchain và dễ vỡ khi mang sang máy thi đấu khác.

### Sự cố đã gặp và cách xử lý

| Triệu chứng | Nguyên nhân | Xử lý |
|---|---|---|
| `linker 'link.exe' not found` | Thiếu MSVC Build Tools | Đã cài — nếu máy khác gặp: `winget install Microsoft.VisualStudio.2022.BuildTools --override "--add Microsoft.VisualStudio.Component.VC.Tools.x86.x64"` |
| Link lỗi thiếu `kernel32.lib` | Thiếu Windows SDK | Thêm component `Microsoft.VisualStudio.Component.Windows11SDK.22621` bằng **Visual Studio Installer chạy as Administrator** (`vs_installer.exe modify` trả exit 5007 nếu thiếu quyền) |
| `cargo: command not found` | Shell chưa nạp PATH | Dùng đường dẫn đầy đủ `~/.cargo/bin/cargo.exe` |
| `rustup-init.exe` trong `D:\Rust` | Chỉ là file cài đặt | Bỏ qua — Rust đã cài ở `~/.cargo` và `~/.rustup` |

### Quy ước code Rust cho bot

- **Không `unwrap()` trên dữ liệu từ server.** Dùng `?` với `Result`, hoặc `unwrap_or`/`match` cho giá trị có thể thiếu. Một panic = mất cả trận.
- **Không chặn (block) quá 100 ms mỗi tick.** Đọc socket ở thread riêng, xử lý ở thread chính; dùng `std::sync::mpsc` hoặc `crossbeam` để chuyển state.
- **Buffer theo dòng, không theo lần đọc.** Mỗi dòng `state` dài 50–80 KB — đọc vào `Vec<u8>`, cắt tại `\n`, rồi `serde_json::from_slice`.
- **Struct `state` khai `#[serde(default)]`** cho mọi trường có thể vắng (cúp điện, đối thủ tàng hình…), tránh vỡ parse khi server ẩn dữ liệu.
- **Đọc `config` từ `welcome`/`start`, không hardcode số.** Luật có thể đổi giữa các vòng.
- **Log ra stderr, không stdout**, để không lẫn với dữ liệu nếu sau này pipe.
- Build bằng `--release` khi đo hiệu năng hoặc thi đấu; debug chậm hơn nhiều lần.
