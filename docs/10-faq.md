# Hỏi đáp & lỗi thường gặp

## Mở server báo cổng 5000 đang bị dùng

Trên macOS 12 trở lên, cổng 5000 hay bị *AirPlay Receiver* chiếm. Chạy `node server.js --auto --port 5001` và cho bot kết nối cổng 5001, hoặc tắt AirPlay Receiver trong Cài đặt hệ thống. Ngày thi đấu vẫn dùng cổng 5000 của máy BTC.

## Bot báo "Connection refused" hoặc "timed out"

Server chưa chạy, sai địa chỉ/cổng, hoặc máy bạn và server không cùng mạng. Luyện tập: mở `Mo_Server` trước, kết nối `127.0.0.1:5000`. Ngày thi: kiểm tra đúng WiFi, đúng địa chỉ BTC gửi, mở được trang `http://<IP>:8090/bracket`.

## Bot nhận dữ liệu nhưng không parse được JSON

Một lần đọc socket không phải là một message. Gom dữ liệu vào bộ đệm, cắt theo `\n`, rồi parse từng dòng trọn vẹn. Đọc bằng UTF-8.

## Gửi lệnh mà nhân vật không đi

- Chỉ có tác dụng khi `status` = `"running"`.
- Tên nhân vật phải đúng `units[].name` (ví dụ `staff2`) và là người đội bạn.
- Không ai qua được dây chắn, trừ Nhân viên bước xuống ô ngay cạnh trái/phải Thu ngân đội mình.
- Thu ngân đang nhận đơn phải đứng yên 1 giây.
- Ô có người khác đứng thì không bước vào được.
- Mỗi dòng lệnh phải là JSON hợp lệ và kết thúc `\n`.
- Lệnh chỉ có tác dụng ở tick kế tiếp; nhân vật đang chờ bước (`moveCooldown` > 0) thì lệnh bị bỏ. Gửi lại mỗi tick.

## Lệnh `pick` không lấy được hàng

Phải đứng sát ô hàng, đúng hướng, đứng yên 1 giây. Chỉ lấy được món có trong đơn đội mình đã nhận và còn thiếu. Đang cầm cà chua thì không lấy được hàng. Ô đang có người khác lấy (`busy`) thì phải đợi.

## "Sai mã vào trận", "Sai mật khẩu", "Chưa tới lượt"

Kiểm tra mã và mật khẩu BTC cấp. Nhập sai 5 lần trong 1 phút thì máy bị khoá đăng nhập 1 phút. "Chưa tới lượt" nghĩa là trận trên sân không phải trận của đội bạn.

## Làm sao xem lại bot đã làm gì?

Server ghi lệnh từng trận vào thư mục `logs/` (mỗi dòng: tick, đội, lệnh). Bạn cũng nên tự in log trong bot.

## Có được chia sẻ gói luyện tập hay đăng code server lên GitHub không?

Không. Gói luyện tập (server, giao diện, hình ảnh, âm thanh, tài liệu) chỉ cấp cho các đội của giải để luyện tập. Bot của đội bạn thì đội toàn quyền sử dụng.

## Có được dùng thư viện, AI, nhiều luồng không?

Được, miễn bot tự chạy, không có người điều khiển trong trận, và chỉ giao tiếp với server qua kết nối của đội mình.
