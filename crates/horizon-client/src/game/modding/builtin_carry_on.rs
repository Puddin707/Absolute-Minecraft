//! Native in-engine implementation of "Carry On" mechanics for Absolute Minecraft.
//! Allows players to pick up tile entities (chests, furnaces, barrels, spawners, etc.)
//! and small/medium mobs using empty hands with Shift + Right-Click, and place them down
//! with complete state (inventory, NBT) preserved.

use crate::game::{BlockEntity, BlockStateId, Game, Hit};
use horizon_client::mobs::Mob;
use horizon_client::text::Text;
use horizon_core::geometry::Vec3;

#[derive(Clone, Debug)]
pub enum CarriedObject {
    Block {
        state: BlockStateId,
        block_name: String,
        entity: Option<BlockEntity>,
    },
    Mob {
        mob: Mob,
        name: String,
    },
}

impl CarriedObject {
    pub fn visual_item(&self) -> String {
        match self {
            CarriedObject::Block { block_name, .. } => block_name.clone(),
            CarriedObject::Mob { mob, .. } => {
                let id = horizon_client::mobs::species::vanilla_id(mob.species());
                format!("{id}_spawn_egg")
            }
        }
    }
}

pub fn friendly_block_name(name: &str) -> String {
    let clean = name.strip_prefix("minecraft:").unwrap_or(name);
    match clean {
        "chest" => "Rương (Chest)".to_string(),
        "trapped_chest" => "Rương bẫy (Trapped Chest)".to_string(),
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
        "sheep" => "Cừu (Sheep)".to_string(),
        "chicken" => "Gà (Chicken)".to_string(),
        "wolf" => "Chó sói (Wolf)".to_string(),
        "cat" => "Mèo (Cat)".to_string(),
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
        "axolotl" => "Kỳ giông (Axolotl)".to_string(),
        "frog" => "Ếch (Frog)".to_string(),
        "turtle" => "Rùa (Turtle)".to_string(),
        "parrot" => "Vẹt (Parrot)".to_string(),
        "panda" => "Gấu trúc (Panda)".to_string(),
        "polar_bear" => "Gấu bắc cực (Polar Bear)".to_string(),
        _ => {
            let mut s = clean.replace('_', " ");
            if let Some(r) = s.get_mut(0..1) {
                r.make_ascii_uppercase();
            }
            s
        }
    }
}

impl Game<'_> {
    /// Attempts to pick up the block at `hit.pos` if hands are empty and player is sneaking.
    pub fn try_carry_on_pick_up_block(&mut self, hit: &Hit) -> bool {
        if self.carried_object.is_some() {
            return false;
        }
        let pos = hit.pos;
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let air = self.air_state();
        if state == air || state.0 == 0 {
            return false;
        }

        let block_name = self.res.facts().get(state).name.to_string();
        let key = (pos[0], pos[1], pos[2]);
        let has_be = self.world.block_entities.get(&key).is_some();

        // Disallowed blocks
        if block_name.contains("bedrock")
            || block_name.contains("portal")
            || block_name.contains("gateway")
            || block_name.contains("water")
            || block_name.contains("lava")
            || block_name.contains("fire")
        {
            return false;
        }

        // Allow any block with block entity (containers, machines, etc.) or utility blocks
        let carryable = has_be
            || block_name.contains("chest")
            || block_name.contains("furnace")
            || block_name.contains("barrel")
            || block_name.contains("hopper")
            || block_name.contains("shulker")
            || block_name.contains("table")
            || block_name.contains("anvil")
            || block_name.contains("loom")
            || block_name.contains("stonecutter")
            || block_name.contains("grindstone")
            || block_name.contains("spawner")
            || block_name.contains("cauldron")
            || block_name.contains("composter")
            || block_name.contains("campfire")
            || block_name.contains("bell")
            || block_name.contains("log")
            || block_name.contains("wood");

        if !carryable {
            return false;
        }

        // Extract BlockEntity if present (keeps full inventory, cook time, custom name, etc.)
        let entity = self.world.block_entities.remove(&key);

        // Set the world block to air
        let _ = self.level_set(pos, air);

        let friendly = friendly_block_name(&block_name);
        self.send_overlay_message(Text::literal(format!("📦 Đang bê: {friendly}")));
        self.audio.play("minecraft:entity.item.pickup", Some([pos[0] as f64, pos[1] as f64, pos[2] as f64]), 1.0, 1.0);
        self.swing_arm();

        self.carried_object = Some(CarriedObject::Block {
            state,
            block_name,
            entity,
        });

        true
    }

    /// Attempts to pick up the mob by id if hands are empty and player is sneaking.
    pub fn try_carry_on_pick_up_mob(&mut self, mob_id: u32) -> bool {
        if self.carried_object.is_some() {
            return false;
        }
        let Some(idx) = self.mobs.iter().position(|m| m.id == mob_id && !m.removed) else {
            return false;
        };

        let mob = &self.mobs[idx];
        let species = mob.species();
        use horizon_client::mobs::Species;
        // Blacklist bosses and giant entities
        if matches!(
            species,
            Species::Giant
                | Species::Wither
                | Species::Warden
                | Species::ElderGuardian
                | Species::Ghast
                | Species::Ravager
        ) {
            return false;
        }

        let species_id = horizon_client::mobs::species::vanilla_id(species);
        let name = friendly_mob_name(species_id, mob.custom_name.as_deref());
        let pos = mob.position;

        let mut cloned = mob.clone();
        cloned.removed = false;

        // Mark mob removed in level
        self.mobs[idx].removed = true;
        self.native_entity_left(mob_id);

        self.send_overlay_message(Text::literal(format!("🐾 Đang bế: {name}")));
        self.audio.play("minecraft:entity.item.pickup", Some([pos.x, pos.y, pos.z]), 1.0, 1.0);
        self.swing_arm();

        self.carried_object = Some(CarriedObject::Mob {
            mob: cloned,
            name,
        });

        true
    }

    /// Places the carried block or releases the carried mob onto a target position.
    pub fn try_carry_on_place_at(&mut self, target_pos: [i32; 3]) -> bool {
        let Some(carried) = self.carried_object.take() else {
            return false;
        };

        let air = self.air_state();
        let current = self.world.block(target_pos[0], target_pos[1], target_pos[2]);
        // If target position is occupied, check one block above
        let actual_pos = if current == air || current.0 == 0 {
            target_pos
        } else {
            [target_pos[0], target_pos[1] + 1, target_pos[2]]
        };

        match carried {
            CarriedObject::Block { state, block_name, entity } => {
                // Place block
                let _ = self.level_set(actual_pos, state);

                // Restore BlockEntity if any
                if let Some(be) = entity {
                    let key = (actual_pos[0], actual_pos[1], actual_pos[2]);
                    self.world.block_entities.insert(key, be);
                }

                let friendly = friendly_block_name(&block_name);
                self.send_overlay_message(Text::literal(format!("📦 Đã đặt: {friendly}")));
                self.audio.play("minecraft:block.stone.place", Some([actual_pos[0] as f64, actual_pos[1] as f64, actual_pos[2] as f64]), 1.0, 1.0);
                self.swing_arm();
                true
            }
            CarriedObject::Mob { mut mob, name } => {
                self.next_entity += 1;
                mob.id = self.next_entity;
                mob.removed = false;
                mob.position = Vec3::new(
                    actual_pos[0] as f64 + 0.5,
                    actual_pos[1] as f64,
                    actual_pos[2] as f64 + 0.5,
                );
                mob.previous = mob.position;
                mob.velocity = Vec3::ZERO;

                let at = mob.position;
                self.mobs.push(mob);

                self.send_overlay_message(Text::literal(format!("🐾 Đã thả: {name}")));
                self.audio.play("minecraft:entity.item.pickup", Some([at.x, at.y, at.z]), 1.0, 0.8);
                self.swing_arm();
                true
            }
        }
    }

    /// Places the carried object on the block face clicked.
    pub fn try_carry_on_place(&mut self, hit: &Hit) -> bool {
        self.try_carry_on_place_at(hit.beside())
    }
}
