# Giao thức kết nối & gửi lệnh

Bot mở kết nối TCP tới server BTC, gửi/nhận **JSON, mỗi message một dòng** (kết thúc `\n`, mã hoá UTF-8). Cổng mặc định `5000`.

## Lưu ý kỹ thuật

- Server gửi trạng thái mỗi 100 ms, mỗi dòng dài 50–80 KB: đọc **trọn từng dòng** (đọc tới `\n`), đừng giả định 1 lần đọc socket = 1 message.
- Mỗi tick gửi tối đa 1 dòng lệnh. Gửi quá 20 dòng/tick bị bỏ qua; quá 300 dòng/tick bị ngắt kết nối.
- Lệnh có tác dụng ở tick kế tiếp. Không gửi gì = nhân vật đứng yên.

## 1. Login

**Trận chính thức (BTC tạo trận):** BTC đưa mã vào trận gồm 3 chữ số (mã SKU cố định cả giải). Bot phải gửi:

```json
{"type":"login","team":"Ten Doi Cua Ban","code":"482"}
```

Nếu BTC cấp mật khẩu:

```json
{"type":"login","team":"CEN1","code":"123","password":"123456"}
```

- Đúng mã thì vào đúng màu đội BTC đã xếp.
- Sai mã/thiếu mã: server trả `{"type":"error","message":"Sai mã vào trận…"}` rồi ngắt kết nối. Sai 5 lần trong 1 phút → máy bị khoá đăng nhập 1 phút.
- Chỉ vào được khi BTC đưa trận đội bạn lên sân; vào sớm nhận lỗi "Chưa tới lượt".
- Rớt mạng: kết nối lại bằng đúng mã + mật khẩu **hoặc** `token` nhận trong `welcome` lần đầu. Không có token/mật khẩu thì chỉ vào lại được từ đúng máy cũ. **Lưu `token`.**

**Phòng mở (tự luyện):** không cần mã.

```json
{"type":"login","team":"Ten Doi Cua Ban"}
```

- `team` tối đa 32 ký tự, có dấu được.
- **Nên gửi thêm `version`** = phiên bản tài liệu bot được viết theo, ví dụ `{"type":"login","team":"Ten Doi","version":"1.0.5"}` (không bắt buộc). Nếu cũ hơn server, `welcome` có `"outdated": true` và `upgrade` (lời nhắc); BTC cũng thấy trên màn Admin. Bot vẫn được chơi bình thường.
- Server trả `{"type":"welcome","version":"1.0.4","room":"2","id":1,"team":"Ten Doi","token":"9f3a…","config":{...}}`.
- Tự ghép cặp: server đưa vào phòng có 1 đội đang chờ; không có thì mở phòng mới. Đủ 2 đội tự đếm ngược 5 giây vào trận, hết trận 15 giây tự đấu trận mới.
- Muốn đấu đội cụ thể: cả 2 bot gửi cùng `"room":"<tên phòng>"` (tối đa 20 ký tự).

**Nhiều trận cùng lúc:** server chạy nhiều trận song song (mỗi trận 1 phòng), chung 1 IP:cổng. Đăng nhập bằng mã thì server tự đưa vào đúng phòng. `welcome.room` cho biết số phòng.

### Các message server gửi về

| `type` | Khi nào | Nội dung |
|---|---|---|
| `welcome` | Đăng nhập thành công | `version`, `room`, `id` (1 = Xanh, 2 = Đỏ), `team`, `token`, `config`; nếu bot khai `version` cũ hơn server thì có `outdated: true` + `upgrade` |
| `state` | Mỗi 100 ms (cả lúc chờ, đếm ngược, đang đấu) | Trạng thái trận. Chỉ khi `status = "running"` lệnh mới có tác dụng. `paused: true` khi BTC tạm dừng |
| `start` | Lúc trận bắt đầu | `config` |
| `pause` / `resume` | BTC **tạm dừng** / cho trận **tiếp tục** (sự cố, khiếu nại) | Không có payload. Trong lúc dừng server vẫn gửi `state` (`paused: true`, `tick` đứng yên) nhưng **bỏ qua mọi lệnh**; cứ gửi lệnh bình thường, không bị ngắt |
| `end` | Hết trận | `winner` (1, 2 hoặc `null` = hoà), `reason` |
| `error` | Đăng nhập sai, gửi sai, **BTC kick đội** (kèm cấm vào lại một thời gian) | `message` (tiếng Việt). Bị kick/cấm thì server ngắt kết nối: **đừng cho bot tự đăng nhập lại liên tục** |

## 2. Gửi lệnh (theo tên nhân vật)

Mỗi lệnh là `"tên nhân vật": lệnh`. Tên không tồn tại hoặc lệnh sai thì bị bỏ qua (không báo lỗi).

```json
{"manager": "LEFT", "staff": {"pick": "UP"}, "staff2": "DOWN", "guard": {"lift": "RIGHT"}}
```

| Ai | Lệnh |
|---|---|
| Tất cả | `"UP"` `"DOWN"` `"LEFT"` `"RIGHT"` `"STAY"` hoặc `{"move":"UP"}` |
| Thu ngân | `"CANCEL"`: huỷ đơn |
| Thu ngân | `{"hire":"cashier"}` / `{"hire":"staff"}` / `{"hire":"guard"}`: thuê thêm người, phải đứng ở điểm thuê |
| Nhân viên | `{"pick":"LEFT"}`: lấy hàng (hoặc cà chua) ở ô ngay sát theo hướng đó |
| Nhân viên | `{"punch":"LEFT"}` / `{"punch":"RIGHT"}`: đấm đối thủ ngay bên trái/phải; `{"punch":true}`: tự đấm bên có đối thủ |
| Nhân viên | `{"throw":"RIGHT"}`: ném cà chua đang cầm |
| Bảo vệ | `{"lift":"RIGHT"}`: nhấc thùng carton ngay sát |
| Bảo vệ | `{"push":"RIGHT"}`: đẩy xe đẩy lao thẳng |
| Bảo vệ | `{"throw":"RIGHT"}`: ném thùng đang bê |
| Nhân viên, Bảo vệ | `{"trap":"RIGHT"}`: **ném bẫy** tối đa 3 ô theo hướng đó (`"trapDist":1..3` để gần hơn); `{"trap":true}` hoặc `"TRAP"`: đặt bẫy dưới chân. Gộp được với lệnh đi: `{"move":"UP","trap":"LEFT"}` |

## 3. Nhịp gửi lệnh

- Lệnh chỉ có tác dụng trong tick kế tiếp, server không xếp hàng lệnh. Nhân vật đang chờ bước (`moveCooldown` > 0) thì lệnh đi bị bỏ, nên **mỗi tick hãy gửi lại hướng muốn đi**.
- Mỗi tick nên gửi 1 dòng chứa lệnh cho mọi nhân vật.
- Nhận đơn và đóng gói không cần lệnh: Thu ngân chỉ cần đứng yên ở ô thu ngân.

## 4. Di chuyển & va chạm

- Mỗi ô chỉ 1 người: không đi xuyên qua nhau, không đứng chung ô (cả 2 đội). Bước vào ô có người thì đứng yên.
- 2 người cùng bước vào 1 ô trống trong cùng tick: chỉ 1 người vào được.
- Đi ngược chiều nhau thì không đổi chỗ được.
- Ngoại lệ: người đang tàng hình không chặn đối thủ.
- Robot, kẻ trộm, Giám đốc không chặn ai.
- Thu ngân 2 đội không vượt qua nhau được ở khu thu ngân.

## 5. Ngôn ngữ & thư viện gợi ý

| Ngôn ngữ | Kết nối TCP | JSON |
|---|---|---|
| Python | `socket` | `json` |
| JavaScript / TypeScript | `node:net` | `JSON` |
| Java / Kotlin | `java.net.Socket` | Gson, Jackson, org.json |
| C# | `System.Net.Sockets.TcpClient` | `System.Text.Json` |
| C++ | POSIX/Winsock, Boost.Asio | nlohmann/json |
| C | POSIX/Winsock | cJSON |
| Go | `net` | `encoding/json` |
| Rust | `std::net::TcpStream` | serde_json |
| PHP | `stream_socket_client` | `json_decode` |
| Ruby | `TCPSocket` | `json` |
| Swift | Network / Foundation | `JSONSerialization`, Codable |
| Dart | `dart:io Socket` | `dart:convert` |

## 6. Tự luyện tập

1. Cài Node.js LTS (18 trở lên).
2. Mở server: `Mo_Server.bat` (Windows) / `Mo_Server.command` (macOS) / `node server.js --auto`.
   - Tuỳ chọn: `--port 5001`, `--http 8091`, `--tick 25` (chạy nhanh gấp 4), `--no-leak`, `--theme tet` (`basic`/`le-hoi`/`mua-dong`/`tet`).
3. Trình duyệt mở `http://localhost:8090` xem trận; `http://localhost:8090/admin` chọn chế độ.
4. Chạy 2 bản bot với 2 tên khác nhau, kết nối `127.0.0.1:5000`, không cần mã. Đủ 2 đội tự đếm ngược 5 giây.
5. Hết trận bot cứ giữ kết nối, 15 giây sau server tự mở trận mới. **Xoá trí nhớ trận cũ khi nhận `start`.**

Ngày thi: kết nối IP BTC (cổng 5000), gửi kèm mã SKU + mật khẩu.
