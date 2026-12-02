# Tổng hợp Đánh giá, Kiến trúc & Lộ trình Luyện tập BOTfest (Cen Retail)

Tài liệu này đúc kết toàn bộ phân tích về bộ source luyện tập (`BOTfest-LuyenTap-v1.0.4`), lựa chọn công nghệ/kiến trúc phù hợp cho môi trường thi đấu mạng LAN nội bộ, và lộ trình xây dựng bot thích nghi linh hoạt.

---

## 1. Đánh giá Bộ Source Luyện tập (`BOTfest-LuyenTap-v1.0.4`)

* **Cấu trúc rõ ràng, sát thực tế thi đấu:**
  * **Engine & Đấu giải:** Logic cốt lõi nằm ở `server.js` (~119 KB) và `tournament.js` (~12.5 KB), đi kèm bản đồ mẫu `maps/vong1.json`.
  * **Tài liệu đầy đủ:** Bao gồm `DOC_TRUOC.txt`, `TAI_LIEU_LUAT_CHOI.md` (~71 KB), `THAY_DOI.md` và lịch sử nâng cấp từ `v1.0.0` lên `v1.0.4`. Cần đọc kỹ các file nâng cấp để nắm trọn các thay đổi cơ chế mới nhất.
  * **Thành phần trò chơi phong phú:** Hệ thống nhân vật theo phe (`manager`, `guard`, `staff`), yếu tố môi trường/NPC (`thief`, `customer`, `director`), cùng hệ thống vật phẩm (`item_*`), bom/lửa (`fire_*`), bẫy (`trap_*`) và sản phẩm/kệ hàng.
* **Nguyên tắc tiếp cận source:**
  * Không phụ thuộc vào lớp hiển thị (`public/render.js`). Toàn bộ tư duy xử lý của bot phải bám sát dữ liệu trạng thái (state) và quy tắc tính toán trong `server.js` cùng `TAI_LIEU_LUAT_CHOI.md`.

---

## 2. Lựa chọn Ngôn ngữ & Kiến trúc cho Môi trường Đấu LAN

### Đặc thù của thi đấu mạng LAN nội bộ
* Độ trễ truyền tải (RTT) rất thấp và ổn định, giúp dành tối đa ngân sách thời gian mỗi tick cho **xử lý thuật toán trên máy bot**.
* Vẫn cần cơ chế chống rớt gói/timeout cục bộ và cấu hình linh hoạt địa chỉ IP/port của máy chủ giải đấu.

### So sánh hướng triển khai

| Tiêu chí | Chỉ viết bằng Rust (Single-language) | Kiến trúc kết hợp (VD: JS/Python + Rust) |
| :--- | :--- | :--- |
| **Hiệu năng & Độ ổn định** | Rất cao, không có Garbage Collection, độ trễ ổn định từng tick. | Cao ở lõi tính toán, nhưng tốn chi phí truyền/nhận dữ liệu (IPC/FFI/Socket) giữa 2 tầng. |
| **Khả năng mô phỏng** | Rất mạnh khi chạy mô phỏng nhiều bước tương lai hoặc đấu tập hàng nghìn trận headless. | Tốt nếu tách được phần tính toán nặng, nhưng khó đồng bộ dữ liệu liên tục. |
| **Độ phức tạp & Rủi ro** | Một runtime duy nhất, gọn gàng, ít điểm lỗi khi mang đi thi đấu thực tế. | Hai lớp ngôn ngữ làm tăng độ phức tạp khi debug và triển khai trên LAN. |
| **Tốc độ thử nghiệm ban đầu** | Chậm hơn một chút ở giai đoạn đầu do phải biên dịch và ánh xạ cấu trúc từ `server.js`. | Thử nghiệm công thức/trọng số nhanh ở tầng script. |

### Khuyến nghị chốt phương án
* **Ưu tiên Rust thuần** nếu bạn đã quen tay với Rust và hướng tới việc **tính toán toàn cảnh bản đồ, mô phỏng ngắn nhiều nhánh tương lai, và chạy đấu tập số lượng lớn** với độ ổn định cao nhất khi thi đấu LAN.
* **Dùng JS/TS (Node.js)** nếu muốn đồng bộ trực tiếp cấu trúc dữ liệu với `server.js` và lặp ý tưởng chiến thuật nhanh mà chi phí tính toán mỗi tick không quá nặng.
* **Chỉ dùng kiến trúc kết hợp** khi thực sự cần tách biệt giữa tầng phân tích/huấn luyện offline và lõi thực thi online, và đã đo đạc kỹ để chi phí giao tiếp nội bộ không làm lỡ nhịp tick.

---

## 3. Kiến trúc Nội tại Tối ưu cho Bot Thích nghi ("Ăn cỏ" vs "Ăn thịt")

Để không bị bắt bài hoặc bị đối thủ counter khi cố định một lối chơi từ đầu trận, bot nên được thiết kế theo **3 tầng độc lập**:

### Tầng 1: World & Threat Layer (Nhận thức & Bản đồ hóa tình huống)
Mỗi tick, chuẩn hóa raw state thành các lớp dữ liệu (grid layers) để truy vấn nhanh:
* **Danger Map theo thời gian ($t, t+1, t+2\dots$):** Dự đoán vùng nổ của bom, quỹ đạo đạn, bẫy đã kích hoạt, và vùng ảnh hưởng của NPC nguy hiểm.
* **Resource & Objective Map:** Vị trí các item, sản phẩm, điểm số tiềm năng và giá trị thực tế của chúng theo khoảng cách.
* **Opponent Model:** Vị trí, hướng di chuyển, tốc độ, trạng thái máu/vật phẩm hiện tại của đối thủ để ước lượng vùng đối thủ có thể khống chế hoặc điểm yếu có thể khai thác.

### Tầng 2: Strategic Utility / Mode Arbiter (Bộ điều phối chiến thuật động)
Thay vì hardcode một chiến thuật duy nhất, bot chấm điểm mức độ phù hợp (Utility Score) của từng trạng thái chiến thuật dựa trên bối cảnh hiện tại:
* **Chế độ "Ăn cỏ" (Tích điểm & Tối ưu tài nguyên):** Ưu tiên khi bản đồ nhiều tài nguyên an toàn, đang dẫn điểm cần giữ nhịp, hoặc chưa đủ trang bị/vị thế để giao tranh.
* **Chế độ "Ăn thịt" (Săn hạ gục & Ép giao tranh):** Kích hoạt khi đối thủ thấp máu, đi vào góc hẹp/đường cụt, hoặc khi bot đang nắm giữ vật phẩm/vị trí có khả năng kết liễu cao.
* **Chế độ Kiểm soát / Phòng thủ:** Kích hoạt khi bị bao vây, thiếu tài nguyên, hoặc cần đặt bẫy/chặn đường để bảo toàn lợi thế cuối trận.
* *Lưu ý quan trọng:* Áp dụng **ngưỡng chuyển đổi (Hysteresis)** để tránh việc bot đổi ý liên tục qua lại giữa hai tick liên tiếp khi điểm đánh giá của hai chiến thuật xấp xỉ nhau.

### Tầng 3: Tactical Planner & Short-horizon Simulator (Lập kế hoạch & Kiểm tra rủi ro)
* Sinh các ứng viên hành động khả dĩ (di chuyển theo hướng, đặt bom/bẫy, dùng vật phẩm, đứng chờ).
* Mô phỏng ngắn vài bước tiếp theo để loại bỏ các nước đi dẫn tới tự sát, kẹt đường thoát, hoặc rơi vào vùng nguy hiểm của đối thủ/NPC.
* Chọn hành động mang lại kỳ vọng điểm cao nhất theo chế độ chiến thuật đang kích hoạt.

---

## 4. Lộ trình Luyện tập & Triển khai Thực tế

1. **Giai đoạn 1 — Mổ xẻ luật & giao thức (1–2 ngày):**
   * Đọc kỹ `TAI_LIEU_LUAT_CHOI.md`, `THAY_DOI.md`, các file `NANG_CAP_*.md` và `server.js`.
   * Chạy thử server local (`Mo_Server.bat` / `Mo_Server.command`), quan sát luồng dữ liệu state/action và cơ chế xử lý khi hết giờ hoặc mất kết nối.
2. **Giai đoạn 2 — Xây dựng Baseline Bot an toàn (2–3 ngày):**
   * Hoàn thiện tầng kết nối LAN (tự động nhận cấu hình host/port, xử lý ngoại lệ, đảm bảo luôn phản hồi đúng hạn mỗi tick).
   * Đảm bảo bot di chuyển mượt, không kẹt, né được nguy hiểm cơ bản và hoàn thành vòng lặp mục tiêu đơn giản.
3. **Giai đoạn 3 — Nâng cấp bộ não chiến thuật & Sparring (3–5 ngày):**
   * Xây dựng 3 tầng xử lý (Threat Map → Utility Arbiter → Tactical Planner).
   * Dùng `tournament.js` (hoặc script đấu batch headless) cho bot tự đấu với các phiên bản cũ của chính mình và các bot giả lập chuyên biệt (bot chuyên farm điểm, bot chuyên săn kill, bot đặt bẫy) để tinh chỉnh trọng số chuyển chế độ.
4. **Giai đoạn 4 — Tối ưu biên & Chuẩn bị thi đấu LAN (2–3 ngày cuối):**
   * Ghi log các trận thua hoặc trận có điểm thấp để tìm lỗi phán đoán.
   * Kiểm tra hiệu năng CPU/RAM và độ trễ phản hồi khi chạy liên tục nhiều trận trên mạng LAN, đồng thời theo dõi các bản vá luật mới từ ban tổ chức (nếu có).