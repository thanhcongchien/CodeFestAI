# Tổng quan giải đấu & cách chơi

## Game là gì?

Server của BTC chạy trận đấu. Mỗi đội viết **1 chương trình bot**; bot kết nối tới server qua mạng, mỗi 0,1 giây nhận trạng thái sân đấu và gửi lệnh cho các nhân vật của đội. Không ai điều khiển bằng tay.

Siêu thị có **17 quầy thu ngân**; mỗi quầy có hàng khách xếp chờ, màn chiếu chỉ hiện khách đang được phục vụ (bot vẫn thấy cả hàng trong `counters[].queue`).

- **2 đội** đối đầu trên cùng 1 sân, bản đồ đối xứng, xếp ngẫu nhiên mỗi trận.
- **5 phút** mỗi trận. Chạm 99$ trước là thắng ngay.
- **TCP + JSON**, mỗi message 1 dòng. Ngôn ngữ nào cũng chơi được.
- **0 code mẫu** — đội tự thiết kế chiến thuật.

## 3 vai nhân vật

| Nhân vật | Tên lệnh | Việc |
|---|---|---|
| Thu ngân | `manager` (thuê thêm: `manager2`) | Đứng vào quầy để **nhận đơn**, chờ hàng về rồi **đóng gói, giao hàng**. Có thể **huỷ đơn** và **thuê thêm người**. Mỗi Thu ngân giữ **1 đơn riêng**. Khi đội hết Nhân viên và hết tiền thì được vào siêu thị tự lấy hàng (cứu đội) |
| Nhân viên bán hàng | `staff` (thuê thêm: `staff2`; cùng lúc tối đa 2) | **Nhận bill**, đi **lấy hàng ở các kệ**, mang về. Có thể **ném cà chua**, **đấm** đối thủ, **đặt bẫy** |
| Bảo vệ | `guard` (cùng lúc tối đa 1; bị loại thì thuê lại) | **Nhấc thùng carton** rồi mang vào kho (+0,5$) **hoặc ném** vào đối thủ. Có thể lấy **xe đẩy** húc đối thủ, bắt kẻ trộm, **đặt bẫy** |

Vào trận mỗi đội có sẵn **3$, 1 Thu ngân, 1 Nhân viên và 1 Bảo vệ**. Trên sàn (siêu thị) cùng lúc tối đa 2 người (Nhân viên + Bảo vệ, tự chọn vai), nên chỉ thuê được khi có người bị loại.

## Vòng đời 1 đơn hàng

Thu ngân nhận đơn (1 giây) → Nhân viên tới nhận bill → Lấy đủ món trên kệ → Mang về quầy → Đóng gói (2 giây) → +2$ mỗi món.

## Tiền (tóm tắt)

| Khoản | Tiền |
|---|---|
| Giao xong 1 đơn | + giá trị bill: mỗi khách mua đúng 1 món, **2$** |
| Cất 1 thùng carton vào kho | +0,5$ |
| Bảo vệ bắt được kẻ trộm | +3$ |
| Nhặt tiền Giám đốc làm rơi | +1$ mỗi đồng (Tết: bao lì xì $1 hoặc $2) |
| Loại được 1 người đối thủ | +1$ (đội bị loại −1$) |
| Huỷ đơn / khách bỏ về | −10% giá trị đơn |
| Thuê thêm 1 người | −3$ |

Tiền không bao giờ âm; tiền về 0 không bị thua.

## Lịch thi đấu chính thức

Bảng thi đấu cụ thể (đội nào gặp đội nào) công bố **06/12/2026**.

| Ngày | Sự kiện |
|---|---|
| **06/12** (CN) | Công bố bảng thi đấu, chia bảng |
| **07–09/12** (T2–T4) | **Vòng 1** — Sáng 10:00–11:30 · Chiều 15:00–16:30 |
| **10/12** (T5) | Công bố luật & map luyện tập Vòng 2 |
| **14–16/12** (T2–T4) | **Vòng 2** — Chiều 15:00–16:30 |

## Thể thức Giải CEN Retail

64 đội, loại trực tiếp theo nhánh. Vòng 1 bốc thăm ngẫu nhiên; thắng trận nào đi tiếp theo nhánh của trận đó.

| Vòng | Số đội | BO |
|---|---|---|
| Vòng 1–2 | 64 → 32 → 16 | BO1 (1 ván) |
| Vòng 3 – Bán kết | 16 → 8 → 4 → 2 | BO3 (thắng 2 ván) |
| Chung kết | 2 | BO5 (thắng 3 ván) |

1 ván = 5 phút, hoặc tới khi 1 đội chạm 99$.

Chuỗi: Vòng 1 (64 đội, BO1) → Vòng 2 (32, BO1) → Vòng 3 (16, BO3) → Vòng 4 (8, BO3) → Bán kết (4, BO3) → Chung kết (2, BO5) → 🏆

**Mỗi vòng một map mới**, nâng cấp dần theo vòng. Tài liệu và gói luyện tập hiện tại **chỉ dành cho VÒNG 1**.

## Ngày thi đấu (cần lưu ý)

- Mỗi đội nhận riêng từ BTC: **mã SKU 3 chữ số** (cố định cả giải) và **mật khẩu**.
- Nối vào **WiFi do BTC thông báo**, địa chỉ IP server BTC gửi riêng, cổng **5000**.
- Khi BTC gọi trận của đội, chạy bot. Thẻ đội sáng lên = đã kết nối. Đủ 2 đội đếm ngược 5 giây vào trận.
- Rớt mạng: chạy lại bot với đúng mã + mật khẩu (kể cả giữa trận).
