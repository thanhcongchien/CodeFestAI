# Thông số luật (`config`)

Gói `welcome` có `config` chứa toàn bộ thông số luật hiện hành. Thời gian tính bằng **tick** (1 tick = 100 ms); tiền tính bằng $ hoặc **cents** = $ × 100.

Nên đọc từ đây thay vì viết cứng số, vì BTC có thể chỉnh trước giải.

**Map:** mỗi vòng thi đấu có thể dùng map riêng. `config.mapId` / `config.mapName` cho biết map (vd `"vong1"` / `"Map vòng 1"`). Đọc `config` mỗi khi nhận `welcome` và `start`.

| Trường | Giá trị mặc định | Ý nghĩa |
|---|---|---|
| `tickMs` / `matchTicks` | 100 / 3000 | Độ dài 1 tick / 1 trận |
| `startMoveDelay` / `speedBonus` / `speedMaxStacks` | 3.75 / 0.2 / 5 | Số tick mỗi bước lúc đầu / mỗi lon nước tăng lực cả đội +20% / tối đa 5 lon |
| `robotEveryTicks` / `robotItems` | 150 / `{SPEED:40,SHIELD:30,INVIS:20,ZAP:10}` | 15 giây 1 robot / tỉ lệ % vật phẩm |
| `invisTicks` / `zapTicks` / `zapRadius` | 100 / 100 / 1 | Tàng hình 10 giây / lưới điện 10 giây / bán kính lưới (ô) |
| `takeOrderTicks` / `pickTicks` / `packTicks` | 10 / 10 / 20 | Nhận đơn / lấy 1 món / đóng gói |
| `callCustomerTicks` | 10 | Thu ngân đứng quầy trống khách 1 giây thì khách được đưa sang |
| `itemPriceCents` / `minBill` / `maxBill` | 200 / 1 / 1 | Giá 1 món / số món mỗi đơn |
| `cancelPenalty` / `patienceMin` / `patienceMax` | 0.1 / 600 / 1200 | Phạt huỷ đơn / độ kiên nhẫn khách |
| `hireCost` / `startCents` / `roleMax` / `fieldMax` | 3 / 300 / `{manager:2,staff:2,guard:2}` / 2 | Giá thuê / tiền đầu trận / tối đa mỗi vai / tối đa Nhân viên+Bảo vệ cùng lúc |
| `winCents` | 9900 | Chạm mốc này (99$) là thắng ngay |
| `basketMax` | 10 | Mỗi Nhân viên mang tối đa |
| `eggReloadTicks` / `cartReloadTicks` / `stunTicks` | 100 / 100 / 50 | Hồi cà chua / hồi xe đẩy / choáng khi bị đấm |
| `boxThrowRange` / `maxBoxes` | null / 10 | Tầm ném thùng tối đa (`null` = không giới hạn) / số thùng tối đa |
| `boxRangeStart` / `boxRangeEveryTicks` | 5 / 450 | Tầm ném thùng đầu trận / cứ bao nhiêu tick +1 ô |
| `eggSplashStart` / `eggSplashEveryTicks` | 3 / 600 | Độ rộng vùng nổ cà chua đầu trận / cứ bao nhiêu tick mỗi đầu +1 ô |
| `trapEveryTicks` / `trapArmTicks` / `trapLifeTicks` / `trapMinGap` / `blastFireTicks` | 150 / 50 / 600 / 5 / 13 | Bẫy / lửa siêu bẫy |
| `trapThrowRange` | 3 | Ném bẫy xa tối đa 3 ô (`{"trap":"RIGHT"}`) |
| `cancelLockTicks` | 30 | Quầy bị khoá 3 giây với đội vừa huỷ đơn lúc đang nhận |
| `leakMode` / `leakMinPerMin` / `leakMaxPerMin` / `leakTicks` / `leakStunTicks` | true / 1 / 3 / 100 / 50 | Rò rỉ điện (tắt bằng `--no-leak`) |
| `powerMax` | 10 | Mốc siêu bẫy |
| `zoneStartTicksLeft` / `zoneEveryTicks` | 2100 / 450 | Bo hẹp sân (từ 03:30, cứ 45 giây) |
| `restockBelowItems` / `restockCount` | 5 / 5 | Xe nhập hàng: còn dưới 5 món thì thêm 5 món |

## Thông số liên quan chế độ

| Trường | Ý nghĩa |
|---|---|
| `theme` | Chế độ trận: `basic` / `le-hoi` / `mua-dong` / `tet` |
| `themeName` | Tên tiếng Việt của chế độ |
| `mapId` / `mapName` | Map của vòng đang chơi |
