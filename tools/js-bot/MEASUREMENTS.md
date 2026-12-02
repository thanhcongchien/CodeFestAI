# Đo hiệu năng thực tế — BOTfest v1.0.5

Đo trên máy thật, server local (`node server.js --auto`), 2 bot tự đấu, tick 100 ms.

## Kết quả

| Khâu | Trung bình | Max | Ghi chú |
|---|---|---|---|
| Parse JSON | **343 µs** | 587 µs | `JSON.parse` + dispatch |
| Quyết định | **227 µs** | 666 µs | rebuild lưới + cost map + A* + quyết định 3 nhân vật |
| Gửi lệnh | **112 µs** | 178 µs | `socket.write` |
| **Tổng/tick** | **682 µs** | 1 431 µs | |

**Ngân sách tick: 100 000 µs (100 ms).**
→ Dùng **0,68 %** trung bình, **1,43 %** cao nhất.

Dữ liệu nhận: **15,3 KB/tick** (tài liệu ghi 50–80 KB là con số thận trọng; thực tế nhỏ hơn nhiều khi ít thực thể trong tầm nhìn).

## Hệ quả

1. **Dư địa cực lớn** — 98,5 % ngân sách tick chưa dùng. Có thể chạy MCTS/mô phỏng sâu mà không lo trễ.
2. **Tối ưu vi mô không còn là ưu tiên** — lưới phẳng, buffer tái sử dụng đã đủ nhanh; nút thắt là **chất lượng quyết định**, không phải tốc độ.
3. **Ngưỡng an toàn** — `DECIDE_BUDGET` 60 ms trong bản Rust rộng gấp ~90 lần mức cần thiết; có thể giữ nguyên làm lưới an toàn.

## Cách đo lại

```powershell
# 1. Server game
cd D:\UnityProjects\CodeFest2026\BOTfest-LuyenTap-v1.0.5
node server.js --auto

# 2. Hai bot (terminal khác)
cd D:\UnityProjects\CodeFest2026\tools\js-bot
node bot.js --host 127.0.0.1 --team "JS-A" --verbose
node bot.js --host 127.0.0.1 --team "JS-B" --verbose
```

Bot in `[perf]` mỗi 5 giây với parse/decide/send/total và KB/tick.

## Vì sao đo bằng bản JS, không phải bản Rust

Device Guard trên máy này chặn **mọi binary tự build** (rustc sinh `.exe` lẫn `.dll`, kể cả `graphify.exe`, Python do uv tải về) — lỗi `os error 4551`, chính sách dựa trên chữ ký số.

Node.js (đã ký, cài sẵn) chạy được, và server game cùng runtime → dùng bản JS để **đấu tập + đo hiệu năng tại chỗ**. Bản Rust là bản thi đấu, chạy trên máy không bị chặn.

Hai bản dùng chung thiết kế: lưới phẳng 1D, cost map, weighted A*, thoát hiểm trước, guardrail sau.
