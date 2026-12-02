# BOT Fest · Giải CEN Retail — Tài liệu tổng hợp

Nguồn: https://botfest-cen-retail.vercel.app/ (crawl ngày 01/12/2026, cập nhật v1.0.5 ngày 02/12/2026)
Phiên bản hiện tại: **v1.0.5** (02/12/2026) · Vòng 1

> Website vẫn đang cache `version.json` ở 1.0.4; số liệu trong `docs/` lấy từ **gói luyện tập v1.0.5** trong `BOTfest-LuyenTap-v1.0.5/`.

## Tóm tắt nhanh

- **Thể loại:** đấu game bot, 2 đội đối đầu trên cùng 1 sân siêu thị.
- **Nhiệm vụ:** mỗi đội viết 1 bot điều khiển Thu ngân, Nhân viên bán hàng, Bảo vệ để **kiếm nhiều tiền nhất trong 5 phút**. Chạm **99$** trước là thắng ngay.
- **Giao tiếp:** TCP + JSON, mỗi message 1 dòng (kết thúc `\n`, UTF-8). Server gửi state mỗi 100 ms.
- **Ngôn ngữ:** bất kỳ (Python, JS/TS, Java, C#, C++, C, Go, Rust, PHP, Ruby, Swift, Dart…).
- **Không có code mẫu** — tài liệu mô tả đầy đủ, đội tự viết.

## Mục lục tài liệu

| File | Nội dung |
|---|---|
| [01-tong-quan-giai.md](01-tong-quan-giai.md) | Game là gì, 3 vai nhân vật, vòng đời đơn hàng, lịch thi đấu, thể thức |
| [02-luat-choi-day-du.md](02-luat-choi-day-du.md) | Luật chơi đầy đủ (tiền, đơn hàng, đối kháng, sự kiện, thắng thua) |
| [03-giao-thuc-ket-noi.md](03-giao-thuc-ket-noi.md) | TCP/JSON, login, gửi lệnh, bảng lệnh theo nhân vật |
| [04-cau-truc-du-lieu-state.md](04-cau-truc-du-lieu-state.md) | Cấu trúc message `state`/`welcome` và ý nghĩa từng trường |
| [05-thong-so-config.md](05-thong-so-config.md) | Bảng thông số `config` (thời gian, tiền, giới hạn…) |
| [06-che-do-tran.md](06-che-do-tran.md) | 4 chế độ trận: Cơ bản / Lễ hội / Mùa đông / Tết |
| [07-lich-su-thay-doi.md](07-lich-su-thay-doi.md) | Lịch sử thay đổi v1.0.0 → v1.0.5 |
| [08-nang-cap-bot.md](08-nang-cap-bot.md) | Hướng dẫn nâng cấp bot giữa các phiên bản |
| [09-bang-dau-lich-thi.md](09-bang-dau-lich-thi.md) | Bảng đấu, nhánh đấu, kết quả (trạng thái hiện tại) |
| [10-faq.md](10-faq.md) | Hỏi đáp & lỗi thường gặp |
| [11-dang-ky.md](11-dang-ky.md) | Thể lệ đăng ký |
| [12-version-tai-ve.md](12-version-tai-ve.md) | Thông tin phiên bản & link tải |

## Đường dẫn quan trọng

- Trang chính: https://botfest-cen-retail.vercel.app/
- Bảng đấu: https://botfest-cen-retail.vercel.app/bang-dau.html
- Feed bảng đấu (JSON): https://botfest-bang-dau.vercel.app/bang-dau.json
- Phiên bản (JSON): https://botfest-cen-retail.vercel.app/version.json
- Gói luyện tập (cục bộ): `BOTfest-LuyenTap-v1.0.5/` hoặc `BOTfest-LuyenTap-v1.0.5.zip`
