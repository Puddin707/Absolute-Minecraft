# Workflow: Thêm Native Mob & Citadel Animation / AI

Áp dụng khi port mob mới từ Minecraft Java / mod (Alex's Mobs, Citadel...) thành **sinh vật gốc (`Species`)** trong Horizon.

## 1. Đăng ký `Species` gốc (không mượn tạm `Wolf` / `Parrot`)

| Bước | File | Việc cần làm |
|---|---|---|
| 1 | `crates/horizon-client/src/mobs/species.rs` | Thêm variant vào `enum Species`; khai báo vào `BUILTIN: &[Def]` (tên `mod:mob`, sounds, step, baby scale); cập nhật `vanilla_id()`, `can_be_a_baby()`, `flags()` (`fall_immune`, `omnidirectional`, `animal`). |
| 2 | `crates/horizon-client/src/mobs.rs` | `MobTypes::load_with_models`: ưu tiên tìm `species::BUILTIN` trước `template`, cho phép dùng `citadel::model(&id)` khi không có model vanilla. |
| 3 | `crates/horizon-client/src/mobs/finalize.rs`, `drops.rs`, `spawn_selection.rs` | Bổ sung vào `ageable()`, `drops::is_animal()`, `spawn_selection::is_animal()`. |

## 2. Model 3D, Animation & Layer (Citadel)

| Bước | File | Việc cần làm |
|---|---|---|
| 1 | `crates/horizon-client/src/mobs/citadel.rs` | Thêm `is_citadel_type`, cấu trúc part (`BoxBuilder`), animation keyframe (`ModelAnimator`) & tiến trình mượt `AnimProgress` (`prev_* -> curr_*` cho `sit`, `stand`, `fly`, `attack`, `eating`). |
| 2 | `crates/horizon-client/src/mobs/render.rs` | Layer phủ ngoài (ví dụ mật ong/tuyết), vị trí vật phẩm cầm trên tay/mỏ trong `held_item_transform()`, biến thể đậu vai nếu có. |
| 3 | `crates/horizon-client/src/mobs/riders.rs` | Nếu mob cưỡi được, port động tọa độ ngồi theo tư thế (`positionRider` / `passenger_attachment_at`). |

## 3. AI Goals, Chiến đấu & Hành vi riêng

| Bước | File | Việc cần làm |
|---|---|---|
| 1 | `crates/horizon-client/src/mobs/citadel.rs` | Trong `register_goals()`: đăng ký **cả `m.ai.goals` lẫn `m.ai.targets`** (`HurtByTarget`, `OwnerHurtBy`, `OwnerHurt`, `NearestTarget`). Nếu đòn đánh dùng timer keyframe riêng (tránh đánh 2 lần), dùng `MeleeAttack::new(...).no_hit()`. Trong `ai_step()`: chuyển đổi động `MoveKind` / `NavKind` / `no_gravity` (ví dụ bay vs đáp xuống đất). |
| 2 | `crates/horizon-client/src/mobs/goals.rs` | Cập nhật `is_tamable_animal()` cho mob thuần hóa được; giữ `.no_hit()` cho `MeleeAttack` tùy biến frame đánh. |
| 3 | `crates/horizon-client/src/mobs/ai.rs` | Cập nhật `constructor_maluses`, `accepts_damage` (miễn nhiễm đặc thù + `stand_when_hurt` đứng dậy khi bị đánh). |
| 4 | `crates/horizon-client/src/mobs/tame.rs`, `game/items/combat.rs`, `game/items/mace.rs` | Cập nhật `wants_to_attack`, `ally_of_player` (tránh đánh lan nhầm thú cưng), `tell_owner_pet_died`. |
| 5 | `crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs` | Xử lý tương tác chuột phải (`interact_alexs_mob`), ăn đồ cầm trên tay + hạt mảnh vụn `ParticleType::Item`, rụng lông, sinh sản, cất/lấy đồ rương, spawn theo biome. |

## 4. Đồng bộ Singleplayer / LAN, Save/Load NBT & Tương tác toàn cục

> [!IMPORTANT]
> **Bẫy chết người trong Horizon (`self.player == None` ở Chơi đơn):**
> Chơi đơn trong Horizon chạy qua luồng server LAN nội bộ nên ở logic server (`self.remote.is_none()`), `self.player` **luôn là `None`** — người chơi thật nằm trong `self.lan.hub.guests`!
> - **Không bao giờ** đọc mỗi `self.player` để lấy vị trí, `survival`, `uuid` hay gây sát thương/đậu vai trong AI server -> phải gom cả `self.player` lẫn `self.lan.hub.guests` (dạng `collect_live_players()` / `acting_owner_uuid()` / `self.as_guest(conn, ...)`).
> - Âm thanh và hạt hiệu ứng tạo từ AI server phải phát qua LAN (`level_play_sound` & `lan_send_particles` với `super::lan_particles::QueuedParticle`), kết hợp thêm `tick_*_client` ở phía client.

| Bước | File | Việc cần làm |
|---|---|---|
| 1 | `crates/horizon-client/src/game/network/lan/mod.rs` | Thêm `"mod:mob"` vào `mob_meta_sync` (`sitting`, `tame`, `flag`, `flag2`, `variant`, `counter`, `ints`...) + reset `defaults`; nếu không sẽ rơi vào `_ => {}` và màn hình người chơi không thấy animation/trạng thái mới. |
| 2 | `crates/horizon-client/src/game/network/remote_mob_data.rs` | Giải mã đầy đủ các trường entity metadata đồng bộ từ server về client (`18..=21`...). |
| 3 | `crates/horizon-client/src/game/network/remote/tick.rs` | Gọi hàm tick phía client trong `tick_remote_player_body` để chạy `AnimProgress`, timer đòn đánh/ăn và hạt client trên cửa sổ hiển thị. |
| 4 | `crates/horizon-client/src/entity_nbt.rs` | Thêm ID vào `is_animal()`, lưu và đọc **đủ 100% tên tag NBT chuẩn Java** (`Owner`, `Sitting`, `ForcedToSit`, `Command`, `Flying`, `PerchX/Y/Z`, `FurTime`, `FeatherTime`, `Honeyed`, `Snowy`, `SnowPerm`...). |
| 5 | `crates/horizon-client/src/game/modding/builtin_carry_on.rs` | Dùng `&*mob.kind.id` thay cho `vanilla_id(mob.species())`, thêm tên hiển thị tiếng Việt/Anh và ID spawn egg tương ứng trong `visual_item()`. |

## 5. Tài liệu tra cứu / Sách hướng dẫn trong game

- `crates/horizon-client/src/game/modding/citadel_book.rs` & `crates/horizon-client/src/game/interface/books.rs`: Render sách `GuiBasicBook`, link 3D mob, công thức craft & trang tiếng Anh/Việt (`assets/<mod>/book/...`).

## 6. Kinh nghiệm kiểm lỗi & nguồn tham chiếu Java

- **Luôn port trực tiếp từ source Java gốc đúng phiên bản** (clone tạm vào `.local/<mod>-java` để đối chiếu từng dòng AI goal, selector, reach, hitbox, timer, NBT key, damage reduction, sound/particle). Không đoán hoặc tự bịa hành vi.
- **Tư thế rơi vs ngồi của mob bay**: Trong `ai_step()` (`citadel.rs`), mob biết bay cần xử lý trạng thái rơi tự do (`!on_ground && !in_water && vy < -0.05`) để bật trạng thái bay/bung cánh, tránh bị giữ tư thế ngồi giữa không trung.
- *(Nếu chạy smoke check bằng `horizon-ctl`)*: `--resources` trên Windows phải là đường dẫn tuyệt đối; dùng `--test-terrain` thay vì `--flat`/`--offscreen`, và kiểm tra `looking_at` không vướng block trước khi gọi `attack`.
