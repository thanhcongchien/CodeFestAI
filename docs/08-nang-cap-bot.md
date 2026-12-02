# Nâng cấp bot giữa các phiên bản

> Cách giao tiếp (TCP, JSON mỗi dòng, login, tên lệnh) **không đổi** giữa các bản v1.0.x. Bot cũ vẫn chạy được nhưng nên cập nhật chiến thuật.

## Tải bản vá

Đang có gói cũ → tải bản vá đúng phiên bản, giải nén, **kéo cả thư mục bản vá vào TRONG thư mục gói cũ**, bấm đúp `Va_Loi.command` (macOS) / `Va_Loi.bat` (Windows). Kiểm tra `welcome.version` phải là bản mới.

## v1.0.4 → v1.0.5

| Thay đổi | Bot cần làm |
|---|---|
| ⚠️ **Siêu bẫy hại CẢ 2 ĐỘI:** người nhà đứng trên tia nổ hoặc bước vào lửa siêu bẫy của chính đội mình cũng bị loại (không cộng/trừ tiền) | Khi `teams[].blastIn` khác `null`, đọc `blastPreview` và **kéo người nhà ra khỏi các ô đó**; không bước vào ô trong `fires` |
| **Ném bẫy:** `{"trap":"RIGHT"}` bay thẳng, rơi cách 3 ô (`config.trapThrowRange` = 3); `"trapDist":1\|2` để gần hơn. Gặp vật cản/làn an toàn/vùng bo thì rơi ở ô trống cuối cùng; ô ngay cạnh bị chắn thì không ném được | Bot cũ vẫn chạy (đặt dưới chân). Nên chuyển sang ném: đặt dưới chân thì đối thủ chỉ cần né ô bạn vừa đứng là tránh hết bẫy |
| **Người mới thuê ra đòn thì mất miễn nhiễm ngay** (ném/đẩy/đấm khi `immune` > 0 → `immune` = 0) | Đừng dựa vào 3 giây miễn nhiễm để vừa tấn công vừa đứng chắn đòn |
| **Người đang tàng hình không bị đấm trúng** (vẫn mất lượt đấm) | Đối thủ `teams[].invisIn` > 0 thì đừng phí lượt đấm |
| **Huỷ đơn lúc đang nhận** → quầy khoá với đội bạn 3 giây. Trường mới `counters[].lock` = `{team, endsIn}`; `config.cancelLockTicks` = 30 | Huỷ xong thì sang quầy khác hoặc chờ hết `endsIn` |
| **Kho:** người đối thủ đang tàng hình trong kho không chặn Bảo vệ bạn vào | Không cần sửa |
| **Thang máy:** cửa do người đối thủ đang ẩn mở thì vẫn hiện `closed` phía bạn | Đừng dựa vào trạng thái cửa để đoán đối thủ sắp ra |
| **Thang cuốn** lúc `zone.warn`: dừng ngay trước viền sắp đóng | Không cần sửa |

### Message / trường mới (bot chỉ cần chịu được)

- **Tạm dừng:** BTC có thể tạm dừng trận. Bot nhận `pause` / `resume`; trong lúc dừng `state.paused` = `true`, `tick` đứng yên, **mọi lệnh bị bỏ qua**. Cứ gửi lệnh như bình thường, không bị ngắt.
- **Khai phiên bản lúc login (nên làm):** `"version":"1.0.5"`. Cũ hơn server thì `welcome` có `outdated: true` + `upgrade`; BTC thấy trên Admin. Không khai vẫn chơi bình thường.
- **Bị kick:** bot nhận `error` rồi bị ngắt, kèm cấm vào lại một thời gian. **Đừng cho bot tự đăng nhập lại liên tục.**

### Sửa lỗi

- Bot gửi lệnh đều đặn lúc **chờ trận / hết trận / tạm dừng** không còn bị ngắt vì "spam lệnh".

## v1.0.3 → v1.0.4

Bot cần chú ý:

| Thay đổi | Bot cần làm |
|---|---|
| Ném thùng xa hơn, không giới hạn tầm: đầu 5 ô, cứ 45 giây +1 ô (05:00→5 … 00:30→11). `config.boxThrowRange` = `null` | Đọc `boxRange` mỗi tick; chịu được `boxThrowRange = null` |
| Cà chua nổ lan rộng dần: đầu 3 ô, cứ 1 phút mỗi đầu +1 ô (tới 11 ô) | Tính vùng nổ theo `eggSplash`; tránh tự loại cuối trận |
| Bo hẹp sớm hơn: từ 03:30, cứ 45 giây (5 lần) | Đọc `zone.nextIn`/`zone.warn`, không viết cứng mốc giờ |

Server nhiều trận cùng lúc (bot không phải sửa): `welcome.room` mới; tự luyện không mã; muốn đấu đội cụ thể gửi `"room"`.

## v1.0.2 → v1.0.3 (có nhiều thay đổi quan trọng)

| Thay đổi | Bot cần làm |
|---|---|
| Mỗi khách mua đúng 1 món ($2/đơn); hàng chỉ ~1/4 sân; sân còn dưới 5 món thì thêm 5 | Tối ưu số đơn/phút, đi đường ngắn, tranh hàng gắt; đọc `stock` |
| Vào trận 1 Thu ngân + 1 Nhân viên + 1 Bảo vệ; trên sàn tối đa 2 người | Bỏ logic thuê Bảo vệ đầu trận |
| Bẫy 15 giây/cái | Đặt bẫy nhiều hơn, đi cẩn thận |
| Lửa siêu bẫy cháy 1,3 giây (`fires`) | Coi ô trong `fires` là tường tới khi `endsIn` = 0 |
| Tàng hình & lưới điện 10 giây | Cập nhật thời gian |
| Bo hẹp từ 03:00 | Đọc `zone.nextIn` |
| Ném thùng tăng dần 3→7 ô | Đừng giả định 7 ô ngay |
| Kẻ trộm dẫm bẫy bị bắt, đội đặt +3$ | Đặt bẫy trên đường trộm |
| Kẻ trộm không tự trốn (`leavesIn` = null) | Chịu được `null` |
| **Không đi xuyên người** | Coi ô có người (cả đồng đội) là vật cản |
| **Giao bill/giao hàng:** đứng cạnh trái/phải Thu ngân | Sửa đích đến thành ô (x±1, 12) |
| **Đấm:** chỉ trúng ngay trái/phải | Sửa điều kiện đấm |
| **Thang máy hộp (mới)** | Ô `E` đi vào được; đọc `elevators` mỗi tick |
| Kho/bãi xe/kệ cà chua to 2×2 ô | Cập nhật tìm đường |
| Thu ngân không phải đi tìm khách | Đứng yên ở quầy gần điểm giao |
| Mốc thắng 99$ | Đọc `config.winCents` |
| `trapsSet`/`trapReady`/`trapIn` của đối thủ luôn `null` | Bỏ đọc các trường này của đối thủ |

## v1.0.1 → v1.0.2

| Thay đổi | Bot cần làm |
|---|---|
| Giới hạn người: 2 Thu ngân, 2 Nhân viên, 1 Bảo vệ | Đọc `config.roleMax` |
| Tốc độ gốc 3.75 tick/bước | Đọc `units[].moveDelay` |
| Robot 15 giây, thêm `INVIS` 20%, `ZAP` 10% | Xử lý 2 giá trị `item` mới |
| Tàng hình (`INVIS`) | Khi đối thủ tàng hình: nhớ vị trí cũ, né; khi mình tàng hình: lúc tốt để áp sát |
| Lưới điện (`ZAP`), trường `zaps` | Né ô `|dx|≤radius` & `|dy|≤radius`; nhặt lưới thì lao vào đối thủ |
| Giáp chặn mọi sát thương | Có giáp = an toàn để tấn công |

## v1.0.0 → v1.0.1

| Thay đổi | Bot cần làm |
|---|---|
| Tốc độ chậm còn 2/3 (4.5 tick/bước) | Đọc `moveDelay`/`moveCooldown` |
| Nước tăng lực cả đội, giữ tới hết trận | Săn robot `SPEED` |
| `config.speedStep`/`minMoveDelay` bỏ → `speedBonus`/`speedMaxStacks` | Đổi sang trường mới |
| Chế độ trận ngẫu nhiên `config.theme` | Đọc `theme` ở `welcome` và mỗi `start` |
| Loại đối thủ +1$ / bị loại −1$ | Tấn công có lời |
| Bãi xe đẩy dời khi bo hẹp | Đọc `cartDepots` mỗi tick |
| Rò rỉ điện choáng 5 giây | Đọc `stunned` |
