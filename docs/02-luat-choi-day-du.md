# Luật chơi đầy đủ

## Bản đồ (33 × 13 ô, mảng `map` 35 × 15 kể cả tường)

`x` tăng sang phải, `y` tăng xuống dưới; `map[y][x]` là 1 ký tự. 2 đội ở 2 bên trái/phải (ngẫu nhiên). **Mỗi hiệp là một map mới, xếp ngẫu nhiên nhưng ĐỐI XỨNG trái – phải** (gương qua cột giữa x = 17).

```
 y=1..11  BÊN TRONG SIÊU THỊ  – chỉ Nhân viên & Bảo vệ
          HÀNG HOÁ nằm trên các hàng y = 1, 3, 5, 7, 9 (mỗi ô S = 1 món), chỉ PHỦ KHOẢNG 1/4 SỐ Ô
          ở vị trí ngẫu nhiên (đối xứng 2 bên); cột giữa x = 17 luôn trống để lên kho. KHO TO 2x2 Ô: (17,1) (18,1) (17,2) (18,2).
          2 góc trên cùng là BÃI XE ĐẨY 2x2 Ô: (1..2, 1..2) và (32..33, 1..2).
          Các hàng y = 2, 4, 6, 8, 10 là LỐI ĐI; y = 11 là làn an toàn sát dây chắn.
            - 10 loại hàng chia đều (~13 món/loại), không có hàng hiếm
          + 4 KỆ CÀ CHUA 2x2 Ô, 4 thang cuốn nằm trên các lối đi (từng cặp đối xứng)
 ───────  RANH GIỚI (dây chắn) giữa y=11 và y=12
 y=12..13 KHU THU NGÂN       – chỉ Thu ngân
          17 quầy ở y=13 (x = 1,3,5,…,33), ô đứng thu ngân ngay trên (y=12), điểm thuê người ở y=13
```

### Ký tự trên map

| Ký tự | Ý nghĩa |
|---|---|
| `.` | Ô trống |
| `S` | Kệ hàng, không đi xuyên được |
| `C` | Quầy thu ngân |
| `K` | Kho (**2x2 ô**): chỉ **Bảo vệ đang bê thùng** được bước vào, mỗi lúc 1 người trong cả 4 ô |
| `x` | Thùng carton: đầu trận 3 thùng, sau đó cứ 10 giây rơi thêm 3 thùng ở chỗ ngẫu nhiên trên lối đi (hàng chẵn), trên sân tối đa 10 thùng. Chỉ Bảo vệ nhấc được |
| `#` | Tường (hoặc vùng đã đóng khi bo hẹp sân) |
| `?` | Không nhìn thấy (chỉ lúc cúp điện) |
| `E` | **Thang máy hộp** (đi vào được) |

- **Không ai vượt ranh giới:** Thu ngân chỉ đi trong `y ≥ 12`, Nhân viên và Bảo vệ chỉ đi trong `y ≤ 11` (`zones`).
- **Giao bill và giao hàng:** Nhân viên bước từ `y = 11` xuống đúng ô một Thu ngân đội mình đang đứng (`y = 12`). Một lần bước xuống làm cả hai việc: nhận bill (nếu chưa nhận) và giao hàng đang mang.
- Ô xuất phát: Nhân viên và Bảo vệ ở `teams[].spawn`, Thu ngân ở `teams[].managerSpawn`, điểm thuê ở `teams[].hireSpot`.
- **Lối vào kho** (`khoLane`) luôn trống: cột `x=17` từ hàng `y=11` lên tới ngay dưới kho (`y=3`).
- **Đồ to 2x2 ô:** kho, bãi xe đẩy và kệ cà chua mỗi thứ chiếm 4 ô (khối 2x2, `{x,y,w:2,h:2}`).
- **Bãi xe đẩy 2x2** đầu trận ở 2 góc trên cùng: `cartDepots` = mọi ô của bãi (8 ô), `cartDepotAreas` = 2 khối. Mỗi lần bo hẹp sân, bãi xe dời vào góc trên vùng còn mở (đối xứng 2 bên).
- **4 kệ cà chua 2x2**, 2 cặp đối xứng, vị trí ngẫu nhiên. Tên trường vẫn là `egg`/`eggs`/`hasEgg`/`eggReadyIn` (để tương thích). 4 ô dùng chung 1 khay: lấy ở ô nào thì cả 4 ô cùng hết (`stock: 0`) và cùng có lại sau 5 giây.
- **4 thang cuốn** dài 3 ô nằm trên lối đi, 2 cặp đối xứng (hướng ngược nhau). Ô ngay trước và ngay sau thang luôn trống.

## Trạng thái nhận mỗi tick (100ms)

Xem cấu trúc đầy đủ tại [04-cau-truc-du-lieu-state.md](04-cau-truc-du-lieu-state.md).

## Quy trình 1 đơn

1. **Nhận đơn:** Thu ngân chọn quầy trống phù hợp, đứng vào ô thu ngân và giữ yên **1 giây**. Trong lúc nhận đơn không được rời quầy. Quầy đội này đang giữ thì đội kia không nhận được.
2. **Giao bill:** một Nhân viên bước xuống ô **NGAY BÊN TRÁI hoặc BÊN PHẢI Thu ngân đội mình**. Đơn chuyển `waitStaff` → `picking`. Ngay khi Thu ngân nhận đơn xong, Nhân viên đã được lấy món; lần đầu mang hàng xuống cạnh Thu ngân sẽ vừa nhận bill vừa giao hàng. Nhân viên chỉ được xuống 2 ô cạnh Thu ngân (ô đó phải trống).
3. **Lấy hàng:** Nhân viên đứng sát kệ, gửi `pick`, đứng yên 1 giây (`picking.progress` tăng tới `total`). Gửi lại `pick`/`STAY` trong lúc lấy không làm lại từ đầu. Đi chỗ khác/bị đánh là huỷ lượt lấy.
   - Mỗi ô hàng = 1 món. Lấy xong là mất luôn (không có hàng lại; chỉ kệ cà chua hồi lại).
   - Đơn của khách chỉ gồm những món còn trên sân lúc khách tới.
   - Khách đã chốt đơn mà món bị đội kia lấy hết: khách vẫn đợi; quá lâu thì bỏ về (phạt 10%). Thu ngân có thể chủ động huỷ đơn (`CANCEL`, phạt 10%).
   - **Hàng rơi** không ai nhặt trong 3 giây thì quay lại sân ở ô trống ngẫu nhiên.
   - **Xe nhập hàng:** sân còn dưới 5 món thì tự thêm 5 món mới (5 loại khác nhau).
   - Ai đang lấy ở kệ nào thì người khác không lấy cùng kệ đó được.
   - **Chỉ được lấy món có trong đơn đội mình ĐÃ NHẬN và còn thiếu.** Món không cần thì `pick` bị bỏ qua. Mỗi Nhân viên mang tối đa 10 món. Giao về quầy chỉ trao món đơn đó còn thiếu; món còn lại giữ trên tay.
   - Mỗi đơn đúng 1 món, các loại hàng ngang nhau.
   - Nhiều Nhân viên có thể cùng soạn 1 đơn.
4. **Mang về:** Nhân viên đứng ngay bên trái/phải Thu ngân (Thu ngân đang đứng ở ô thu ngân của đơn) thì hàng trên tay được giao vào quầy (`collected`).
5. **Đóng gói:** khi `collected` đủ bill, Thu ngân đứng yên ở quầy 2 giây thì giao xong và cộng tiền. Khách mới xếp vào cuối hàng.

Mỗi Thu ngân làm 1 đơn tại một thời điểm. Thuê thêm Thu ngân thì làm được 2 đơn cùng lúc (2 quầy khác nhau).

### Thanh phẫn nộ của khách
- Khách đứng đầu hàng càng chờ càng giận: `queue[0].anger` tăng 1 mỗi tick, tới `patience` (600–1200 tick = 60–120 giây) thì bỏ về.
- Thu ngân nhận đơn xong thì khách nguôi giận (về 0).
- Nếu có đội đang phục vụ khách đó, đội đó mất đơn và bị phạt 10%.

### Khách đến ngẫu nhiên
- Mỗi quầy tối đa 2 khách. Đầu trận mỗi quầy có 0–2 khách.
- Khách mới đến ngẫu nhiên: quầy còn chỗ thì trung bình khoảng 25 giây có 1 khách mới.
- Thu ngân chưa có đơn đứng ở quầy trống khách đủ 1 giây (`callCustomerTicks` = 10) thì server đưa 1 khách từ quầy khác sang (thanh phẫn nộ về 0).

## FLASH SALE

- Cứ 20 giây, 1 ô hàng thường được chọn làm ô FLASH SALE (lấy ô đó rồi thì hết sale).
- Lấy hàng ở kệ đang sale thì bill bị trừ 0,5$ mỗi món khi giao.
- Muốn giữ nguyên tiền thì lấy món đó ở ô khác cùng loại.
- Đang đóng gói mà Thu ngân rời quầy thì tiến độ về 0.

## Huỷ đơn

- `"CANCEL"` bất cứ lúc nào sau khi đã nhận đơn: khách tức giận bỏ đi, đội bị phạt 10% giá trị đơn. Hàng đã lấy bị bỏ.
- Huỷ trong lúc đang nhận đơn dở (1 giây đầu) thì không bị phạt, khách vẫn đứng ở quầy — nhưng **quầy đó bị khoá với đội bạn 3 giây** (`counters[].lock` = `{team, endsIn}`, `config.cancelLockTicks` = 30). Huỷ xong thì sang quầy khác hoặc chờ hết `endsIn`.
- Thu ngân được nhận đơn khác ngay lập tức.

## Đấm (Nhân viên)

- Chỉ đấm được đối thủ đứng ở ô NGAY BÊN TRÁI hoặc BÊN PHẢI (cùng hàng). Không đấm được đồng đội.
- Lệnh: `{"punch": "LEFT"}` / `{"punch": "RIGHT"}`; `{"punch": true}` = tự đấm bên có đối thủ.
- Nạn nhân văng ra 1 ô, mờ đi và đứng im 5 giây, mất việc đang làm (không mất hàng/thùng). Bị đẩy không vượt ranh giới.
- Đấm được cả đối thủ ở làn an toàn hay người mới thuê. Chỉ giáp mới chặn đấm.
- **Người đang tàng hình không bị đấm trúng** (đấm bừa không dò ra vị trí; vẫn mất lượt đấm).
- Bị đấm văng vào ô có bẫy (đã hiệu lực) của đội đấm = tính là bước vào bẫy, bị loại.
- Đấm không bị phạt tiền.
- **Lượt đấm:** bắt đầu 1 lượt, cứ 10 giây tích thêm 1 (tối đa 3). Hai lượt liên tiếp cách nhau 5 giây. Đấm trượt vẫn mất lượt và +1 power.

## Ném cà chua (Nhân viên)

- Nhân viên đứng sát kệ cà chua, gửi `{"pick":hướng}`, đứng yên 0,5 giây thì cầm 1 quả (`hasEgg: true`). Kệ hồi lại sau 5 giây.
- Đang cầm cà chua thì không lấy được đồ ở kệ khác.
- `{"throw":"RIGHT"}`: cà chua bay 3 ô ngay tick đầu tiên, sau đó 2 ô mỗi tick.
- Cà chua trúng Nhân viên/Bảo vệ đầu tiên trên đường bay, của CẢ 2 ĐỘI (trừ người ném).
- Cà chua gặp vật cản thì nổ lan thành 1 dải vuông góc hướng bay, tâm là ô cuối cùng. **Vùng nổ rộng dần:** đầu trận 3 ô, cứ 1 phút mỗi đầu +1 ô (05:00→3, 04:00→5, 03:00→7, 02:00→9, 01:00→11). Mỗi bên lan tới vật cản thì dừng. Ai đứng ở các ô đó đều dính, kể cả người ném.
- Chỉ ném được khi đứng trong siêu thị (y ≤ 10).
- Ném xong chờ 10 giây mới lấy được cà chua mới.
- Bị cà chua trúng thì bị loại khỏi trận.
- Ném cà chua không bị phạt tiền.

## Xe đẩy húc (Bảo vệ)

- Bảo vệ đứng vào bãi xe đẩy (`cartDepots`) là tự lấy được 1 xe (`hasCart: true`). Đang cầm xe thì không nhấc thùng được; đang bê thùng thì không lấy xe được.
- `{"push":"RIGHT"}`: xe lao thẳng 1 ô mỗi tick tới khi gặp vật cản.
- Xe trúng người đầu tiên va phải rồi dừng (đội nào cũng vậy, trừ người đẩy). Người đó bị loại.
- Hàng rơi ra nằm lại trên sàn 3 giây (`drops`). Nhân viên đội nào bước vào cũng nhặt được, nhưng chỉ nhặt món đơn đội mình đã nhận còn thiếu (tối đa 10 món).
- Đẩy xong thì mất xe, chờ 10 giây sau lần đẩy trước (`cartReadyIn`).
- Đẩy xe không bị phạt tiền.

## Bị loại

Nhân viên hoặc Bảo vệ bị loại khi:
- Bị cà chua, xe đẩy hay thùng ném trúng (kể cả đồng đội).
- Bước vào bẫy hoặc đứng trên tia siêu bẫy của đối thủ.
- Còn đứng trong viền sân lúc bo hẹp đóng lại (miễn nhiễm không cứu được; có giáp thì được đẩy ra).

Tiền thưởng/phạt: mỗi lần loại được người đối thủ, đội gây ra +1$, đội bị loại −1$. Trúng đồng đội/tự trúng/bị bo hẹp loại thì không cộng trừ.

Người bị loại biến mất khỏi `units`, hàng đang mang rơi ra sàn, thùng đang bê vỡ. Muốn có người tiếp thì Thu ngân phải thuê (3$). Bị loại không làm thua trận (trừ khi mất Thu ngân cuối cùng). Thu ngân ở khu thu ngân không bao giờ bị loại. Người mới thuê miễn nhiễm 3 giây (`immune` > 0) — **nhưng ra đòn (ném cà chua/thùng, đẩy xe, đấm) là mất miễn nhiễm ngay**.

## Làn an toàn (y = 11)

- Hàng sát dây chắn (`y = zones.storeMaxY`, tức y = 11) là làn an toàn: không bị cà chua hay xe đẩy trúng.
- Đổi lại, đứng ở làn an toàn thì không ném cà chua, không đẩy xe được.
- Ô xuất phát của Nhân viên/Bảo vệ cũng nằm trên làn này.

## Thuê thêm người

- Thu ngân đến điểm thuê (`hireSpot`) và gửi `{"hire":"cashier"}`, `{"hire":"staff"}` hoặc `{"hire":"guard"}`.
- Mỗi người thuê −3$, cần ít nhất 3$. Hết Nhân viên mà không đủ 3$ thì Thu ngân tự vào lấy hàng (cứu đội).
- Trên sàn tối đa 2 người (Nhân viên + Bảo vệ, tự chọn vai) và 2 Thu ngân. Đầu trận đã có 1 Nhân viên + 1 Bảo vệ (đầy sàn), nên chỉ thuê được khi có người bị loại.
- Người mới lấy tên trống nhỏ nhất: `staff` bị loại thì thuê tiếp tên `staff`, nếu không thì `staff2`.

## Cúp điện

- Mỗi trận 3 lần cúp điện, mỗi lần 15–20 giây, vào lúc ngẫu nhiên (không rơi vào 20 giây đầu và 35 giây cuối).
- `blackout`: `{"mode":true,"active":true,"endsIn":120,"visionRadius":2,"flashlightRange":5}`.
- Trong lúc cúp điện, server chỉ gửi những gì đội bạn nhìn thấy: vùng 5×5 quanh mỗi nhân vật + đèn pin phía trước Nhân viên/Bảo vệ (tới 5 ô, rộng 3 ô) + toàn bộ khu thu ngân (y ≥ 12).
- Ngoài tầm nhìn: ô trong `map` là `?`; kệ ngoài tầm nhìn không có trong `shelves`; đối thủ/robot/kẻ trộm/vật phẩm… không có trong dữ liệu. Bot nên tự nhớ bản đồ.

## Công bằng & chống gian lận

- Dữ liệu ngoài tầm nhìn không bao giờ gửi tới bot.
- Màn chiếu và trang điều khiển chỉ mở trên máy chạy server hoặc bằng link có khoá BTC.
- Giới hạn kết nối: mỗi máy tối đa 4 kết nối; kết nối xong phải gửi `login` trong 10 giây.
- Mọi yếu tố ngẫu nhiên lấy từ bộ sinh số ngẫu nhiên an toàn của OS.
- Server ghi lại mọi lệnh và diễn biến; BTC theo dõi dấu hiệu bất thường.
- Kết quả chỉ tính khi ván đánh trọn; ván dừng giữa chừng sẽ đánh lại.
- Server tự phát hiện bot "biết điều không được biết" và báo BTC.
- Cấm nghe lén mạng đội khác, cấm can thiệp bot khi trận đang chạy.

## Thùng carton & kho

- Đầu trận 3 thùng; cứ 10 giây rơi thêm 3 thùng trên lối đi (hàng chẵn). Tối đa 10 thùng trên sân.
- Bảo vệ đứng sát thùng, gửi `{"lift":"RIGHT"}`, đứng yên 0,5 giây là nhấc lên. Bê thùng đi chậm hơn (thêm 1 tick mỗi bước).
  - **Mang vào kho:** bước vào 1 trong 4 ô kho (`K`) là cất được, +0,5$. Kho mỗi lúc 1 người.
  - **Ném:** gửi `{"throw":"RIGHT"}` (chỉ khi đứng trong siêu thị, không ở làn an toàn). Thùng bay 2 ô mỗi tick. Tầm ném tăng dần: đầu trận 5 ô, cứ 45 giây +1 ô, không tối đa (05:00→5 … 00:30→11). Trúng người = người đó bị loại, thùng vỡ. Gặp vật cản/hết tầm = thùng vỡ. Ném xong thùng luôn mất.

## Thang máy hộp

- Mỗi trận 1 cặp thang máy hộp (ô `E`, trường `elevators`), đối xứng: 1 hộp nửa trái, 1 hộp nửa phải, trên lối đi.
- Nhân viên/Bảo vệ (và Thu ngân đang cứu đội) bước vào hộp `a` thì biến mất, rồi ra ở ô trống cạnh hộp kia (`b`).
- Trong hộp: an toàn tuyệt đối, không làm gì được, đối thủ không thấy (`elevators[].busy`). Đội mình thấy `units[].inElevator`.
- Cửa mở 1 giây, đóng 1 giây, thang chạy 0,5 giây, cửa ra mở 1 giây. Cả chuyến ≈ 3,5 giây. Trạng thái cửa ở `elevators[].doors[i]`.
- Mỗi hộp 1 người một lúc. Ra khỏi hộp tính là bước vào ô mới (dính bẫy/rò điện nếu có).
- Bo hẹp lấn tới thì cặp thang dời vào vùng còn mở (đối xứng).
- **Cửa do người đối thủ đang ẩn mở** (người trong hộp sắp ra, hoặc đang tàng hình) thì trong dữ liệu của bạn cửa vẫn hiện `closed`. Đừng dựa vào trạng thái cửa để đoán đối thủ sắp ra.
- **Kho:** người đối thủ đang tàng hình đứng trong kho không chặn Bảo vệ bạn vào cất thùng.

## Thang cuốn

- 4 thang dài 3 ô. Ô ngay trước đầu và sau cuối luôn trống.
- Bước lên theo đúng chiều thì trượt 1 ô mỗi tick (nhanh hơn đi bộ). Trong lúc trượt không nhận lệnh.
- Đi ngược chiều vẫn được nhưng chậm 3 lần. Tìm đường đừng cấm hẳn ô đi ngược thang.
- **Lúc `zone.warn`:** trượt thang cuốn **dừng ngay trước viền sắp đóng** (không bị cuốn vào rồi bị loại).

## Robot Skylag

- Cứ 15 giây 1 robot xuất hiện ở khu giữa sân, đi lang thang 0,6 giây/ô. Robot không tự biến mất.
- Mỗi robot mang 1 trong 4 vật phẩm: **40% SPEED**, **30% SHIELD**, **20% INVIS**, **10% ZAP**.
  - `SPEED` – nước tăng lực cả đội, giữ tới hết trận: mỗi lon +20% tốc độ gốc, tối đa 5 lon. `teams[].speedLevel`.
  - `SHIELD` – giáp cả đội 10 giây: chặn mọi sát thương. `teams[].shieldIn`.
  - `INVIS` – tàng hình cả đội 10 giây: đối thủ không thấy vị trí. `teams[].invisIn`.
  - `ZAP` – lưới điện 10 giây quanh người nhặt: vòng 3×3 ô, đối thủ trong vòng bị loại. `zaps`.
- Phải đứng cùng 1 ô với robot thì mới nhận vật phẩm.

## Bẫy ngầm

- Mỗi đội 1 bẫy mỗi 15 giây. Bẫy kế tiếp chỉ tính giờ sau khi đã đặt bẫy đang có.
  - `teams[].trapReady` = đang có bẫy để đặt; `trapIn` = còn bao nhiêu tick có bẫy mới.
- **Ném bẫy (từ v1.0.5):** gửi `{"trap":"RIGHT"}` (hướng `UP`/`DOWN`/`LEFT`/`RIGHT`) cho **bất kỳ Nhân viên hoặc Bảo vệ nào**: bẫy bay thẳng và rơi cách người ném **3 ô** (`config.trapThrowRange` = 3). Muốn gần hơn: thêm `"trapDist": 1` hoặc `2`. Gặp vật cản (kệ, thùng, tường, thang máy, kho), làn an toàn hay vùng đã bo trên đường bay thì bẫy **rơi ở ô trống cuối cùng trước đó**; ô ngay cạnh đã bị chắn thì không ném được. Bẫy bay qua đầu người, không trúng ai.
- **Đặt dưới chân:** `{"trap": true}` (hoặc `"TRAP"`) đặt bẫy ở ô đang đứng (như các bản trước).
- Gửi kèm lệnh đi trong cùng 1 lệnh được, ví dụ `{"move":"UP","trap":"LEFT"}`: bẫy được ném / đặt từ ô đang đứng rồi mới đi. **Thu ngân không đặt được.**
- **Không đặt được** (lệnh bị bỏ qua, không mất lượt) — các điều kiện xét **ô bẫy rơi xuống**:
  - Người ném/đặt đang ở làn an toàn (y=11) hay khu thu ngân; bẫy rơi vào làn an toàn hay khu thu ngân.
  - Trên thang cuốn hay bãi xe đẩy.
  - Khi đang bị choáng.
  - Khi **cách bẫy của chính đội mình dưới 5 ô** (tính theo số bước ngang + dọc).
- Bẫy mới cắm 5 giây đầu chưa có tác dụng (`traps[].armedIn`). Bẫy tự hết hạn sau 60 giây (`traps[].expiresIn`).
- Đối thủ BƯỚC VÀO ô bẫy (đã hiệu lực) thì bị loại. Đứng sẵn trên ô đó thì không sao. Bẫy không hại người của đội đặt bẫy.
- Chỉ khán giả và chính đội đặt thấy bẫy (`traps` chỉ chứa bẫy đội bạn).
- Kẻ trộm dẫm bẫy thì bị bắt (đội đặt +3$). Hàng quay lại sân có thể đè lên bẫy, khi đó bẫy hỏng.

## Rò rỉ điện

- Mỗi phút 1–3 lần: một kệ bất kỳ bị rò điện, các ô quanh kệ đó (8 ô xung quanh) thành vùng sấm chớp xanh trong 10 giây.
- BƯỚC VÀO một ô của vùng thì bị điện giật: choáng 5 giây (`stunned` = 50, `shocked` = true).
- Đứng sẵn trong vùng lúc nó xuất hiện thì không sao, nhưng bước ra rồi bước vào lại thì bị.
- Có giáp/mới thuê thì không bị giật.
- Robot, kẻ trộm, Giám đốc đi vào vùng cũng bị giật 5 giây.
- Mọi đội thấy vùng qua trường `leaks`.

## Bo hẹp sân (khu vực đang làm vệ sinh)

- Sau 1 phút 30 giây đấu (đồng hồ còn 03:30), cứ 45 giây đóng thêm 1 viền hình chữ U (cột ngoài cùng trái, phải và hàng trên cùng). Trận 5 phút có 5 lần: 03:30, 02:45, 02:00, 01:15, 00:30.
- Hàng sát dây chắn (y = 11) và khu thu ngân không bao giờ bị cúp.
- Ô đã cúp: trong `map` hiện là `#`. Không ai bước vào được.
- 5 giây trước khi đóng, viền nhấp nháy cảnh báo (`zone.warn = true`). Ai còn đứng trong viền lúc đóng thì bị loại (có giáp thì được đẩy ra).
- Bãi xe đẩy, kệ hàng, kệ cà chua, thùng, vật phẩm, tiền, robot, kẻ trộm trong vùng mất đi và hồi sinh ngẫu nhiên ở vùng có điện. Bẫy trong vùng hỏng.
- Trường `zone`: `{"level":2,"nextIn":180,"warn":false}`.

## Giám đốc siêu thị

- Phút thứ 2 (đồng hồ còn 03:00), Giám đốc xuất hiện ở 1 mép vùng còn điện, đi ngang chậm sang mép kia (to 2×2 ô, khoảng 20 giây), theo lối đi ngang ngẫu nhiên. Luôn đi trong bo, đi xuyên qua kệ/thùng/người.
- Trên đường làm rơi tổng cộng 4–15 đồng tiền, mỗi đồng 1$.
- Nhân viên/Bảo vệ (hoặc Thu ngân cứu đội) bước vào ô có tiền là nhặt được: +1$ mỗi đồng. Một ô có thể có nhiều đồng (`value`).
- Trường `director` và `coins`.
- **Tết:** Giám đốc phát lì xì 4 lần (phút 1, 2, 3, 4), mỗi lần 2–4 bao, mỗi bao $1 hoặc $2.
- **Mùa đông:** không có Giám đốc, không có tiền rơi.

## Power & siêu bẫy

- Mỗi lần đội bạn dùng bạo lực (ném cà chua, đẩy xe, đấm), trúng hay trật đều +1 power. Ném thùng không tính.
- Đủ 10 power: vòng power nhấp nháy 3 lần trong 3 giây, rồi TẤT CẢ bẫy của đội nổ cùng lúc (kể cả bẫy chưa đủ 5 giây).
- Mỗi bẫy nổ hình chữ thập: tia ngang và dọc chạy tới hết bản đồ, dừng khi gặp vật cản, không vào làn an toàn.
- Lửa cháy 1,3 giây (`config.blastFireTicks` = 13): **bất kỳ ai (cả người nhà)** đứng trên tia lúc nổ **hoặc bước vào ô lửa trong lúc lửa còn cháy** đều bị loại. Mọi đội thấy lửa qua `fires` `[{team, cells, endsIn}]`: đừng đi vào.
- ⚠️ **Siêu bẫy HẠI CẢ 2 ĐỘI:** người của **cả 2 đội** đứng trên tia nổ đều bị loại (người nhà bị loại thì không cộng/trừ tiền). Dùng `blastPreview` + `blastIn` để kéo người nhà ra khỏi tia trước lúc nổ. Người ở làn an toàn, có giáp hoặc mới thuê (miễn nhiễm) thì không sao. Nổ xong bẫy mất, power về 0.
- `teams[].power`/`blastIn` và `blastPreview` chỉ đội bạn thấy.

## Kẻ trộm

- Mỗi trận 4–10 lần, kẻ trộm xuất hiện ở chỗ trống trong siêu thị, chạy loanh quanh. Thấy Bảo vệ gần thì bỏ chạy.
- Bảo vệ đứng cùng 1 ô với kẻ trộm mới bắt được: +3$ (đang choáng thì không bắt được).
- Kẻ trộm dẫm bẫy ngầm (đã hiệu lực) thì bị tóm: bẫy mất, đội đặt +3$.
- Kẻ trộm không tự trốn mất: ở lại tới khi bị bắt/dẫm bẫy.

## Cứu đội & thắng thua

- **CỨU ĐỘI:** khi đội không còn Nhân viên nào trên sân và không đủ tiền thuê (`teams[].rescue = true`), Thu ngân được bước vào siêu thị để tự soạn đơn: lấy hàng bằng `pick` như Nhân viên.
  - Trong siêu thị, Thu ngân chịu mọi sát thương. Về khu thu ngân (y ≥ 12) thì an toàn.
  - Đội mất Thu ngân cuối cùng thì THUA NGAY.
- Đội nào chạm 99$ trước thì THẮNG NGAY (`winCents` = 9900).
- Không đội nào chạm 99$: hết 5 phút, đội nhiều tiền hơn thắng. Bằng tiền thì đội giao nhiều đơn hơn thắng; vẫn bằng thì hoà.
