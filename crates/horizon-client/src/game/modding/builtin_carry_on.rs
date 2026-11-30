//! Native in-engine implementation of "Carry On" (`tschipp/carryon`) for Absolute Minecraft.
//! Mirrors `PickupHandler`, `PlacementHandler`, `CarryOnCommon`, `CarryOnData`,
//! `CarriedObjectRender`, and `HumanoidModelMixin` from `tschipp/carryon`.

use crate::game::{BlockEntity, BlockStateId, Game, Hit};
use horizon_client::mobs::{Mob, Species};
use horizon_client::text::Text;
use horizon_core::geometry::{Aabb, Vec3};
use horizon_core::position::BlockPos;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// Monotonic epoch bumped whenever server CarryOn state changes for any player.
static CARRYON_SYNC_EPOCH: AtomicU64 = AtomicU64::new(1);

/// Thread-safe carry snapshot shared between the integrated server thread and the client window.
#[derive(Clone)]
enum SyncedCarryPayload {
    Block {
        state: BlockStateId,
        block_name: String,
        selected_slot: usize,
        pickup_tick: i64,
    },
    Mob {
        species_id: String,
        name: String,
        custom_name: Option<String>,
        age: i32,
        variant: u8,
        variant2: u8,
        variant3: u8,
        color: u8,
        sheared: bool,
        chested: bool,
        sitting_pose: bool,
        tame: bool,
        model_scale: f32,
        flag: bool,
        flag2: bool,
        selected_slot: usize,
        pickup_tick: i64,
    },
}

#[derive(Clone)]
struct SyncedCarryEntry {
    epoch: u64,
    payload: Option<SyncedCarryPayload>,
}

static CARRYON_SYNC_MAP: Mutex<Option<HashMap<u128, SyncedCarryEntry>>> = Mutex::new(None);

#[derive(Clone, Debug)]
pub enum CarriedObject {
    Block {
        state: BlockStateId,
        block_name: String,
        entity: Option<BlockEntity>,
        selected_slot: usize,
        pickup_tick: i64,
    },
    Mob {
        mob: Box<Mob>,
        name: String,
        selected_slot: usize,
        pickup_tick: i64,
    },
}

impl CarriedObject {
    pub fn selected_slot(&self) -> usize {
        match self {
            Self::Block { selected_slot, .. } | Self::Mob { selected_slot, .. } => *selected_slot,
        }
    }

    pub fn pickup_tick(&self) -> i64 {
        match self {
            Self::Block { pickup_tick, .. } | Self::Mob { pickup_tick, .. } => *pickup_tick,
        }
    }

    pub fn visual_item(&self) -> String {
        match self {
            Self::Block { block_name, .. } => block_name.clone(),
            Self::Mob { mob, .. } => {
                if let Some(name) = mob.kind.id.strip_prefix("alexsmobs:") {
                    format!("alexsmobs:spawn_egg_{name}")
                } else {
                    format!("{}_spawn_egg", mob.kind.id)
                }
            }
        }
    }

    pub fn is_chest(&self) -> bool {
        match self {
            Self::Block { block_name, .. } => {
                let b = block_name.strip_prefix("minecraft:").unwrap_or(block_name);
                b == "chest"
                    || b == "trapped_chest"
                    || b == "ender_chest"
                    || b.ends_with("_chest")
            }
            Self::Mob { .. } => false,
        }
    }

    pub fn slowness_level(&self) -> u8 {
        match self {
            Self::Block { block_name, entity, .. } => {
                if block_name.contains("shulker_box") || matches!(entity, Some(BlockEntity::Chest(_))) {
                    2
                } else {
                    1
                }
            }
            Self::Mob { mob, .. } => {
                let area = (mob.kind.width * mob.kind.height) as f32;
                let lvl = (area.round() as i32).clamp(1, 4);
                lvl as u8
            }
        }
    }

    /// Vanilla Slowness speed multiplier (`1.0 - 0.15 * (level + 1)`, clamped like CarryOn's potion).
    pub fn speed_multiplier(&self) -> f32 {
        match self.slowness_level() {
            0 => 0.85,
            1 => 0.72,
            2 => 0.62,
            3 => 0.52,
            _ => 0.45,
        }
    }

    pub fn display_text(&self) -> Text {
        match self {
            Self::Block { block_name, .. } => {
                Text::literal(format!("📦 Đang bê: {}", friendly_block_name(block_name)))
            }
            Self::Mob { name, .. } => Text::literal(format!("🐾 Đang bế: {name}")),
        }
    }
}

pub fn friendly_block_name(name: &str) -> String {
    let clean = name.strip_prefix("minecraft:").unwrap_or(name);
    match clean {
        "chest" => "Rương (Chest)".to_string(),
        "trapped_chest" => "Rương bẫy (Trapped Chest)".to_string(),
        "ender_chest" => "Rương Ender (Ender Chest)".to_string(),
        "barrel" => "Thùng gỗ (Barrel)".to_string(),
        "furnace" => "Lò nung (Furnace)".to_string(),
        "blast_furnace" => "Lò luyện kim (Blast Furnace)".to_string(),
        "smoker" => "Lò hun khói (Smoker)".to_string(),
        "hopper" => "Phễu (Hopper)".to_string(),
        "dispenser" => "Máy phân phát (Dispenser)".to_string(),
        "dropper" => "Máy thả (Dropper)".to_string(),
        "brewing_stand" => "Giàn pha thuốc (Brewing Stand)".to_string(),
        "crafting_table" => "Bàn chế tạo (Crafting Table)".to_string(),
        "enchanting_table" => "Bàn phù phép (Enchanting Table)".to_string(),
        "anvil" => "Cái đe (Anvil)".to_string(),
        "chipped_anvil" => "Đe mẻ (Chipped Anvil)".to_string(),
        "damaged_anvil" => "Đe hỏng (Damaged Anvil)".to_string(),
        "spawner" => "Lồng sinh quái (Spawner)".to_string(),
        "jukebox" => "Máy hát đĩa (Jukebox)".to_string(),
        "note_block" => "Khối nốt nhạc (Note Block)".to_string(),
        "beacon" => "Đèn hiệu (Beacon)".to_string(),
        "lectern" => "Bục đọc sách (Lectern)".to_string(),
        "campfire" => "Lửa trại (Campfire)".to_string(),
        "soul_campfire" => "Lửa trại linh hồn (Soul Campfire)".to_string(),
        "beehive" => "Tổ ong nhân tạo (Beehive)".to_string(),
        "bee_nest" => "Tổ ong tự nhiên (Bee Nest)".to_string(),
        "bell" => "Chuông (Bell)".to_string(),
        "shulker_box" => "Hộp Shulker (Shulker Box)".to_string(),
        "crafter" => "Máy chế tạo tự động (Crafter)".to_string(),
        "loom" => "Khung dệt (Loom)".to_string(),
        "stonecutter" => "Máy cắt đá (Stonecutter)".to_string(),
        "grindstone" => "Đá mài (Grindstone)".to_string(),
        "cartography_table" => "Bàn vẽ bản đồ (Cartography Table)".to_string(),
        "smithing_table" => "Bàn rèn (Smithing Table)".to_string(),
        "composter" => "Thùng ủ phân (Composter)".to_string(),
        "cauldron" => "Vạc (Cauldron)".to_string(),
        "decorated_pot" => "Bình trang trí (Decorated Pot)".to_string(),
        "chiseled_bookshelf" => "Kệ sách chạm khắc".to_string(),
        _ => {
            let mut s = clean.replace('_', " ");
            if let Some(r) = s.get_mut(0..1) {
                r.make_ascii_uppercase();
            }
            s
        }
    }
}

pub fn friendly_mob_name(species_name: &str, custom_name: Option<&str>) -> String {
    if let Some(c) = custom_name {
        return c.to_string();
    }
    let clean = species_name.strip_prefix("minecraft:").unwrap_or(species_name);
    match clean {
        "pig" => "Lợn (Pig)".to_string(),
        "cow" => "Bò (Cow)".to_string(),
        "mooshroom" => "Bò nấm (Mooshroom)".to_string(),
        "sheep" => "Cừu (Sheep)".to_string(),
        "chicken" => "Gà (Chicken)".to_string(),
        "wolf" => "Chó sói (Wolf)".to_string(),
        "cat" => "Mèo (Cat)".to_string(),
        "ocelot" => "Mèo rừng (Ocelot)".to_string(),
        "horse" => "Ngựa (Horse)".to_string(),
        "donkey" => "Lừa (Donkey)".to_string(),
        "mule" => "La (Mule)".to_string(),
        "llama" => "Lạc đà không bướu (Llama)".to_string(),
        "fox" => "Cáo (Fox)".to_string(),
        "rabbit" => "Thỏ (Rabbit)".to_string(),
        "bee" => "Ong (Bee)".to_string(),
        "villager" => "Dân làng (Villager)".to_string(),
        "wandering_trader" => "Thương nhân lang thang (Trader)".to_string(),
        "iron_golem" => "Người sắt (Iron Golem)".to_string(),
        "snow_golem" => "Người tuyết (Snow Golem)".to_string(),
        "copper_golem" => "Người đồng (Copper Golem)".to_string(),
        "axolotl" => "Kỳ giông (Axolotl)".to_string(),
        "frog" => "Ếch (Frog)".to_string(),
        "turtle" => "Rùa (Turtle)".to_string(),
        "parrot" => "Vẹt (Parrot)".to_string(),
        "panda" => "Gấu trúc (Panda)".to_string(),
        "polar_bear" => "Gấu bắc cực (Polar Bear)".to_string(),
        "goat" => "Dê (Goat)".to_string(),
        "camel" => "Lạc đà (Camel)".to_string(),
        "armadillo" => "Tatu (Armadillo)".to_string(),
        "sniffer" => "Thú đánh hơi (Sniffer)".to_string(),
        "allay" => "Allay".to_string(),
        "alexsmobs:grizzly_bear" => "Gấu xám (Grizzly Bear)".to_string(),
        "alexsmobs:roadrunner" => "Chim cu chạy (Roadrunner)".to_string(),
        "alexsmobs:crow" => "Quạ (Crow)".to_string(),
        "alexsmobs:rattlesnake" => "Rắn đuôi chuông (Rattlesnake)".to_string(),
        "alexsmobs:fly" => "Ruồi (Fly)".to_string(),
        "alexsmobs:raccoon" => "Gấu mèo (Raccoon)".to_string(),
        "alexsmobs:bald_eagle" => "Đại bàng đầu trắng (Bald Eagle)".to_string(),
        "alexsmobs:jerboa" => "Chuột nhảy (Jerboa)".to_string(),
        "alexsmobs:cockroach" => "Gián (Cockroach)".to_string(),
        "alexsmobs:blue_jay" => "Giẻ cùi lam (Blue Jay)".to_string(),
        "alexsmobs:blobfish" => "Cá giọt nước (Blobfish)".to_string(),
        "alexsmobs:crimson_mosquito" => "Muỗi đỏ thẫm (Crimson Mosquito)".to_string(),
        _ => {
            let short = clean.split_once(':').map_or(clean, |(_, p)| p);
            let mut s = short.replace('_', " ");
            if let Some(r) = s.get_mut(0..1) {
                r.make_ascii_uppercase();
            }
            s
        }
    }
}

/// Checks if a block ID is forbidden in CarryOn (`CarryConfig.Blacklist.forbiddenTiles`).
fn is_block_blacklisted(block_name: &str) -> bool {
    if block_name.starts_with("waystones:") {
        return true;
    }
    let clean = block_name.strip_prefix("minecraft:").unwrap_or(block_name);
    matches!(
        clean,
        "air"
            | "cave_air"
            | "void_air"
            | "bedrock"
            | "barrier"
            | "light"
            | "structure_void"
            | "command_block"
            | "chain_command_block"
            | "repeating_command_block"
            | "structure_block"
            | "jigsaw"
            | "end_portal"
            | "end_portal_frame"
            | "end_gateway"
            | "nether_portal"
            | "piston_head"
            | "moving_piston"
            | "tall_grass"
            | "large_fern"
            | "peony"
            | "rose_bush"
            | "lilac"
            | "sunflower"
            | "big_dripleaf_stem"
            | "lily_pad"
            | "cake"
            | "tall_seagrass"
            | "water"
            | "lava"
            | "fire"
            | "soul_fire"
    ) || clean.ends_with("_bed")
        || clean.ends_with("_door")
        || clean.contains("portal")
}

/// Checks if a species is forbidden in CarryOn (`CarryConfig.Blacklist.forbiddenEntities`).
fn is_entity_blacklisted(species: Species) -> bool {
    matches!(
        species,
        Species::Wither
            | Species::Warden
            | Species::ElderGuardian
            | Species::Ghast
            | Species::Giant
            | Species::Shulker
            | Species::Ravager
    )
}

/// Hostile mobs disallowed in Survival when `pickupHostileMobs = false`.
fn is_hostile_mob_species(species: Species) -> bool {
    matches!(
        species,
        Species::Zombie
            | Species::Husk
            | Species::Drowned
            | Species::ZombieVillager
            | Species::Skeleton
            | Species::Stray
            | Species::Bogged
            | Species::Parched
            | Species::WitherSkeleton
            | Species::Creeper
            | Species::Spider
            | Species::CaveSpider
            | Species::Enderman
            | Species::Endermite
            | Species::Silverfish
            | Species::Slime
            | Species::MagmaCube
            | Species::Witch
            | Species::Phantom
            | Species::Pillager
            | Species::Vindicator
            | Species::Piglin
            | Species::PiglinBrute
            | Species::ZombifiedPiglin
            | Species::Hoglin
            | Species::Zoglin
            | Species::Ghast
            | Species::Blaze
            | Species::Guardian
            | Species::ElderGuardian
            | Species::Shulker
            | Species::Evoker
            | Species::Illusioner
            | Species::Vex
            | Species::Ravager
            | Species::Wither
            | Species::Warden
            | Species::Breeze
            | Species::Creaking
    )
}

/// Whether `name` maps to a CarryOn model override (`CarryConfig.Client.modelOverrides`).
pub fn carry_on_model_override(block_name: &str) -> Option<(bool, &'static str)> {
    let clean = block_name.strip_prefix("minecraft:").unwrap_or(block_name);
    match clean {
        "redstone_wire" => Some((true, "minecraft:redstone")),
        "bamboo_sapling" => Some((false, "minecraft:bamboo")),
        "candle_cake" => Some((false, "minecraft:cake")),
        _ => None,
    }
}

impl Game<'_> {
    fn carry_sync_uuid(&mut self) -> u128 {
        if self.remote.is_some() {
            self.own_uuid()
        } else {
            self.native_acting_id()
        }
    }

    pub(in crate::game) fn sync_carry_on_server(&mut self) {
        if self.remote.is_some() {
            return;
        }
        let uuid = self.carry_sync_uuid();
        let next = CARRYON_SYNC_EPOCH.fetch_add(1, Ordering::AcqRel) + 1;
        self.carry_sync_epoch = next;
        let payload = self.carried_object.as_ref().map(|c| match c {
            CarriedObject::Block {
                state,
                block_name,
                selected_slot,
                pickup_tick,
                ..
            } => SyncedCarryPayload::Block {
                state: *state,
                block_name: block_name.clone(),
                selected_slot: *selected_slot,
                pickup_tick: *pickup_tick,
            },
            CarriedObject::Mob {
                mob,
                name,
                selected_slot,
                pickup_tick,
            } => SyncedCarryPayload::Mob {
                species_id: mob.kind.id.clone(),
                name: name.clone(),
                custom_name: mob.custom_name.clone(),
                age: mob.extra.age,
                variant: mob.extra.variant,
                variant2: mob.extra.variant2,
                variant3: mob.extra.variant3,
                color: mob.extra.color,
                sheared: mob.extra.sheared,
                chested: mob.extra.chested,
                sitting_pose: mob.extra.sitting_pose,
                tame: mob.extra.tame,
                model_scale: mob.extra.model_scale,
                flag: mob.extra.flag,
                flag2: mob.extra.flag2,
                selected_slot: *selected_slot,
                pickup_tick: *pickup_tick,
            },
        });
        if let Ok(mut guard) = CARRYON_SYNC_MAP.lock() {
            let map = guard.get_or_insert_with(HashMap::new);
            map.insert(
                uuid,
                SyncedCarryEntry {
                    epoch: next,
                    payload,
                },
            );
        }
    }

    pub(in crate::game) fn clear_carry_on_session(&mut self) {
        self.carried_object = None;
        self.carry_sync_epoch = 0;
        if let Ok(mut guard) = CARRYON_SYNC_MAP.lock()
            && let Some(map) = guard.as_mut()
        {
            map.clear();
        }
    }

    /// Runs every tick on both client and server (`CarryOnCommon.onCarryTick` + `CarryOnCommonClient.onCarryClientTick`).
    pub(in crate::game) fn tick_carry_on(&mut self) {
        // Pull synced state from integrated server if client is behind.
        if self.remote.is_some() && self.integrated.is_some() {
            let uuid = self.own_uuid();
            let synced = CARRYON_SYNC_MAP.lock().ok().and_then(|guard| {
                guard
                    .as_ref()
                    .and_then(|m| m.get(&uuid))
                    .filter(|e| e.epoch != self.carry_sync_epoch)
                    .cloned()
            });
            if let Some(entry) = synced {
                self.carry_sync_epoch = entry.epoch;
                self.carried_object = entry.payload.and_then(|p| match p {
                    SyncedCarryPayload::Block {
                        state,
                        block_name,
                        selected_slot,
                        pickup_tick,
                    } => Some(CarriedObject::Block {
                        state,
                        block_name,
                        entity: None,
                        selected_slot,
                        pickup_tick,
                    }),
                    SyncedCarryPayload::Mob {
                        species_id,
                        name,
                        custom_name,
                        age,
                        variant,
                        variant2,
                        variant3,
                        color,
                        sheared,
                        chested,
                        sitting_pose,
                        tame,
                        model_scale,
                        flag,
                        flag2,
                        selected_slot,
                        pickup_tick,
                    } => {
                        let mob_type = self.res.mob_types().get(&species_id)?.clone();
                        let mut mob = Mob::new(0, mob_type, Vec3::ZERO, 0.0);
                        mob.custom_name = custom_name;
                        mob.extra.age = age;
                        mob.extra.variant = variant;
                        mob.extra.variant2 = variant2;
                        mob.extra.variant3 = variant3;
                        mob.extra.color = color;
                        mob.extra.sheared = sheared;
                        mob.extra.chested = chested;
                        mob.extra.sitting_pose = sitting_pose;
                        mob.extra.tame = tame;
                        mob.extra.model_scale = model_scale;
                        mob.extra.flag = flag;
                        mob.extra.flag2 = flag2;
                        Some(CarriedObject::Mob {
                            mob: Box::new(mob),
                            name,
                            selected_slot,
                            pickup_tick,
                        })
                    }
                });
            }
        }

        // Enforce locked empty hotbar slot (`InventoryMixin.setSelectedSlot` / `CarryOnCommon.onCarryTick`).
        if let Some(carried) = &self.carried_object {
            let wanted = carried.selected_slot();
            if wanted < 9 && self.selected != wanted {
                self.selected = wanted;
            }
            // Also keep animated carried mob alive for 1st/3rd person subtle breathing.
            if let Some(CarriedObject::Mob { mob, .. }) = &mut self.carried_object {
                mob.age = mob.age.wrapping_add(1);
            }
        }
    }

    /// Whether the block/entity click should be handled under `PickupHandler.canCarryGeneral`.
    fn can_carry_general(&self) -> bool {
        if self.carried_object.is_some() {
            return false;
        }
        if self.spectator() || !self.may_build() {
            return false;
        }
        if self.stack_in(self.selected).is_some() || self.offhand.is_some() {
            return false;
        }
        true
    }

    /// Width of the carried block or mob for 3rd-person arm spread (`CarryRenderHelper.getRenderWidth`).
    pub fn carried_render_width(&self) -> f32 {
        match &self.carried_object {
            Some(CarriedObject::Block { state, .. }) => {
                let shape = &self.res.facts().get(*state).outline;
                if let Some(aabb) = shape.first() {
                    ((aabb[3] - aabb[0]) as f32).clamp(0.4, 1.5)
                } else {
                    1.0
                }
            }
            Some(CarriedObject::Mob { mob, .. }) => {
                (mob.kind.width as f32 * mob.model_scale()).clamp(0.4, 1.5)
            }
            None => 1.0,
        }
    }

    /// Checks whether a block is carryable (`PickupHandler.tryPickUpBlock`).
    pub(in crate::game) fn is_carryable_block_at(&mut self, pos: [i32; 3], state: BlockStateId) -> bool {
        let air = self.air_state();
        if state == air || state.0 == 0 {
            return false;
        }
        let facts = self.res.facts().get(state);
        let block_name = facts.name.to_string();
        let facts_block_entity = facts.block_entity;
        let hardness = facts.hardness;
        if is_block_blacklisted(&block_name) {
            return false;
        }
        // Reject unbreakable blocks in survival (`state.getDestroySpeed == -1`).
        if hardness < 0.0 && !self.creative {
            return false;
        }
        // Reject double blocks (`DoorBlock.HALF`, beds `part`, etc.).
        if let Some(st) = self.pack.assets.registry.state(state)
            && (st.properties.contains_key("half") || st.properties.contains_key("part"))
        {
            return false;
        }
        let key = (pos[0], pos[1], pos[2]);
        let has_be = facts_block_entity
            || self.world.block_entities.contains_key(&key)
            || self.new_block_entity_for_state(state).is_some();
        let clean = block_name.strip_prefix("minecraft:").unwrap_or(&block_name);
        has_be
            || matches!(
                clean,
                "crafting_table"
                    | "anvil"
                    | "chipped_anvil"
                    | "damaged_anvil"
                    | "loom"
                    | "stonecutter"
                    | "grindstone"
                    | "cartography_table"
                    | "smithing_table"
                    | "composter"
                    | "cauldron"
                    | "water_cauldron"
                    | "lava_cauldron"
                    | "powder_snow_cauldron"
                    | "note_block"
                    | "flower_pot"
            )
            || clean.starts_with("potted_")
            || clean.ends_with("_chest")
            || clean.ends_with("shulker_box")
    }

    fn is_within_carry_distance(&self, center: [f64; 3]) -> bool {
        let Some(eye) = self.eye_position() else {
            return true;
        };
        let reach = self.block_reach.max(3.5);
        let dx = center[0] - eye[0];
        let dy = center[1] - eye[1];
        let dz = center[2] - eye[2];
        dx * dx + dy * dy + dz * dz <= (reach + 1.0) * (reach + 1.0)
    }

    fn place_block_sound_name(&self, block_name: &str) -> &'static str {
        let clean = block_name.strip_prefix("minecraft:").unwrap_or(block_name);
        if clean.contains("chest")
            || clean.contains("barrel")
            || clean.contains("table")
            || clean.contains("loom")
            || clean.contains("lectern")
            || clean.contains("composter")
            || clean.contains("beehive")
            || clean.contains("bee_nest")
            || clean.contains("campfire")
            || clean.contains("note_block")
            || clean.contains("bookshelf")
            || clean.contains("jukebox")
        {
            "minecraft:block.wood.place"
        } else if clean.contains("anvil")
            || clean.contains("hopper")
            || clean.contains("cauldron")
            || clean.contains("bell")
            || clean.contains("lantern")
        {
            "minecraft:block.anvil.place"
        } else {
            "minecraft:block.stone.place"
        }
    }

    /// Attempts to pick up the block at `hit.pos` if hands are empty and player is sneaking.
    pub fn try_carry_on_pick_up_block(&mut self, hit: &Hit) -> bool {
        if !self.can_carry_general() {
            return false;
        }
        let pos = hit.pos;
        if !self.is_within_carry_distance([pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5]) {
            return false;
        }
        let raw_state = self.world.block(pos[0], pos[1], pos[2]);
        if !self.is_carryable_block_at(pos, raw_state) {
            return false;
        }
        let block_name = self.res.facts().get(raw_state).name.to_string();
        let state = self
            .with_props(raw_state, &[("waterlogged", "false")])
            .unwrap_or(raw_state);
        let key = (pos[0], pos[1], pos[2]);
        let entity = self.world.block_entities.remove(&key);
        let air = self.air_state();

        if self.remote.is_none() {
            let _ = self.level_set(pos, air);
        } else {
            let _ = self.with_player_block_edit(|g| g.world.set(pos[0], pos[1], pos[2], air).is_ok());
            self.client_block_written(pos, raw_state, air, true);
        }

        let carried = CarriedObject::Block {
            state,
            block_name: block_name.clone(),
            entity,
            selected_slot: self.selected,
            pickup_tick: self.world.game_time,
        };
        let overlay = carried.display_text();
        self.carried_object = Some(carried);

        if self.remote.is_none() {
            self.sync_carry_on_server();
        }
        if self.window.is_some() {
            self.send_overlay_message(overlay);
            self.audio.play(
                "minecraft:entity.item.pickup",
                Some([pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5]),
                0.8,
                0.7,
            );
            self.swing_arm();
        }
        true
    }

    /// Checks if mob `idx` can be picked up by the acting player (`PickupHandler.tryPickupEntity`).
    pub(in crate::game) fn can_carry_mob(&mut self, mob: &Mob) -> bool {
        if mob.removed || mob.hurt_time > 0 {
            return false;
        }
        let species = mob.species();
        if is_entity_blacklisted(species) {
            return false;
        }
        if !self.is_within_carry_distance([mob.position.x, mob.position.y + 0.5, mob.position.z]) {
            return false;
        }
        // Tamed mob owner check (`TamableAnimal.getOwnerReference`).
        if let Some(owner) = mob.extra.owner {
            let actor = self.carry_sync_uuid();
            let owner_u128 = horizon_client::lan::playerdata::ints_uuid(owner);
            if owner_u128 != 0 && owner_u128 != actor {
                return false;
            }
        }
        if !self.creative {
            if is_hostile_mob_species(species) {
                return false;
            }
            let scale = mob.model_scale();
            let w = (mob.kind.width as f32 * scale).max(0.1);
            let h = (mob.kind.height as f32 * scale).max(0.1);
            if !mob.is_baby() && (w > 1.5 || h > 2.5) {
                return false;
            }
        }
        true
    }

    /// Attempts to pick up the mob by id if hands are empty and player is sneaking.
    pub fn try_carry_on_pick_up_mob(&mut self, mob_id: u32) -> bool {
        if !self.can_carry_general() {
            return false;
        }
        let Some(idx) = self.mobs.iter().position(|m| m.id == mob_id && !m.removed) else {
            return false;
        };
        let mob_clone = self.mobs[idx].clone();
        if !self.can_carry_mob(&mob_clone) {
            return false;
        }

        let species_id = mob_clone.kind.id.clone();
        let name = friendly_mob_name(&species_id, mob_clone.custom_name.as_deref());
        let pos = mob_clone.position;

        let mut stored = mob_clone;
        stored.removed = false;
        stored.hurt_time = 0;
        stored.velocity = Vec3::ZERO;
        stored.extra.leash = None;
        stored.extra.leash_pending = None;
        stored.extra.mount = None;
        stored.extra.passenger = false;

        // Eject any passengers on that mob in world.
        for other in &mut self.mobs {
            if other.extra.mount == Some(mob_id) {
                other.extra.mount = None;
                other.extra.passenger = false;
            }
        }
        self.mobs[idx].removed = true;
        if self.remote.is_none() {
            self.native_entity_left(mob_id);
        }

        let carried = CarriedObject::Mob {
            mob: Box::new(stored),
            name,
            selected_slot: self.selected,
            pickup_tick: self.world.game_time,
        };
        let overlay = carried.display_text();
        self.carried_object = Some(carried);

        if self.remote.is_none() {
            self.sync_carry_on_server();
        }
        if self.window.is_some() {
            self.send_overlay_message(overlay);
            self.audio
                .play("minecraft:entity.item.pickup", Some([pos.x, pos.y, pos.z]), 1.0, 1.0);
            self.swing_arm();
        }
        true
    }

    fn player_overlaps_block(&self, pos: [i32; 3]) -> bool {
        let Some(p) = &self.player else {
            return false;
        };
        let box_block = Aabb::new(
            Vec3::new(pos[0] as f64, pos[1] as f64, pos[2] as f64),
            Vec3::new(pos[0] as f64 + 1.0, pos[1] as f64 + 1.0, pos[2] as f64 + 1.0),
        );
        p.bounds().intersects(box_block)
    }

    /// Computes updated placement state (`PlacementHandler.getPlacementState`) preserving container properties.
    fn compute_carry_placement_state(
        &self,
        carried_state: BlockStateId,
        block_name: &str,
        pos: [i32; 3],
        face: [i32; 3],
    ) -> BlockStateId {
        let mut props_to_apply: Vec<(&str, String)> = Vec::new();
        let facing = Self::waystone_placement_facing(self.yaw);
        if let Some(st) = self.pack.assets.registry.state(carried_state) {
            if let Some(cur_facing) = st.properties.get("facing") {
                // Chests/furnaces/lecterns/anvils/beehives always face horizontally;
                // hoppers/dispensers/droppers/barrels can face vertically too if clicked top/bottom.
                let clean = block_name.strip_prefix("minecraft:").unwrap_or(block_name);
                let vertical_allowed = matches!(
                    clean,
                    "dispenser" | "dropper" | "barrel" | "observer" | "piston" | "sticky_piston"
                );
                let new_facing = if clean == "hopper" {
                    match face {
                        [0, -1, 0] => "down",
                        [0, 1, 0] => "down",
                        [0, 0, 1] => "north",
                        [0, 0, -1] => "south",
                        [1, 0, 0] => "west",
                        [-1, 0, 0] => "east",
                        _ => "down",
                    }
                } else if vertical_allowed && face == [0, 1, 0] {
                    "up"
                } else if vertical_allowed && face == [0, -1, 0] {
                    "down"
                } else {
                    facing
                };
                if cur_facing != new_facing {
                    props_to_apply.push(("facing", new_facing.to_owned()));
                }
            }
            if st.properties.contains_key("axis") {
                let axis = if face[1] != 0 {
                    "y"
                } else if face[0] != 0 {
                    "x"
                } else {
                    "z"
                };
                props_to_apply.push(("axis", axis.to_owned()));
            }
            if st.properties.contains_key("type")
                && (block_name.ends_with("chest") || block_name.ends_with("_chest"))
            {
                props_to_apply.push(("type", "single".to_owned()));
            }
            if st.properties.contains_key("waterlogged") {
                let cur = self.world.block(pos[0], pos[1], pos[2]);
                let cur_name = &*self.res.facts().get(cur).name;
                let water = if cur_name == "minecraft:water" { "true" } else { "false" };
                props_to_apply.push(("waterlogged", water.to_owned()));
            }
        }
        if props_to_apply.is_empty() {
            return carried_state;
        }
        let pairs: Vec<(&str, &str)> = props_to_apply
            .iter()
            .map(|(k, v)| (*k, v.as_str()))
            .collect();
        self.with_props(carried_state, &pairs)
            .unwrap_or(carried_state)
    }

    fn resolve_place_target(&self, clicked: [i32; 3], beside: [i32; 3]) -> [i32; 3] {
        let cur = self.world.block(clicked[0], clicked[1], clicked[2]);
        let facts = self.res.facts();
        if facts.is_air(cur) || facts.get(cur).replaceable {
            clicked
        } else {
            beside
        }
    }

    /// Attempts to stack a carried Mob onto `target_mob_id` (`PlacementHandler.tryStackEntity`).
    pub fn try_carry_on_stack_mob(&mut self, target_mob_id: u32) -> bool {
        let Some(carried) = &self.carried_object else {
            return false;
        };
        if !matches!(carried, CarriedObject::Mob { .. }) {
            return false;
        }
        if carried.pickup_tick() == self.world.game_time {
            return false;
        }
        let Some(target_idx) = self.mobs.iter().position(|m| m.id == target_mob_id && !m.removed) else {
            return false;
        };
        let target_species = self.mobs[target_idx].species();
        if target_species == Species::Horse {
            return false;
        }
        // Walk up passenger chain to top entity (`getTopPassenger`, `getPassengerCount`).
        let mut root_id = target_mob_id;
        while let Some(m) = self.mobs.iter().find(|m| m.id == root_id) {
            if let Some(mount) = m.extra.mount {
                root_id = mount;
            } else {
                break;
            }
        }
        let mut top_id = root_id;
        let mut count = 0usize;
        while count < 10 {
            if let Some(child) = self.mobs.iter().find(|m| m.extra.mount == Some(top_id) && !m.removed) {
                top_id = child.id;
                count += 1;
            } else {
                break;
            }
        }
        if count >= 9 {
            if self.window.is_some() {
                self.audio.play("minecraft:block.lava.pop", None, 0.5, 0.5);
            }
            return true;
        }
        let Some(top_mob) = self.mobs.iter().find(|m| m.id == top_id).cloned() else {
            return false;
        };
        let carried_area = match carried {
            CarriedObject::Mob { mob, .. } => mob.kind.width * mob.kind.height,
            _ => 0.0,
        };
        let top_area = top_mob.kind.width * top_mob.kind.height;
        if !self.creative && carried_area > top_area * 1.15 {
            if self.window.is_some() {
                self.audio.play("minecraft:block.lava.pop", None, 0.5, 0.5);
            }
            return true;
        }

        let Some(CarriedObject::Mob { mut mob, name, .. }) = self.carried_object.take() else {
            return false;
        };
        if self.remote.is_none() {
            self.next_entity += 1;
            mob.id = self.next_entity;
            mob.removed = false;
            mob.position = top_mob.position;
            mob.previous = top_mob.position;
            mob.velocity = Vec3::ZERO;
            mob.extra.mount = Some(top_id);
            mob.extra.passenger = true;
            self.mobs.push(*mob);
            self.sync_carry_on_server();
        } else {
            self.swing_arm();
        }
        if self.window.is_some() {
            self.audio.play(
                "minecraft:entity.horse.saddle",
                Some([top_mob.position.x, top_mob.position.y, top_mob.position.z]),
                0.5,
                1.5,
            );
            self.send_overlay_message(Text::literal(format!("🐾 Đã xếp chồng: {name}")));
        }
        true
    }

    /// Places the carried object on the clicked block face (`PlacementHandler.tryPlaceBlock` / `tryPlaceEntity`).
    pub fn try_carry_on_place(&mut self, hit: &Hit) -> bool {
        let Some(carried) = self.carried_object.as_ref() else {
            return false;
        };
        if carried.pickup_tick() == self.world.game_time {
            return true;
        }
        let target_pos = self.resolve_place_target(hit.pos, hit.beside());
        self.try_carry_on_place_internal(target_pos, hit.face)
    }

    fn try_carry_on_place_internal(&mut self, actual_pos: [i32; 3], face: [i32; 3]) -> bool {
        let Some(carried) = self.carried_object.as_ref() else {
            return false;
        };
        if !self.world.shape.contains_y(actual_pos[1]) {
            if self.window.is_some() {
                self.audio.play("minecraft:block.lava.pop", None, 0.5, 0.5);
            }
            return true;
        }
        let cur = self.world.block(actual_pos[0], actual_pos[1], actual_pos[2]);
        let facts = self.res.facts();
        if !(facts.is_air(cur) || facts.get(cur).replaceable) {
            if self.window.is_some() {
                self.audio.play("minecraft:block.lava.pop", None, 0.5, 0.5);
            }
            return true;
        }

        match carried {
            CarriedObject::Block { state, block_name, .. } => {
                let state = *state;
                let block_name = block_name.clone();
                let final_state = self.compute_carry_placement_state(state, &block_name, actual_pos, face);
                let has_collision = self.res.facts().get(final_state).full_collision
                    || !self.res.facts().get(final_state).outline.is_empty();
                if has_collision && self.player_overlaps_block(actual_pos) {
                    if self.window.is_some() {
                        self.audio.play("minecraft:block.lava.pop", None, 0.5, 0.5);
                    }
                    return true;
                }
                if self.remote.is_none() {
                    let bpos = BlockPos::new(actual_pos[0], actual_pos[1], actual_pos[2]);
                    let can_survive = self.with_level(|b, level, ticks| {
                        b.can_survive(level, ticks, bpos, final_state)
                    });
                    if !can_survive {
                        return true;
                    }
                }

                let Some(CarriedObject::Block { entity, .. }) = self.carried_object.take() else {
                    return false;
                };
                if self.remote.is_none() {
                    let _ = self.level_set(actual_pos, final_state);
                    if let Some(be) = entity {
                        let key = (actual_pos[0], actual_pos[1], actual_pos[2]);
                        self.world.block_entities.insert(key, be);
                    }
                    self.sync_carry_on_server();
                } else {
                    let _ = self.with_player_block_edit(|g| {
                        g.world
                            .set(actual_pos[0], actual_pos[1], actual_pos[2], final_state)
                            .is_ok()
                    });
                    self.client_block_written(actual_pos, cur, final_state, true);
                    self.swing_arm();
                }
                if self.window.is_some() {
                    let sound = self.place_block_sound_name(&block_name);
                    self.audio.play(
                        sound,
                        Some([
                            actual_pos[0] as f64 + 0.5,
                            actual_pos[1] as f64 + 0.5,
                            actual_pos[2] as f64 + 0.5,
                        ]),
                        1.0,
                        0.7,
                    );
                    let friendly = friendly_block_name(&block_name);
                    self.send_overlay_message(Text::literal(format!("📦 Đã đặt: {friendly}")));
                }
                true
            }
            CarriedObject::Mob { .. } => {
                let Some(CarriedObject::Mob { mut mob, name, .. }) = self.carried_object.take() else {
                    return false;
                };
                let at = Vec3::new(
                    actual_pos[0] as f64 + 0.5,
                    actual_pos[1] as f64,
                    actual_pos[2] as f64 + 0.5,
                );
                if self.remote.is_none() {
                    self.next_entity += 1;
                    mob.id = self.next_entity;
                    mob.removed = false;
                    mob.hurt_time = 0;
                    mob.position = at;
                    mob.previous = at;
                    mob.velocity = Vec3::ZERO;
                    mob.yaw = self.yaw;
                    mob.head_yaw = self.yaw;
                    mob.body_yaw = self.yaw;
                    self.mobs.push(*mob);
                    self.sync_carry_on_server();
                } else {
                    self.swing_arm();
                }
                if self.window.is_some() {
                    self.audio
                        .play("minecraft:entity.item.pickup", Some([at.x, at.y, at.z]), 1.0, 0.8);
                    self.send_overlay_message(Text::literal(format!("🐾 Đã thả: {name}")));
                }
                true
            }
        }
    }

    /// Places carried block/mob safely at death location if `!keepInventory` (`PlacementHandler.placeCarriedOnDeath`).
    pub(in crate::game) fn place_carried_on_death(&mut self, death_at: [f64; 3]) {
        if self.carried_object.is_none() || self.remote.is_some() {
            return;
        }
        let base = [
            death_at[0].floor() as i32,
            death_at[1].floor() as i32,
            death_at[2].floor() as i32,
        ];
        let mut chosen = base;
        let facts = self.res.facts();
        'search: for dy in -2..=3 {
            for r in 0..=4 {
                for dx in -r..=r {
                    for dz in -r..=r {
                        let p = [base[0] + dx, base[1] + dy, base[2] + dz];
                        if !self.world.shape.contains_y(p[1]) {
                            continue;
                        }
                        let st = self.world.block(p[0], p[1], p[2]);
                        if facts.is_air(st) || facts.get(st).replaceable {
                            chosen = p;
                            break 'search;
                        }
                    }
                }
            }
        }
        let _ = self.try_carry_on_place_internal(chosen, [0, 1, 0]);
        self.carried_object = None;
        self.sync_carry_on_server();
    }
}
