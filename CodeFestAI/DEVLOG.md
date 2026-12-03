# Nhật ký phát triển — BOTfest Rust bot

## Phiên 2026-12-02: build thành công & chạy trận đầy đủ đầu tiên

**Điều kiện**: Smart App Control đã tắt (`VerifiedAndReputablePolicyState = 0`).
Trước đó SAC chặn `rust-lld` khiến không build được.

### Trạng thái hiện tại

| Hạng mục | Kết quả |
|---|---|
| `cargo build --release` | OK |
| `cargo clippy -- -D warnings` | sạch |
| `cargo test --release` | **37/37 pass** |
| Trận đầy đủ | 2165 tick, không crash, không lỗi parse |
| Kết quả trận | **LOSE** · `$4.6` · 1 đơn · 0 kill / 1 mất |

### Hiệu năng (release build)

| Chỉ số | Giá trị |
|---|---|
| `decide` trung bình | **233 µs** |
| `decide` max | 68 989 µs (69 ms — có 1 lần spike) |
| Ngân sách tick | 100 000 µs |
| Tỉ lệ dùng trung bình | **0,23 %** |

Max 69 ms là bất thường — cần điều tra. Có thể do:
- Tick đầu trận (cost map dựng lần đầu, cache lạnh)
- Một lần A* phải duyệt toàn lưới khi đường bị chặn hoàn toàn

### 7 bug thật đã tìm & sửa

| # | Bug | Triệu chứng | Sửa |
|---|---|---|---|
| 1 | A* gọi `idx()` trước `reset()` | `width = 0` → mọi tìm đường trả `None`, bot đứng yên | Đảo thứ tự |
| 2 | A* chặn ô đích có người | Không tới được quầy khi Thu ngân đứng đó | Miễn `extra_block` cho `goal_i` |
| 3 | `Order.collected` khai `u32` | JSON thật là `HashMap` → **bỏ qua mọi state** | `HashMap<String, u32>` |
| 4 | `to_dollars(money)` | Hiện `$0.03` thay vì `$3` | `money` là dollar, không chia 100 |
| 5 | Ô thang máy `E` được coi là đi được | Nhân viên "teleport" nửa bản đồ, mất mục tiêu | Loại `Elevator` khỏi `walkable`, block trong cost map |
| 6 | Utility AI dao động lên-xuống | Manhattan hoà khi có tường chắn → staff đi UP/DOWN vô tận | `walk_dist()` tính vật cản |
| 7 | **`Team.money` khai `i64`** | Server gửi `2.6` sau phạt −10% → `invalid type: floating point` → **bỏ qua mọi state** | `f64` cho `money`/`score`/`revenue` |

### Bug nghiêm trọng nhất

Bug #3 và #7 có cùng dạng: **parse fail âm thầm** làm bot bỏ qua toàn bộ state,
chạy nhưng không làm gì. `#[serde(default)]` không cứu được vì kiểu sai.

**Bài học**: phải có test parse trên state thật ở **mọi giai đoạn trận**:
- Lúc chờ (chưa có đơn)
- Đang nhận đơn (`stage: taking`)
- Đang lấy hàng (`picking`)
- Đã có hàng (`basket`)
- Sau khi bị phạt (money lẻ)

### Vấn đề còn lại: chỉ kiếm được $2 trong 5 phút

Bot hoàn thành đúng **1 đơn** trong 3000 tick. Trung bình cần ~30-50 tick/đơn
nếu mọi thứ suôn sẻ → phải làm được 60-100 đơn. Thực tế chỉ 1.

**Giả thuyết**:
1. Nhân viên bị kẹt/mất thời gian di chuyển dài (map 35×15, tốc độ 3.75 tick/ô).
2. `handoff_target` chọn ô cạnh Thu ngân nhưng bị người khác chiếm.
3. Utility AI chọn "an toàn" (weight 0.40) thay vì "kiếm tiền" khi hai điểm gần nhau.
4. Nhân viên cầm cà chua (bug đã sửa nhưng cần verify).

### Việc cần làm tiếp

1. **Đo chi tiết vòng đời 1 đơn**: log timestamp lúc nhận đơn → giao bill → bắt đầu pick
   → pick xong → về quầy → packing xong. Xem mất bao nhiêu tick ở khâu nào.
2. **Đơn giản hoá trước, tối ưu sau**: viết một `order_loop` mệnh lệnh chắc chắn
   (không qua Utility AI) để đảm bảo baseline > 20$/trận, rồi mới để Utility AI tối ưu.
3. **Điều tra max 69 ms** — thêm log khi `decide` > 5 ms để biết khâu nào chậm.
4. Mục tiêu: **> 30$ trong 5 phút**.

### Ghi chú vận hành

- **Tên đội phải mới mỗi lần chạy** — trùng tên thì server đòi `token`.
- Server: `cd BOTfest-LuyenTap-v1.0.5 && node server.js --auto`
- Bot: `target\release\CodeFestAI.exe --host 127.0.0.1 --team "<ten moi>" --verbose`
- Test: `cargo test --release`
