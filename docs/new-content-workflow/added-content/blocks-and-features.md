# Danh mục Block & Tính Năng Hệ Thống đã thêm

## 1. Blocks đã thêm (`waystones:*`)

Toàn bộ block từ mod **Waystones** (`horizon-mods/waystones/data/waystones/horizon/block/`), vận hành qua [builtin_waystones.rs](../../../crates/horizon-client/src/game/modding/builtin_waystones.rs):
- **Waystones (11 biến thể)**: `waystone`, `andesite_waystone`, `blackstone_waystone`, `deepslate_waystone`, `end_stone_waystone`, `mossy_andesite_waystone`, `mud_bricks_waystone`, `prismarine_waystone`, `purpur_waystone`, `red_nether_bricks_waystone`, `sandstone_waystone` (cùng trạng thái `waystone_active`, `waystone_top`, `waystone_top_active`).
- **Portstones (9 biến thể)**: `portstone`, `amethyst_portstone`, `copper_portstone`, `diamond_portstone`, `emerald_portstone`, `gold_portstone`, `lapis_portstone`, `prismarine_portstone`, `redstone_portstone`.
- **Sharestones (8 biến thể màu)**: `amethyst_sharestone`, `copper_sharestone`, `diamond_sharestone`, `emerald_sharestone`, `gold_sharestone`, `lapis_sharestone`, `prismarine_sharestone`, `redstone_sharestone`.
- **Warp Plate**: `warp_plate`.

---

## 2. Tính năng & Hệ thống Built-in (`builtin_*` & Engine mở rộng)

| Tính năng | File chính trong Rust | Mô tả & Tích hợp |
|---|---|---|
| **Citadel 3D & Book Runtime** | `mobs/citadel.rs`, `game/modding/citadel_book.rs`, `game/interface/books.rs` | Render model phân cấp không cần Java, nội suy `prev->curr`, `ModelAnimator` keyframe, và UI sách `GuiBasicBook` có 3D mob preview & recipe grid. |
| **Alex's Mobs Đợt 0 (Native `Species`)** | `mobs/species.rs`, `game/modding/builtin_alexs_mobs.rs` | 3 mob gốc (`GrizzlyBear`, `Roadrunner`, `Crow`), đồ, hiệu ứng, AI riêng và Animal Dictionary. |
| **Waystones** | `game/modding/builtin_waystones.rs` | Hệ thống kích hoạt Waystone, giao diện danh sách dịch chuyển, tiêu hao XP/cuộn giấy, Sharestone & Warp Plate. |
| **Carry On** | `game/modding/builtin_carry_on.rs` | Shift + chuột phải bằng tay không để nhấc & đặt Block/Chest (giữ nguyên đồ bên trong) hoặc Mob (bao gồm cả `alexsmobs:*`); chặn nhặt `waystones:*`. |
| **JEI (Just Enough Items)** | `game/modding/builtin_jei.rs` | Bảng tra cứu item & công thức chế tạo trực tiếp trong kho đồ. |
| **AppleSkin** | `game/modding/builtin_apple_skin.rs` | Hiển thị lượng đói & độ no (saturation) sẽ hồi trước khi ăn. |
| **Enchantment Descriptions** | `game/modding/builtin_ench_desc.rs` | Thêm dòng mô tả tác dụng phù phép trên tooltip sách/đồ phù phép. |
