# Chế độ trận

Mỗi trận server bốc ngẫu nhiên 1 chế độ. Chế độ đổi giao diện, và một số chế độ có luật riêng — bot nên đọc `config.theme` (trong `welcome` và mỗi lần `start`) để đổi chiến thuật.

| `config.theme` | Tên | Luật khác so với Cơ bản |
|---|---|---|
| `basic` | Cơ bản | Giám đốc 1 lần lúc còn 03:00, rơi 4–15 đồng × $1 |
| `le-hoi` | Lễ hội | Giống Cơ bản |
| `mua-dong` | Mùa đông | **Không có Giám đốc**, không có tiền rơi |
| `tet` | Tết | Giám đốc đi **phát lì xì 4 lần**, ở phút 1, 2, 3, 4 (đồng hồ 04:00, 03:00, 02:00, 01:00). Mỗi lần 2–4 bao, mỗi bao $1 hoặc $2 (`coins[].value`) |

`config.themeName` là tên tiếng Việt của chế độ. Các luật khác (bo hẹp sân, cúp điện, rò rỉ điện…) giống nhau ở mọi chế độ.

## Luyện riêng 1 chế độ

```bash
node server.js --auto --theme tet   # basic / le-hoi / mua-dong / tet
```

Mặc định mỗi trận bốc ngẫu nhiên 1 chế độ (giống ngày thi); bot đọc `config.theme`.
