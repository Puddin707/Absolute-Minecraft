# Danh mục Mob đã thêm vào Game

Hiện có **12 sinh vật gốc (`Species`)** từ **Alex's Mobs (`1.20`) (Đợt 0 + Đợt 1 kèm toàn bộ mob liên kết)**, chạy qua model/animation Citadel ([citadel.rs](../../../crates/horizon-client/src/mobs/citadel.rs), [pack1_models.rs](../../../crates/horizon-client/src/mobs/citadel/pack1_models.rs)), AI gói 1 ([pack1_ai.rs](../../../crates/horizon-client/src/mobs/citadel/pack1_ai.rs)), đồng bộ LAN/Singleplayer đầy đủ ([lan/mod.rs](../../../crates/horizon-client/src/game/network/lan/mod.rs), [remote_mob_data.rs](../../../crates/horizon-client/src/game/network/remote_mob_data.rs), [remote/tick.rs](../../../crates/horizon-client/src/game/network/remote/tick.rs)), lưu/tải NBT chuẩn Java 1.20 ([entity_nbt.rs](../../../crates/horizon-client/src/entity_nbt.rs)), và runtime [builtin_alexs_mobs.rs](../../../crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs) ([pack1.rs](../../../crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack1.rs), [falconry.rs](../../../crates/horizon-client/src/game/modding/builtin_alexs_mobs/falconry.rs)).

## 1. Gấu Xám (`alexsmobs:grizzly_bear` — `Species::GrizzlyBear`) — **100% cơ chế & easter egg Java 1.20**
- **Spawn tự nhiên**: Taiga / Grove / Forest trên mặt `#alexsmobs:am_spawns` có độ sáng `rawBrightness > 8` (có thể kèm 0–2 gấu con).
- **AI & Chiến đấu**:
  - Đứng bằng 2 chân (đổi hitbox `1.7 x 2.75` khi đứng) & rống đe dọa khi nhìn thấy người chơi Sinh tồn lại gần `< 5` block (`mustSee = true`, trừ khi vừa ăn mật ong hoặc tên `"Freddy"`).
  - Ngồi yên hoàn toàn khi ăn, ngồi nghỉ hoặc lệnh Stay (`CitadelSit` khóa `MOVE | JUMP` + `nav_stop()` + giảm dần vận tốc ngang).
  - Bị đánh **phản công ngay** (`PolarBearHurtByTargetGoal`) trên cả server/integrated LAN singleplayer (`collect_live_players`), đuổi theo và ra đòn; gấu con bị đánh sẽ gọi gấu lớn gần đó.
  - Đòn đánh keyframe Citadel (`BearAnim` đồng bộ LAN -> client): `Maul` (`4.0` dmg × 4 nhịp) & `SwipeL`/`SwipeR` (`8.0` dmg + đẩy lùi ngang). Hỗ trợ bảo vệ người cưỡi (`last_hurt_mob`) & miễn nhiễm đồng minh.
  - Săn Cáo & Sói hoang dã; sợ chạy khỏi Ong đang giận (`anger > 0`); tự tìm phá Beehive/Bee Nest lấy Honeycomb.
  - `WildTempt` (`TameableAITempt`): bị dụ đi theo khi cầm đồ ăn trước khi thuần; gấu đã thuần giảm sát thương nhận từ nguồn không phải người chơi/tên `(amount + 1) / 3`.
  - Miễn nhiễm sát thương `InWall` và `Sting` (ong đốt).
  - **Loot chết**: Gấu trưởng thành rớt `-1..2` `alexsmobs:bear_fur` + **`1% (+1%/Looting)` `alexsmobs:bear_dust`** (gấu con không rớt đồ).
- **Thuần hóa, Ăn, Mùa & Tương tác**:
  - **Ăn thật 100 tick (chuẩn Java `mobInteract`)**: Gấu hoang nhặt cá hồi/mật ong/củ dền **rớt dưới đất**, ngồi xuống cầm đồ trên tay phải (`MAINHAND`), vung tay nhai, văng mảnh vụn `ParticleType::Item` + tiếng nhai; mật ong giúp dịu 700 tick & hồi 10 máu (uống chai trả `glass_bottle`), rồi ăn cá hồi sống (`30%` cơ hội thuần hóa); gấu đã thuần chuột phải `minecraft:salmon` để sinh sản.
  - Đắp tuyết đúng `minecraft:snow` (`SnowPerm`, `flag2 = true`), cạo tuyết bằng Xẻng (không rớt snowball), tự bám tuyết ở biome tuyết khi mưa tuyết & tan trong nước/lửa trừ khi `SnowPerm`; rụng `alexsmobs:bear_fur` định kỳ chuẩn `FurTime`; chuột phải để **cưỡi**, Shift+chuột phải đổi 3 lệnh (`Wander` / `Follow` / `Stay`).
  - **Easter egg `"Freddy"` & ngày 1/4 (`is_april_fools_date()`)**: Chuỗi 5 pha chuẩn `GrizzlyBearAIAprilFools` (rình -> mất điện + hiệu ứng `alexsmobs:power_down` khóa chạy/nhảy/sương mù đen + tiếng `april_fools_power_outage` -> bật `april_fools_music_box` + chớp mắt sáng `LayerFreddyEyes` -> ẩn model + tiếng thét `april_fools_scream` + sát thương chí mạng/còn 1 HP ở Hardcore).

## 2. Chim Cu Chạy (`alexsmobs:roadrunner` — `Species::Roadrunner`) — **~99% Java 1.20**
- **Spawn tự nhiên**: Desert / Badlands trên `#roadrunner_spawns` (`rawBrightness > 8`, tỷ lệ `1/25` biến thể `"Meep"`).
- **AI & Hành vi**:
  - Chạy nhanh với `AnimalAIWanderRanged` & `Tempt`; tên chứa `"meep"` hoặc ngày `1/4` (`is_april_fools_date()`) hóa biến thể `Meep` chạy tốc độ `1.0`, tắt tiếng bước chân, bắn hạt khói lửa trại từ server (chạy đúng cả Singleplayer & LAN); chim thường có tỷ lệ `1/2000` kêu `roadrunner_meep`; giảm tốc độ rơi khi ở trên không.
  - Chủ động săn `Spider`, `CaveSpider`, `Silverfish`, `Endermite` (`interval = 55`) với hoạt ảnh cắn `ATTACK_TICK = 5` (gây `2.0` dmg).
  - `Panic` khi bị hoảng loạn, `Breed` + `FollowParent` sinh con.
  - Miễn nhiễm rơi (`fall_immune = true`), miễn nhiễm xương rồng (`DamageKind::Cactus`) và miễn nhiễm đe rơi (`DamageKind::FallingAnvil`).
  - Rụng `alexsmobs:roadrunner_feather` đúng chu kỳ `FeatherTime` của Java `1.20` (`24000..48000` tick); chết rớt `-2..1` `roadrunner_feather` & `0..2` `feather` + `Looting` (chim non không rớt).
- **Ghi chú (~1%)**: Đợi thêm mob `Rattlesnake` & bọ `maggot`/`mosquito_larva` ở Đợt sau (tạm giữ đồ ăn `spider_eye`/hạt để vẫn nhân giống được ở Đợt 0).

## 3. Quạ (`alexsmobs:crow` — `Species::Crow`) — **100% tính năng & AI cốt lõi Java 1.20**
- **Spawn tự nhiên**: Plains / Meadow / Taiga / Forest có `rawBrightness > 8`.
- **Bay / Đáp & Animation (`is_flying` + `AIWalkIdle`)**:
  - Chuyển đổi qua lại giữa đi bộ trên đất (`MoveKind::Ground` + `NavKind::Ground`, `no_gravity = false`) và bay lượn (`FlightMoveController`, `no_gravity = true`).
  - Khi rơi tự do (`!on_ground && !in_water && !baby && vy < -0.05`) tự bật `is_flying` (`m.extra.flag = true`) để bung cánh lượn êm, **không bị co rúm ngồi lúc rơi**, đồng thời quạ con / quạ nhảy bật nhẹ không xòe cánh sai (`st.fly` chỉ theo `m.extra.flag`).
  - Khi bay lâu (`time_flying >= 50`), tự tìm mặt đất đặc (`getBlockGrounding`), hạ độ cao và khi chạm đất (`on_ground && time_flying > 10`) tự gập cánh đáp mượt (`flyProgress` `5 -> 0`).
  - Tránh bay xuống trên mặt nước (`over_water`).
- **Tương tác & AI**:
  - Bay tránh người chơi không cúi ở Sinh tồn (`AIScatter`), sợ `Carved Pumpkin` / `Jack o'Lantern` (`AIAvoidPumpkins`).
  - `CrowAICircleCrops`: tuân thủ gamerule `mob_griefing`, bay vòng quanh cây trồng (`wheat`, `carrots`, `potatoes`, `beetroots`), mổ giảm từng cấp `age - 1` (chỉ phá + rớt đồ khi `age == 0`).
  - Nhặt bất kỳ đồ ăn nào (`isEdible()` + hạt + trứng + đường) vào mỏ ăn 60 tick (bị đánh sẽ làm rớt đồ trong mỏ) -> `pumpkin_seeds` có `30%` cơ hội thuần hóa; quạ thuần giảm sát thương nhận từ nguồn không phải người chơi/tên `(amount + 1) / 4`.
  - Thuần hóa có **4 lệnh** (`Wander` / `Follow` / `Stay` / `Gather`): Lệnh 1 bay vòng & **đậu lên vai chủ** (`crow_to_shoulder`), Lệnh 3 nhặt đồ cất vào **Chest có gắn Item Frame** trùng loại vật phẩm.
  - Tự hồi máu khi đứng trên `Hay Block`; tấn công lao xuống mổ (`CrowAIMelee`: `4.0` dmg lên Undead, `1.0` dmg lên mob thường); hỗ trợ `OwnerHurtBy`/`OwnerHurt`; miễn nhiễm `InWall` & `Cactus`; **chết rớt `0..1` `feather` + `Looting` (quạ con không rớt)**; **bế được bằng Carry On ra đúng Quạ**.

## 4–12. Đợt 1 + Toàn bộ Mob liên kết chéo (`pack1_models.rs`, `pack1_ai.rs`, `pack1.rs`, `falconry.rs`)

4. **Rắn Đuôi Chuông (`alexsmobs:rattlesnake` — `Species::Rattlesnake`)**:
   - Cuộn tròn (`Curled`) rung đuôi phát `alexsmobs:rattlesnake_loop` mỗi `50` tick khi phát hiện mối đe dọa; cắn (`ANIMATION_BITE` 15 tick) gây `Poison` (300t amp 2, trừ `Roadrunner` chỉ 1 dmg không độc); miễn nhiễm `Poison`; bị `Roadrunner` săn; rớt `alexsmobs:rattlesnake_rattle`.
5. **Ruồi (`alexsmobs:fly` — `Species::Fly`)**:
   - Lượn vòng quấy rối Zombie/Husk/Drowned (`AnnoyZombieGoal`), sợ Nhện; ở Nether quá `300` tick lột xác thành `Crimson Mosquito` nhỏ (`from_fly = true`, scale `0.2 -> 1.0`); chết rớt `0..2 (+Looting)` `alexsmobs:maggot`.
6. **Gấu Mèo (`alexsmobs:raccoon` — `Species::Raccoon`)**:
   - Nhặt đồ ăn rớt -> tìm nước gần nhất để rửa (`wash_ticks` 100t, `minecraft:sugar` 20t tan biến); rửa `#forge:eggs` do người chơi ném có `30%` thuần hóa; mở Rương/Thùng (`chest_openers`) trộm đồ ăn; móc túi `MerchantOffer` từ Villager nếu không có `Iron Golem` trong `25` block; trang bị/cắt 16 màu thảm khăn quàng (`jeb_` đổi cầu vồng); lấy đồ trên tay & đổi 3 lệnh (`Wander`/`Follow`/`Stay`); ăn `Glow Berries` để kết bạn cho `Blue Jay` cưỡi lưng; tên `"Rigby"` đổi texture đặc biệt; chết rớt `alexsmobs:raccoon_tail`.
7. **Đại Bàng Đầu Trắng (`alexsmobs:bald_eagle` — `Species::BaldEagle`)**:
   - Thuần bằng `alexsmobs:fish_oil` (50%), hồi máu bằng cá, nhân giống bằng `rotten_flesh`; đội/gỡ `alexsmobs:falconry_hood`.
   - **Hệ thống Falconry hoàn chỉnh (`falconry.rs`)**: Cầm `alexsmobs:falconry_glove` đậu lên tay (`0.5x` góc nhìn thứ nhất, đúng cánh tay ở góc nhìn thứ 3), chuột trái phóng lao `AITackle` theo tia ngắm `128` block, và điều khiển **Camera Drone FPV / ThirdPerson** khi đội `Falconry Hood` (kèm xoay chuột điều hướng, khóa mục tiêu trên tâm ngắm, force-load `3x3` chunk tạm `TransientTicket`, tự quay về khi nhấn Shift / tháo găng / >150 block / bị thương / hết 12000 tick).
8. **Chuột Nhảy (`alexsmobs:jerboa` — `Species::Jerboa`)**:
   - Nhảy bật xa (`jump`/`rebound`), cuộn tròn ngủ ban ngày (`Sleeping`), xin ăn khi thấy người chơi cầm hạt giống; cho hạt nhận hiệu ứng `alexsmobs:fleet_footed` (`30%`, `12000` tick, đánh nó sẽ bị tước hiệu ứng); nhân giống bằng côn trùng (`maggot` / `mosquito_larva` / `leafcutter_ant_pupa`).
9. **Gián (`alexsmobs:cockroach` — `Species::Cockroach`)**:
   - Khi còn `<= 1` máu có `1/3` cơ hội sống sót không đầu (`Headless`); đeo/tháo `alexsmobs:maraca` để nhảy múa + đội Sombrero + 4 maraca gắn chân & truyền nhạc `La Cucaracha` (hoặc nhảy cạnh Jukebox); cho bánh mì thành `Breaded` hết sợ người chơi; sinh sản/đẻ `alexsmobs:cockroach_ootheca` (`24000..48000` tick); miễn nhiễm rơi, chết đuối, kẹt tường, nổ, đe rơi.
10. **Giẻ Cùi Lam (`alexsmobs:blue_jay` — `Species::BlueJay`)**:
    - Tỉ lệ `1/30` ra biến thể lấp lánh (`Shiny`); cho hạt giống để hót `blue_jay_song` & làm mọi quái (`monster`) trong `64` block phát sáng (`Glowing` 1200t); cho `Glow Berries` kết bạn và bay cưỡi lên lưng `Raccoon`.
11. **Cá Giọt Nước (`alexsmobs:blobfish` — `Species::Blobfish`)**:
    - Tự kiểm tra cột nước `10` block phía trên (trừ khi bôi `slime_ball` = `Slimed`) để chuyển giữa hình dạng dưới đáy sâu & biến dạng áp suất (`Depressurized`); múc bằng `water_bucket` thành `alexsmobs:blobfish_bucket` và thả lại nước; kích thước ngẫu nhiên `0.75..1.25`; chết rớt `blobfish` + 5% `bone_meal`.
12. **Muỗi Đỏ Thẫm (`alexsmobs:crimson_mosquito` — `Species::CrimsonMosquito`)**:
    - Spawn tại Crimson Forest ở Nether hoặc hóa từ Ruồi; bám lên nạn nhân (`passenger = true`) hút máu mỗi 20 tick gây 2 dmg + tăng `BloodLevel` (`0..4`); chết rớt `10% (+1%/Looting)` `mosquito_proboscis` & `blood_sac` (khi có máu); miễn nhiễm lửa/dung nham/rơi/chết đuối/kẹt tường.

## Kết quả kiểm thử gần nhất (`AbsoluteMinecraft.exe` qua `horizon-ctl`)
- Đánh Gấu Xám bằng kiếm kim cương ở Sinh tồn (lộ thiên): gấu tụt máu (`55.0 -> 48.0`), lập tức khóa mục tiêu `"Player"` (`PolarBearHurtByTargetGoal`), chạy `MeleeAttack`, đứng dậy (`ints[0]=1`) và đánh tụt máu người chơi (`20.0 -> 4.83 HP`, hoặc hạ gục ở lượt trước).
- Ném `minecraft:salmon` gần Gấu Xám: gấu tự nhặt cầm lên tay (`held: "minecraft:salmon"`), chuyển sang tư thế ngồi (`sitting: true`, `eating = 1`).
- Thả Quạ từ độ cao `+12` block: `sitting: false`, bung cánh lượn ngang rồi mới hạ dần độ cao (`91.52 -> 89.71`), không bị ngồi hay rớt gãy.
