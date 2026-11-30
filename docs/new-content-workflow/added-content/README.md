# Danh mục Content đã thêm vào Horizon

Tổng hợp toàn bộ content gốc (`native / built-in`) đã tích hợp trực tiếp vào game, chia theo từng nhóm để dễ tra cứu và kiểm tra kết hợp chéo khi thêm content mới.

## Mục lục

- [mobs.md](mobs.md) — Toàn bộ Mob đã thêm (Species gốc, AI, hành vi, mức độ parity % so với Java).
- [items-and-effects.md](items-and-effects.md) — Toàn bộ Vật phẩm, Trang bị, Sách, Spawn Egg & Hiệu ứng (`MobEffect`).
- [blocks-and-features.md](blocks-and-features.md) — Toàn bộ Block (`Waystones`) và Tính năng hệ thống (`Carry On`, `JEI`, `AppleSkin`, `Enchantment Descriptions`, `Citadel 3D/Book`).

## Bảng Kết hợp chéo giữa các Content hiện tại

| Content A | Kết hợp với Content B | Cơ chế tương tác đã làm trong code |
|---|---|---|
| `Alex's Mobs` (12 loài Đợt 0 + Đợt 1) | **Carry On** (`builtin_carry_on.rs`) | Shift + chuột phải tay không để bế mob hợp lệ — hiển thị đúng tên song ngữ + mô hình 3D Citadel gốc. |
| `Alex's Mobs` (công thức item) | **JEI** (`builtin_jei.rs`) & **Animal Dictionary** (`citadel_book.rs`) | Công thức chế tạo/pha thuốc trong `Animal Dictionary` đọc trực tiếp hệ thống recipe, link mob 3D bấm mở chương sách chi tiết EN/VI. |
| `alexsmobs:animal_dictionary` | **Mobs** (cả 12 loài Alex's Mobs) | Cầm sách chuột phải thẳng vào sinh vật để mở đúng trang bách khoa toàn thư của loài đó. |
| `alexsmobs:grizzly_bear` | **Vanilla Bees / Beehive / Fox / Wolf** | Gấu tự tìm phá tổ ong có mật (`honey_level > 0`), gọi ong tấn công gấu; gấu hoang dã sợ ong đang tức (`anger > 0`), săn Cáo/Sói. |
| `alexsmobs:crow` | **Chest + Item Frame + Hay Block + Carved Pumpkin** | Quạ Lệnh 3 (`Gather`) nhặt đồ rớt cất vào rương có gắn `ItemFrame` mẫu vật phẩm đó; hồi máu trên `Hay Block`; sợ tránh `Carved Pumpkin` / `Jack o'Lantern`; phá nông sản chín; đậu lên vai chủ như Vẹt. |
| `alexsmobs:roadrunner` | **Rattlesnake + Vanilla Spiders + Sand** | Tự động săn Rắn Đuôi Chuông (`Rattlesnake`), Nhện, Silverfish, Endermite; miễn nhiễm rơi & xương rồng & đe rơi; chế `Roadrunner Boots` tăng `+0.1` tốc độ trên cát. |
| `alexsmobs:raccoon` | **Chests / Barrels + Villagers / Iron Golem + Blue Jay** | Rửa đồ ăn ở nước (`Sugar` hòa tan, `Egg` từ người chơi ném có `30%` cơ hội thuần); tự mở rương/thùng trộm đồ ăn; móc túi `MerchantOffer` dân làng nếu không có `Iron Golem` trong 25 block; ăn `Glow Berries` kết bạn cõng `Blue Jay`. |
| `alexsmobs:bald_eagle` | **Falconry Glove + Falconry Hood + Chunk Tickets** | Cho ăn `Fish Oil` thuần hóa `50%`; cầm `Falconry Glove` đậu lên tay (`0.5x` góc nhìn thứ nhất, đúng cánh tay ở góc nhìn thứ 3); chuột trái phóng theo tia ngắm 128 block bắt/lao đòn; đội `Falconry Hood` điều khiển camera FPV chim ưng kèm force-load chunk tạm (`<= 150` block). |
| `alexsmobs:fly` & `alexsmobs:crimson_mosquito` | **Nether + Blood Sprayer + Bug Pheromones** | Ruồi ở Nether quá `300` tick biến thành `Crimson Mosquito` nhỏ (`from_fly = true`); muỗi bám hút máu tăng 4 tầng, rớt `Blood Sac` nạp `Blood Sprayer` & `Mosquito Proboscis`; thuốc `Bug Pheromones` giúp toàn bộ chân khớp không chủ động tấn công. |
| `alexsmobs:jerboa` & `alexsmobs:blue_jay` | **Fleet-Footed & Hostile Monsters** | Cho `Jerboa` hạt để nhận `Fleet-Footed` (`+0.2` tốc độ khi chạy nhảy, mất nếu đánh nó); cho `Blue Jay` hạt để hát và phát sáng (`Glowing`) mọi quái trong `64` block. |
| `alexsmobs:cockroach` | **Jukebox + Maracas + Ootheca** | Đeo `Maraca` nhảy kèm Sombrero & lan truyền `La Cucaracha` cho gián khác + đồng bộ với Jukebox; còn `<= 1` máu có `1/3` tỉ lệ mất đầu (`headless`); ném `Cockroach Ootheca` nở `0–2` gián con. |
| `Waystones` (`waystones:*`) | **Carry On** (`builtin_carry_on.rs`) | Block `waystones:*` được đưa vào blacklist không cho bế để tránh hỏng liên kết cổng dịch chuyển multi-block. |

> **Ghi chú:** Tất cả 12 loài & kết hợp chéo giữa Đợt 0 và Đợt 1 đã được nối đầy đủ trong codebase.
