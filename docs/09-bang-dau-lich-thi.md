# Bảng đấu, nhánh đấu & kết quả

Trang: https://botfest-cen-retail.vercel.app/bang-dau.html
Feed dữ liệu: https://botfest-bang-dau.vercel.app/bang-dau.json

## Trạng thái hiện tại (crawl 01/12/2026)

Feed `bang-dau.json` hiện ở trạng thái **chưa bắt đầu** (stage = `setup`), chưa có đội nào, chưa có lịch/nhánh/kết quả cụ thể:

```json
{
  "updatedAt": "2026-11-28T07:50:15.767Z",
  "tournament": {
    "name": "Giải CEN Retail",
    "stage": "setup",
    "schedule": "",
    "champion": null,
    "teamCount": 0,
    "teams": [],
    "plan": { "rounds": [], "final": { "teams": 0, "matches": 0 } },
    "settings": { "finalBo": 5, "koBo": 1, "roundBo": [1, 1, 1, 3], "finalSize": 2 },
    "live": null,
    "rounds": [],
    "standings": []
  }
}
```

Thông số thể thức trong feed: `roundBo = [1, 1, 1, 3]` (vòng 1-2-3 BO1, vòng 4 BO3), `finalBo = 5`.

## Lịch thi đấu chính thức

Bảng đấu cụ thể (đội nào gặp đội nào) được chia và công bố **06/12/2026**.

| Ngày | Sự kiện |
|---|---|
| 06/12 (CN) | Công bố bảng thi đấu, chia bảng, lịch đấu từng đội |
| 07/12 (T2) | Vòng 1 · Ngày 1 · 10:00–11:30 & 15:00–16:30 |
| 08/12 (T3) | Vòng 1 · Ngày 2 · 10:00–11:30 & 15:00–16:30 |
| 09/12 (T4) | Vòng 1 · Ngày 3 · 10:00–11:30 & 15:00–16:30 |
| 10/12 (T5) | Công bố luật & map luyện tập Vòng 2 |
| 14/12 (T2) | Vòng 2 · Ngày 1 · 15:00–16:30 |
| 15/12 (T3) | Vòng 2 · Ngày 2 · 15:00–16:30 |
| 16/12 (T4) | Vòng 2 · Ngày 3 · 15:00–16:30 |

## Thể thức

64 đội, loại trực tiếp theo nhánh. Vòng 1 bốc thăm ngẫu nhiên.

- Vòng 1–2: 64 → 32 → 16, BO1.
- Vòng 3 – Bán kết: 16 → 8 → 4 → 2, BO3.
- Chung kết: 2 đội, BO5.

Kết quả các trận: mỗi ván 5 phút hoặc tới khi một đội chạm 99$ (trang web ghi "100$" ở một chỗ, nhưng luật chính thức là 99$). Thanh màu cho biết tiền của 2 đội khi kết thúc ván.

## Cách dữ liệu bảng đấu hoạt động

- Trang `bang-dau.html` fetch feed JSON từ `https://botfest-bang-dau.vercel.app/bang-dau.json` mỗi 60 giây.
- Feed chứa `tournament.rounds` (nhánh đấu), `standings` (xếp hạng), `live` (trận đang đấu), `champion`.
- Khi BTC nhập lịch trong "Setting giải" thì lịch đó thay thế lịch mặc định trong trang.
