# Danh mục Đồ (Items), Trang Bị, Spawn Egg & Hiệu Ứng (Effects)

Tất cả ID đã kiểm tra đối chiếu trực tiếp từ `horizon-mods/alexsmobs/` và `horizon-mods/waystones/`.

## 1. Alex's Mobs (`alexsmobs:*`)

### Sách & Đồ chức năng / Nguyên liệu
| ID | Tên / Công dụng | Kết hợp / Chức năng |
|---|---|---|
| `alexsmobs:animal_dictionary` | Sách Bách Khoa Động Vật (`GuiBasicBook`) | Chuột phải để mở sách chung, hoặc chuột phải vào cả 12 mob để mở trang loài đó; xem mô hình 3D xoay + công thức craft + song ngữ EN/VI. |
| `alexsmobs:bear_fur` | Lông Gấu Xám | Rớt từ Gấu Xám định kỳ hoặc khi chết. |
| `alexsmobs:bear_dust` | Bụi Gấu (`Rarity.EPIC`) | Rớt `1% (+1%/Looting)` khi Gấu Xám trưởng thành chết; chuột phải phát tiếng `alexsmobs:bear_dust` (cooldown 3 tick). |
| `alexsmobs:roadrunner_feather` | Lông Chim Cu Chạy | Rớt từ Roadrunner định kỳ hoặc khi chết; nguyên liệu craft `Roadrunner Boots`. |
| `alexsmobs:rattlesnake_rattle` | Chuông Đuôi Rắn | Rớt từ Rattlesnake; chế `alexsmobs:maraca` (kèm `cockroach`). |
| `alexsmobs:maraca` | Lục Lạc (`Maraca`) | Chuột phải phát tiếng rung (cooldown 3 tick); đưa cho `alexsmobs:cockroach` đeo nhảy + Sombrero. |
| `alexsmobs:maggot` | Giòi (`Maggot`) | Rớt từ Ruồi; thức ăn sinh sản Chuột Nhảy / Giẻ Cùi Lam; pha thuốc `Bug Pheromones`. |
| `alexsmobs:raccoon_tail` | Đuôi Gấu Mèo | Rớt từ Raccoon; chế `Frontier Cap`. |
| `alexsmobs:falconry_hood` | Mũ Chim Ưng | Đội lên Đại Bàng thuần để mở góc nhìn FPV Camera + steering khi phóng bằng Găng. |
| `alexsmobs:falconry_glove` | Găng Tay Chim Ưng | Giữ trên tay/tay phụ cho Đại Bàng đậu (`falconry_glove_hand` khi cầm trên tay); chuột trái phóng theo tia nhìn 128 block. |
| `alexsmobs:blobfish` & `alexsmobs:blobfish_bucket` | Cá Giọt Nước & Xô Cá Giọt Nước | Múc Cá Giọt Nước bằng Xô nước & thả lại nước; nấu thành `Fish Oil`. |
| `alexsmobs:fish_oil` | Dầu Cá | Nấu từ Cá Giọt Nước; uống tạo hiệu ứng `Oiled`; cho Đại Bàng ăn để thuần hóa (`50%`). |
| `alexsmobs:blood_sac` & `alexsmobs:mosquito_proboscis` | Túi Máu & Vòi Muỗi | Rớt từ `Crimson Mosquito`; chế & nạp đạn cho `Blood Sprayer`. |
| `alexsmobs:mosquito_larva` | Ấu Trùng Muỗi | Thức ăn bọ cho Chuột Nhảy & Giẻ Cùi Lam. |
| `alexsmobs:blood_sprayer` | Súng Phun Máu | Giữ chuột phải bắn liên thanh `mosquito_spit` gây `4` dmg; nạp lại đạn bằng `blood_sac` (`damage >= 99` đổi model rỗng `blood_sprayer_empty`). |
| `alexsmobs:cockroach_wing_fragment` & `alexsmobs:cockroach_wing` | Mảnh Cánh & Cánh Gián | Cánh gián chế từ 9 mảnh cánh; pha/dùng chế tạo. |
| `alexsmobs:cockroach_ootheca` | Bọc Trứng Gián | Gián đẻ ra theo chu kỳ; ném vỡ nở `0–2` gián con. |

### Trang bị (Armor / Helmets / Boots)
| ID | Tên / Công dụng | Kết hợp / Hiệu ứng |
|---|---|---|
| `alexsmobs:roadrunner_boots` | Giày Cu Chạy | Khi mang và đứng trên `sand`, `red_sand`, `suspicious_sand`, tự cộng modifier `+0.1` `minecraft:movement_speed`. |
| `alexsmobs:frontier_cap` | Mũ Lông Biên Giới | Model 3D với đuôi gấu mèo đung đưa khi đi; khi ngồi (Sneak) tăng `+0.1` `minecraft:movement_speed`. |

### Trứng Triệu Hồi (Spawn Eggs — tất cả 12 loài có sprite màu chuẩn riêng)
- `alexsmobs:spawn_egg_grizzly_bear`, `alexsmobs:spawn_egg_roadrunner`, `alexsmobs:spawn_egg_crow`
- `alexsmobs:spawn_egg_rattlesnake`, `alexsmobs:spawn_egg_fly`, `alexsmobs:spawn_egg_raccoon`, `alexsmobs:spawn_egg_bald_eagle`
- `alexsmobs:spawn_egg_jerboa`, `alexsmobs:spawn_egg_cockroach`, `alexsmobs:spawn_egg_blue_jay`, `alexsmobs:spawn_egg_blobfish`, `alexsmobs:spawn_egg_crimson_mosquito`

### Hiệu ứng (`MobEffect` & Potions)
- `alexsmobs:knockback_resistance` (kháng đẩy lùi 50%)
- `alexsmobs:power_down` (Cúp Điện — giảm `-100%` tốc độ chạy, khóa nhảy trên cạn & làm sương mù tối đen khi Freddy kích hoạt)
- `alexsmobs:fleet_footed` (Nhanh Nhẹn — nhận từ Jerboa, `+0.2` `movement_speed` khi chạy nhảy / 5t coyote)
- `alexsmobs:bug_pheromones` (Hương Côn Trùng — thuốc `bug_pheromones` / `long_bug_pheromones` + Splash/Lingering, ngăn quái chân khớp chủ động tấn công trừ khi bị đánh trước)
- `alexsmobs:oiled` (Trơn Dầu — nhận khi uống `Fish Oil`, tự nổi & triệt tiêu rơi khi ở trong nước hoặc ngoài trời mưa)

### Creative Tab
- `alexsmobs:alexsmobs`

---

## 2. Waystones (`waystones:*`)

### Đá Dịch Chuyển Cầm Tay (`Warp Stones`)
- `waystones:warp_stone` (chuẩn)
- 8 biến thể chất liệu/màu: `amethyst_warp_stone`, `copper_warp_stone`, `diamond_warp_stone`, `emerald_warp_stone`, `gold_warp_stone`, `lapis_warp_stone`, `prismarine_warp_stone`, `redstone_warp_stone`

### Cuộn Giấy Dịch Chuyển (`Scrolls`) & Mảnh (`Shards`)
- Cuộn giấy: `waystones:blank_scroll`, `waystones:bound_scroll`, `waystones:portal_scroll`, `waystones:return_scroll`, `waystones:warp_scroll`
- Mảnh năng lượng: `waystones:dormant_shard`, `waystones:attuned_shard`, `waystones:crumbling_attuned_shard`

### Creative Tab
- `waystones:waystones`
