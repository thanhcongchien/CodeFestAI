# Cấu trúc dữ liệu `state` / `welcome`

Ví dụ message `state` (rút gọn, lấy từ server thật):

```json
{
  "type": "state", "you": 1, "mode": "sales", "status": "running", "tick": 61, "ticksLeft": 2939, "countdown": 0, "winner": null,
  "width": 35, "height": 15,
  "map": ["###################################", "#..SSSSSSSSSSSSS.K.SSSSSSSSSSSSS..#", "#.................................#", "..."],
  "zones": {"storeMaxY": 11, "checkoutMinY": 12},
  "products": ["personal_care","spices","chips","noodles","canned","drinks","cereal","cleaning","coffee_tea","biscuits_candy"],
  "shelves": [{"x":3,"y":1,"type":"chips","egg":false,"stock":1,"refillIn":0,"refillTotal":0,"busy":false,"sale":false},
              {"x":6,"y":3,"type":"eggs","egg":true,"stock":1,"refillIn":0,"refillTotal":50,"busy":false,"sale":false}],
  "stock": {"chips": 13, "drinks": 12, "...": 0},
  "flashSale": {"x":9,"y":5,"type":"cereal","endsIn":150,"discount":0.5},
  "counters": [{"id":0,"x":1,"y":13,"spot":{"x":1,"y":12},"takenBy":null,
                "queue":[{"amount":6,"items":{"chips":2,"drinks":1},"look":3,"anger":40,"patience":900}]}],
  "kho": {"x":17,"y":1,"w":2,"h":2}, "khoLane": [{"x":17,"y":3,"dir":"UP"}, "..."],
  "escalators": [{"dir":"RIGHT","cells":[{"x":4,"y":4},{"x":5,"y":4},{"x":6,"y":4}]}],
  "cartDepots": [{"x":1,"y":1},{"x":2,"y":1},{"x":1,"y":2},{"x":2,"y":2},{"x":32,"y":1},"..."], "cartDepotAreas": [{"x":1,"y":1,"w":2,"h":2},{"x":32,"y":1,"w":2,"h":2}],
  "blackout": {"mode":true,"active":false,"endsIn":0,"visionRadius":2,"flashlightRange":5},
  "zone": {"level":0,"nextIn":1739,"warn":false},
  "teams": [{"id":1,"team":"A","money":3,"revenue":0,"sales":0,"cancels":0,"hires":0,"lost":0,"stored":0,"boxes":0,"thieves":0,"coins":0,
             "rescue":false,"trapReady":false,"trapIn":139,"speedLevel":0,"shieldIn":0,"power":0,"powerMax":10,"blastIn":null,
             "spawn":{"x":33,"y":11},"managerSpawn":{"x":32,"y":12},"hireSpot":{"x":32,"y":13},"connected":true,
             "order":null,"orders":[]}],
  "units": [{"id":"1-manager","name":"manager","team":1,"role":"manager","x":32,"y":12,"facing":"DOWN",
             "moveDelay":3.75,"moveCooldown":0,"speed":0,"riding":null,"order":null,"stunned":0,"immune":0,
             "charges":0,"attackReadyIn":0,"basket":null,"saleItems":0,"carryingBox":false,"hasCart":false,
             "hasEgg":false,"eggReadyIn":0,"cartReadyIn":0,"picking":null,"lifting":null}],
  "robots": [{"id":1,"x":9,"y":6,"dir":"LEFT","item":"SPEED"}], "nextRobotIn": 120,
  "items": [{"x":9,"y":6,"type":"SPEED"}],
  "thieves": [{"id":1,"x":12,"y":6,"dir":"UP","leavesIn":240}],
  "leaks": [{"id":1,"shelf":{"x":9,"y":5},"cells":[{"x":8,"y":4},{"x":9,"y":4},{"x":10,"y":4},{"x":8,"y":6},{"x":9,"y":6},{"x":10,"y":6}],"endsIn":73}],
  "traps": [], "blastPreview": [],
  "director": null, "coins": [],
  "eggs": [], "flyingBoxes": [], "carts": [], "drops": []
}
```

## Trận & bản đồ

| Trường | Ý nghĩa |
|---|---|
| `you` | Số đội của bạn (1 hoặc 2). Lọc `units`, `teams` theo số này |
| `status` | `waiting` → `ready` → `countdown` (5 giây) → `running` → `over` |
| `paused` | `true` khi BTC đang **tạm dừng** trận (đồng hồ, di chuyển, sự kiện đều đứng yên; lệnh gửi lúc này bị bỏ qua) |
| `tick` / `ticksLeft` | Tick hiện tại / số tick còn lại (1 tick = 100 ms, trận 3000 tick = 5 phút) |
| `map`, `width`, `height` | Bản đồ dạng mảng chuỗi |
| `zones` | `storeMaxY` = hàng cuối siêu thị (11), `checkoutMinY` = hàng đầu khu thu ngân (12) |
| `products` | 10 loại hàng có thể xuất hiện trong đơn |
| `kho`, `khoLane` | Kho 2x2 `{x,y,w,h}` / lối vào kho luôn trống |
| `escalators` | Thang cuốn: `dir`, `cells` |
| `elevators` | Thang máy hộp `[{id, a:{x,y}, b:{x,y}, active, busy:[bool,bool], doors:[...]}]` |
| `cartDepots` / `cartDepotAreas` | Mọi ô của 2 bãi xe đẩy (8 ô) / 2 khối `{x,y,w,h}` |
| `blackout` | Cúp điện: `active`, `endsIn` (tick) |
| `zone` | Bo hẹp sân: `level`, `nextIn` (tick), `warn` |

## Hàng hoá & khách

| Trường | Ý nghĩa |
|---|---|
| `shelves[]` | Mỗi phần tử = 1 món hàng còn trên sân (`stock: 1`; lấy rồi biến mất) hoặc kệ cà chua (`egg: true`, `type: "eggs"`, `stock` 0/1, `refillIn`, `station`). `busy` = đang có người lấy; `sale` = ô đang FLASH SALE |
| `stock` | Số món còn trên sân theo loại. Giá trị `0` hoặc không có = đã hết |
| `flashSale` | Ô đang sale (`discount`) hoặc `null` |
| `counters[]` | 17 quầy: `spot` = ô Thu ngân đứng; `takenBy` = đội đang giữ; `queue` = khách đang xếp (0–2): `amount` ($), `items`, `anger`/`patience`; `lock` = `{team, endsIn}` khi quầy bị khoá 3 giây sau khi đội đó huỷ đơn lúc đang nhận (hoặc `null`) |

## Đội (`teams[]`)

| Trường | Ý nghĩa |
|---|---|
| `money` | Tiền hiện có ($) |
| `revenue` | Tổng tiền bán hàng |
| `sales` | Số đơn đã giao |
| `cancels`, `hires`, `lost` | Số đơn huỷ / người thuê / người bị loại |
| `kills` | Số người đối thủ đã loại (mỗi người +1$) |
| `stored` | Thùng đã cất kho |
| `boxes` | Thùng đã ném |
| `thieves` | Trộm đã bắt |
| `coins` | Tiền nhặt được |
| `spawn` / `managerSpawn` / `hireSpot` | Ô xuất hiện của Nhân viên & Bảo vệ / Thu ngân / điểm thuê |
| `orders` | Tất cả đơn đội đang làm: `cashier`, `counter`, `amount`, `items`, `collected`, `saleItems`, `stage` = `taking` → `waitStaff` → `picking` → `packing`, `progress`/`total` |
| `order` | Đơn của Thu ngân tên `manager` (cho bot cũ) |
| `rescue` | Đang ở chế độ cứu đội |
| `trapReady` / `trapIn` / `trapsSet` | Bẫy. **Của đối thủ luôn `null`** |
| `speedLevel` | Số lon nước tăng lực đã uống (0–5), cả đội +20% tốc độ mỗi lon |
| `shieldIn` | Còn bao nhiêu tick có giáp (0 = không) |
| `invisIn` | Còn bao nhiêu tick tàng hình (0 = không) |
| `power` / `powerMax` / `blastIn` | Power / mốc nổ (10) / còn bao nhiêu tick siêu bẫy nổ. **Của đối thủ luôn `null`** |

`zaps`: lưới điện `{team, unit, x, y, radius, endsIn}`.

## Nhân vật (`units[]`, của cả 2 đội; lúc cúp điện chỉ thấy đối thủ trong tầm nhìn)

| Trường | Ý nghĩa |
|---|---|
| `name` | Tên để gửi lệnh: `manager`, `manager2`, `staff`, `staff2`, `guard` |
| `team`, `role` | Đội / vai (`manager`, `staff`, `guard`) |
| `x`, `y`, `facing` | Vị trí / hướng đang nhìn |
| `moveDelay` / `moveCooldown` | Số tick mỗi bước (có thể lẻ, vd 3.75) / còn bao nhiêu tick mới bước tiếp |
| `speed` | Cấp tốc độ của đội |
| `riding` | Đang trượt trên thang cuốn theo hướng này (hoặc `null`) |
| `order` | Với Thu ngân: đơn đang giữ (hoặc `null`) |
| `stunned` / `immune` | Còn bao nhiêu tick choáng / miễn nhiễm (người mới thuê) |
| `shocked` | `true` khi đang choáng vì rò rỉ điện |
| `charges` / `attackReadyIn` | Nhân viên: số lượt đấm / tick nữa mới đấm tiếp |
| `basket` / `saleItems` | Hàng đang mang (`{loại: số lượng}`) / số món lấy từ ô sale |
| `picking` | Đang lấy hàng: `{"type","progress","total","shelf":{x,y}}` hoặc `null` |
| `hasEgg` / `eggReadyIn` | Đang cầm cà chua / tick nữa mới lấy được cà chua mới |
| `carryingBox` / `lifting` | Bảo vệ đang bê thùng / đang nhấc thùng |
| `hasCart` / `cartReadyIn` | Bảo vệ đang cầm xe đẩy / tick nữa mới lấy xe mới |
| `inElevator` | Đang trong thang máy hộp: `{to:{x,y}, outIn}` |

## Vật thể khác

| Trường | Ý nghĩa |
|---|---|
| `robots` / `nextRobotIn` | Robot `{id,x,y,dir,item,stunned}` (`item` = `SPEED`, `SHIELD`, `INVIS`, `ZAP`) / tick tới robot kế tiếp |
| `items` | Vật phẩm trên sàn `{x,y,type}` |
| `eggSplash` / `eggSplashNextIn` | Độ rộng vùng nổ cà chua hiện tại / tick nữa mỗi đầu +1 ô |
| `boxRange` / `boxRangeNextIn` | Tầm ném thùng hiện tại / tick nữa +1 ô (không tối đa) |
| `thieves` | Kẻ trộm `{id,x,y,dir,leavesIn,stunned}` |
| `leaks` | Vùng rò rỉ điện `{id,shelf:{x,y},cells:[{x,y}],endsIn}` |
| `traps` | Bẫy đội bạn `{id,team,x,y,armedIn,expiresIn}` (bẫy đối thủ không hiện) |
| `blastPreview` | Ô siêu bẫy sắp quét (chỉ khi `blastIn` khác `null`) |
| `fires` | Vùng lửa siêu bẫy `{team, cells:[{x,y}], endsIn}` |
| `director` / `coins` | Giám đốc `{x,y,w,h,dir,stunned}` hoặc `null` / tiền rơi `{x,y,value}` |
| `eggs` / `flyingBoxes` / `carts` | Cà chua, thùng, xe đẩy đang bay `{id,team,x,y,dir}` |
| `drops` | Hàng rơi trên sàn `{x,y,items,expiresIn}` |
| `effects` | Hiệu ứng (vd `{"type":"customerMove","from":...,"to":...}`) |

## Lưu ý

Các trường khác trong `state`/`config` không mô tả ở trên (ví dụ `counters[].queue[].look`, `teams[].score`, `corner`, `attacks`, `shelves[].refillTotal`) **chỉ dùng cho màn xem trận**. Bot không cần đọc, BTC có thể đổi chúng không báo trước.
