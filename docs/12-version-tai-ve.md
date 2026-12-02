# Phiên bản & tải về

## Phiên bản hiện tại

**v1.0.5 — 02/12/2026.** Gói đầy đủ đã có trong repo tại `BOTfest-LuyenTap-v1.0.5/` (và `BOTfest-LuyenTap-v1.0.5.zip`).

> `version.json` trên website tại thời điểm crawl vẫn trả về 1.0.4 (cache/CDN chưa cập nhật). Nguồn chuẩn để lấy số phiên bản là file `VERSION` trong gói luyện tập.

### `version.json` còn trả về (1.0.4)

```json
{
  "version": "1.0.4",
  "date": "01/12/2026",
  "file": "downloads/BOTfest-LuyenTap-v1.0.4.zip",
  "sizeMB": 28,
  "patches": [
    { "from": "1.0.3", "file": "downloads/BOTfest-VaLoi-1.0.3-len-1.0.4.zip", "sizeMB": 0.1 },
    { "from": "1.0.2", "file": "downloads/BOTfest-VaLoi-1.0.2-len-1.0.4.zip", "sizeMB": 1.2 },
    { "from": "1.0.1", "file": "downloads/BOTfest-VaLoi-1.0.1-len-1.0.4.zip", "sizeMB": 1.2 },
    { "from": "1.0.0", "file": "downloads/BOTfest-VaLoi-1.0.0-len-1.0.4.zip", "sizeMB": 6.5 }
  ],
  "patch": { "from": "1.0.3", "file": "downloads/BOTfest-VaLoi-1.0.3-len-1.0.4.zip", "sizeMB": 0.1 },
  "upgradeDoc": "downloads/NANG_CAP_1.0.3_LEN_1.0.4.md"
}
```

## Link tải (gốc: https://botfest-cen-retail.vercel.app/)

- Gói luyện tập đầy đủ v1.0.4: `downloads/BOTfest-LuyenTap-v1.0.4.zip` (28 MB)
- Bản vá 1.0.3 → 1.0.4: `downloads/BOTfest-VaLoi-1.0.3-len-1.0.4.zip` (0.1 MB)
- Bản vá 1.0.2 → 1.0.4: `downloads/BOTfest-VaLoi-1.0.2-len-1.0.4.zip` (1.2 MB)
- Bản vá 1.0.1 → 1.0.4: `downloads/BOTfest-VaLoi-1.0.1-len-1.0.4.zip` (1.2 MB)
- Bản vá 1.0.0 → 1.0.4: `downloads/BOTfest-VaLoi-1.0.0-len-1.0.4.zip` (6.5 MB)

> Link nút tải trên trang chính thực ra do JS ghi từ `version.json`. Khi BTC cập nhật web lên 1.0.5, các link sẽ đổi thành `downloads/BOTfest-LuyenTap-v1.0.5.zip` và `downloads/BOTfest-VaLoi-1.0.4-len-1.0.5.zip`.

## Nguồn cục bộ (đã có trong repo)

| File | Nội dung |
|---|---|
| `BOTfest-LuyenTap-v1.0.5/` | Gói luyện tập 1.0.5 đã giải nén — **nguồn chuẩn hiện tại** |
| `BOTfest-LuyenTap-v1.0.5.zip` | Bản nén gói 1.0.5 |
| `BOTfest-LuyenTap-v1.0.4/` | Gói cũ (giữ để đối chiếu) |
| `BOTfest-LuyenTap-v1.0.4.zip` | Bản nén gói 1.0.4 |

## Kiểm tra phiên bản

- Góc dưới trái màn xem trận.
- File `VERSION` trong gói.
- Trường `version` trong message `welcome`.

Ngày thi đấu, server BTC chạy đúng phiên bản mới nhất đã phát hành. Bot nên in `welcome.version` ra màn hình để tự kiểm tra.
