# Lịch sử thay đổi

Số phiên bản dạng `LỚN.VỪA.NHỎ`:

- **LỚN** (1.x → 2.0): đổi cách giao tiếp, bot cũ có thể không chạy được.
- **VỪA** (1.0 → 1.1): đổi/thêm luật, bản đồ, thông số. Bot cũ vẫn chạy nhưng nên xem lại chiến thuật.
- **NHỎ** (1.0.0 → 1.0.1): sửa lỗi, không đổi luật.

## v1.0.5 – 02/12/2026

- **Ném bẫy:** `{"trap":"RIGHT"}` ném bẫy xa tối đa **3 ô** theo hướng chọn (`trapDist` 1–3 để gần hơn); `{"trap":true}` vẫn đặt dưới chân như cũ. Bẫy không còn bắt buộc nằm ở chỗ mình vừa đứng.
- ⚠️ **Siêu bẫy hại cả 2 đội:** người nhà đứng trên tia nổ hoặc bước vào lửa siêu bẫy của chính đội mình cũng bị loại. Kéo người nhà ra trước lúc nổ.
- **Người mới thuê ra đòn** (ném, đẩy xe, đấm) thì mất miễn nhiễm ngay.
- **Người đang tàng hình không bị đấm trúng.**
- **Huỷ đơn lúc đang nhận** (không bị phạt) thì quầy đó khoá với đội mình 3 giây.
- **BTC tạm dừng được trận** khi có sự cố; lúc dừng mọi thứ đứng yên, lệnh gửi bị bỏ qua.
- **BTC kick được 1 đội** và cấm vào lại một thời gian.
- **Gói luyện tập tự báo có bản mới:** máy có mạng thì màn xem trận hiện dải vàng khi web hướng dẫn có bản mới hơn.
- **Bot nên khai phiên bản lúc đăng nhập:** `{"type":"login",…,"version":"1.0.5"}`. Cũ hơn server thì `welcome` có `outdated: true` + `upgrade`; BTC thấy trên màn Admin. Không khai vẫn chơi bình thường.
- **Sửa lỗi:** thang cuốn không còn cuốn người vào viền sân sắp bo; bot gửi lệnh đều đặn lúc chờ trận / tạm dừng không còn bị ngắt vì "spam lệnh".

## v1.0.4 – 01/12/2026

- **Nhiều trận cùng lúc trên 1 server:** mỗi trận 1 phòng, chung IP:cổng. `welcome` thêm trường `room`. Bot cũ không phải sửa.
- **Tự luyện trên server BTC:** đăng nhập không mã tự ghép cặp; muốn đấu đội cụ thể gửi `"room":"<tên phòng>"`.
- **Bo hẹp sân sớm hơn:** sau 1 phút 30 giây (đồng hồ còn 03:30), cứ 45 giây 1 lần: 03:30, 02:45, 02:00, 01:15, 00:30 (5 lần). `config.zoneStartTicksLeft` = 2100.
- **Ném thùng xa hơn, không giới hạn tầm:** đầu trận 5 ô, cứ 45 giây +1 ô, không tối đa (cuối trận 11 ô). `config.boxRangeStart` = 5, `config.boxThrowRange` = `null`.
- **Cà chua nổ lan rộng dần:** đầu trận 3 ô, cứ 1 phút mỗi đầu +1 ô (5, 7, 9, 11), không tối đa. `config.eggSplashStart` = 3, `config.eggSplashEveryTicks` = 600.

## v1.0.3 – 30/11/2026

- **Mốc thắng: 99$.** `winCents` = 9900.
- **Hàng hoá ít hơn:** chỉ khoảng 1/4 sân; mỗi khách mua đúng 1 món ($2/đơn); sân còn dưới 5 món thì xe nhập thêm 5 món.
- **Thu ngân không phải đi tìm khách:** đứng quầy trống 1 giây thì khách được đưa sang.
- **Đội hình:** vào trận 1 Thu ngân, 1 Nhân viên, 1 Bảo vệ; trên sàn tối đa 2 người.
- **Không đi xuyên người:** mỗi ô chỉ 1 người.
- **Giao bill/giao hàng:** Nhân viên đứng ngay bên trái/phải Thu ngân.
- **Đấm:** chỉ trúng đối thủ ngay bên trái/phải.
- **Thang máy hộp (mới):** 1 cặp hộp 2 bên sân.
- **Kho, bãi xe đẩy, kệ cà chua to 2×2 ô.**
- **Trứng đổi thành cà chua** (chỉ đổi hình, luật giữ nguyên; tên trường vẫn `egg`).
- **Bẫy:** 15 giây/cái (trước 30 giây). Kẻ trộm dẫm bẫy thì bị bắt, đội đặt +3$.
- **Kẻ trộm không tự trốn mất.**
- **Siêu bẫy:** lửa cháy 1,3 giây, bước vào lửa đang cháy cũng bị loại.
- **Tàng hình và lưới điện: 10 giây.**
- **Ném thùng:** tầm tăng dần từ 3 ô lên tối đa 7 ô.
- **Bo hẹp sân sớm hơn:** bắt đầu khi đồng hồ còn 03:00.
- **Đội trong giải bắt buộc có mật khẩu.**

## v1.0.2 – 29/11/2026

- **Giới hạn người:** tối đa 2 Nhân viên, 1 Bảo vệ, 2 Thu ngân.
- **Đi nhanh hơn 20%** (3.75 tick/bước).
- **Robot 15 giây 1 con**, thêm vật phẩm tàng hình và lưới điện.
- **Giáp chặn mọi sát thương**, kể cả lưới điện, rò rỉ điện, bo hẹp sân.
- Gói luyện tập chọn được chế độ (`--theme`).

## v1.0.1 – 29/11/2026

- **Đi chậm hơn** (4.5 tick/bước); nước tăng lực dùng cho cả đội, giữ tới hết trận.
- **Loại được người đối thủ: +1$**, đội bị loại −1$.
- **Chế độ trận ngẫu nhiên:** Cơ bản, Lễ hội, Tết (lì xì), Mùa đông (không Giám đốc).
- **Bo hẹp sân** đổi thành "khu vực đang làm vệ sinh"; bãi xe đẩy dời vào trong.
- **Rò rỉ điện:** choáng 5 giây (trước 10 giây).

## v1.0.0 – 28/11/2026

Bản phát hành đầu tiên.

- Bản đồ 33 × 13 ô; 3 vai: Thu ngân, Nhân viên, Bảo vệ.
- Kiếm tiền bằng nhận đơn, lấy hàng, giao hàng; đối kháng bằng trứng, xe đẩy, thùng, đấm, bẫy, siêu bẫy.
- Sự kiện: cúp điện, bo hẹp sân, rò rỉ điện, Giám đốc rơi tiền, kẻ trộm, robot, FLASH SALE.
- Thắng: chạm mốc tiền trước, hoặc nhiều tiền hơn sau 5 phút.
- Đăng nhập bằng mã đội + mật khẩu; luyện tập không cần mã.
