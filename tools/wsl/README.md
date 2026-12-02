# Chạy bot Rust trong WSL2

## Vì sao cần WSL

Windows trên máy này bật **Smart App Control** (`VerifiedAndReputablePolicyState = 1`), chặn mọi file không có chữ ký số:

| Thành phần | Bị chặn? |
|---|---|
| `rustc.exe`, `cargo.exe` | Không (đã ký) |
| **`rust-lld`** (linker Rust) | **Có** |
| `.exe` / `.dll` do ta build | **Có** |
| `.wasm` khi link bằng `rust-lld` | **Có** (linker bị chặn trước) |

→ Không thể build Rust trên Windows khi SAC bật.

Binary Linux (ELF) chạy trong máy ảo WSL2 **không chịu chính sách của Windows**, nên đây là đường hợp lệ và không cần tắt SAC (tắt SAC là một chiều, phải cài lại Windows mới bật lại được).

## Cài đặt (một lần)

Đã chạy `wsl --install` → cần **khởi động lại máy** để VirtualMachinePlatform có hiệu lực.

Sau khi reboot:

```powershell
wsl --install -d Ubuntu     # cài distro (lần đầu sẽ hỏi tạo user Linux)
wsl -d Ubuntu -- bash -lc "sudo apt-get update && sudo apt-get install -y rsync"
```

Rồi chạy script chuẩn bị:

```powershell
wsl -d Ubuntu -- bash /mnt/d/UnityProjects/CodeFest2026/tools/wsl/setup.sh
```

Script làm: cài `build-essential`, Rust, Node 20, copy project sang `~/CodeFestAI` (filesystem Linux, build nhanh hơn `/mnt/d` nhiều), build release, chạy test.

## Đấu tập

Ba terminal WSL:

```bash
# 1. Server game
cd /mnt/d/UnityProjects/CodeFest2026/BOTfest-LuyenTap-v1.0.5
node server.js --auto

# 2 + 3. Hai bot
cd ~/CodeFestAI
./target/release/CodeFestAI --host 127.0.0.1 --port 5000 --team "Doi A" --verbose
./target/release/CodeFestAI --host 127.0.0.1 --port 5000 --team "Doi B" --verbose
```

Xem trận trên trình duyệt Windows: **http://localhost:8090** (WSL2 forward localhost ra Windows).

Log quyết định (khi bật `--dump`) ghi vào `~/CodeFestAI/logs/`.
Đọc từ Windows: `\\wsl$\Ubuntu\home\<user>\CodeFestAI\logs\`

## Vòng lặp phát triển

Sửa code trên Windows (VS Code), rồi đồng bộ sang WSL và build:

```powershell
wsl -d Ubuntu -- bash -lc "rsync -a --delete --exclude target --exclude .git /mnt/d/UnityProjects/CodeFest2026/CodeFestAI/ ~/CodeFestAI/ && cd ~/CodeFestAI && cargo build --release"
```

Hoặc làm ngược lại: mở VS Code bằng `code .` từ trong WSL (`\\wsl$\Ubuntu\home\...`) để sửa trực tiếp trên filesystem Linux — build nhanh nhất.

## Đo hiệu năng

Bot in `[perf]` mỗi 5 giây khi có `--verbose`:

```
[perf] 300 tick | decide avg ...us max ...us
```

Số đo trên bản Node (tham chiếu, cùng thiết kế): parse 343 µs, decide 227 µs, tổng 682 µs/tick = **0,68 % ngân sách 100 ms**. Bản Rust native dự kiến nhanh hơn đáng kể (không GC, A* trên mảng phẳng).

## Ghi chú

- `target/` trong WSL tốn dung lượng ảo; dọn bằng `cargo clean` nếu cần.
- Build trên `/mnt/d` (drvfs) chậm gấp nhiều lần so với filesystem Linux — luôn build trong `~/`.
- `server.js` chỉ dùng module built-in của Node (`net`, `http`, `fs`, `os`, `crypto`, `child_process`), không cần `npm install`.
