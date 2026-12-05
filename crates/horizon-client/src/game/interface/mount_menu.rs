//! The horse inventory (`HorseInventoryMenu`, `HorseInventoryScreen`): the
//! saddle and body armour slots (a llama's carpet, a nautilus's armour), the
//! chest of donkeys, mules and llamas and the mount drawn following the
//! cursor. A nautilus has the same two slots and no chest
//! (`NautilusInventoryMenu`). It opens with E while riding a tamed mount or
//! with shift + use on a tamed one. On a
//! server the screen shows the server's menu (`ClientboundMountScreenOpenPacket`)
//! and its clicks go out as container clicks; a server's players get theirs
//! from game/network/lan_mount_menu.rs.
use super::{Game, Screen};
use horizon_client::{
    hud::{HudBatch, rgba},
    items::ItemStack,
    mobs::{Mob, Species, equine, llama, nautilus},
};

/// Menu slot ids: the saddle, the body armour and the chest from 710.
pub(super) const SADDLE: usize = 700;
pub(super) const ARMOR: usize = 701;
pub(super) const CHEST: usize = 710;
/// `AbstractChestedHorse.INV_CHEST_COUNT` and `getInventoryColumns`.
const CHEST_SIZE: usize = 15;
const COLUMNS: usize = 5;

/// `AbstractHorse.getInventoryColumns`: five for a donkey's or mule's chest,
/// a llama's strength for its chest, three (8 visible storage slots) for Coralosaur, else none.
pub(super) fn mount_columns(m: &Mob) -> usize {
    if m.kind.id == "ec_ad:coralosaur" {
        return 3;
    }
    if m.kind.id.starts_with("ec_ad:") {
        return 0;
    }
    let species = m.species();
    if llama::is_llama(species) {
        llama::inventory_columns(m).clamp(0, 5) as usize
    } else if m.extra.chested && matches!(species, Species::Donkey | Species::Mule) {
        COLUMNS
    } else {
        0
    }
}
fn ec_ad_mount_layout(mob_kind: &str) -> u8 {
    match mob_kind {
        "ec_ad:therimoss" => 2,
        "ec_ad:coralosaur" => 3,
        id if id.starts_with("ec_ad:") => 1,
        _ => 0,
    }
}
fn blit_subregion(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    name: &str,
    [x, y, w, h]: [f32; 4],
    [u, v, tw, th]: [f32; 4],
) {
    if let Some(mut r) = atlas.sprites.get(name).copied() {
        let du = r.u1 - r.u0;
        let dv = r.v1 - r.v0;
        let u0 = r.u0 + du * u / tw;
        let v0 = r.v0 + dv * v / th;
        r.u1 = u0 + du * w / tw;
        r.v1 = v0 + dv * h / th;
        r.u0 = u0;
        r.v0 = v0;
        batch.rect_uv(x, y, w, h, r, u32::MAX);
    }
}
/// Whether the mount has a horse inventory (`AbstractHorse`, `AbstractNautilus`).
pub(super) fn has_mount_menu(species: Species) -> bool {
    equine::is_equine(species) || llama::is_llama(species) || nautilus::is_nautilus(species)
}
pub(super) fn has_mount_menu_mob(m: &Mob) -> bool {
    has_mount_menu(m.species())
        || matches!(
            m.kind.id.as_str(),
            "ec_ad:therimoss"
                | "ec_ad:coralosaur"
                | "ec_ad:lushsaur"
                | "ec_ad:obsidiceratops"
                | "ec_ad:chorusoatl"
        )
}
/// The saddle slot is active (`canUseSlot(SADDLE)` and `CAN_EQUIP_SADDLE`):
/// not on llamas.
fn shows_saddle(species: Species) -> bool {
    !llama::is_llama(species)
}
/// The body slot is active: horse armour, a llama's carpet, nautilus armour, or Therimoss claws.
fn shows_body(species: Species) -> bool {
    can_wear_horse_armor(species) || llama::is_llama(species) || nautilus::is_nautilus(species)
}
fn shows_body_mob(m: &Mob) -> bool {
    shows_body(m.species()) || m.kind.id == "ec_ad:therimoss"
}
fn open_chest_slots(open: &Open) -> usize {
    if open.mob_kind == "ec_ad:coralosaur" {
        (open.columns * 3).min(8)
    } else {
        open.columns * 3
    }
}

/// The open mount menu: copies of the mount's slots, written back on every change.
#[derive(Default)]
pub(super) struct MountMenu {
    open: Option<Open>,
}
impl MountMenu {
    /// The mount whose menu is open.
    pub(super) fn opened_mob(&self) -> Option<u32> {
        self.open.as_ref().map(|o| o.mob)
    }
}
struct Open {
    mob: u32,
    mob_kind: String,
    species: Species,
    is_therimoss: bool,
    columns: usize,
    saddle: Option<ItemStack>,
    armor: Option<ItemStack>,
    items: Vec<Option<ItemStack>>,
    /// `shouldRenderSaddleSlot` / `shouldRenderArmorSlot`.
    show_saddle: bool,
    show_armor: bool,
}

/// `EntityTypeTags.CAN_WEAR_HORSE_ARMOR`.
pub(super) fn can_wear_horse_armor(species: Species) -> bool {
    matches!(species, Species::Horse | Species::ZombieHorse)
}
/// Whether `item` fits the body slot of the species (`isEquippableInSlot`).
fn body_armor_fits(species: Species, item: &str) -> bool {
    if llama::is_llama(species) {
        return item.ends_with("_carpet");
    }
    // EntityTypeTags.CAN_WEAR_NAUTILUS_ARMOR: the nautilus armours.
    if nautilus::is_nautilus(species) {
        return item.ends_with("_nautilus_armor");
    }
    can_wear_horse_armor(species) && item.ends_with("_horse_armor")
}

impl Game<'_> {
    /// Whether the mount menu is the open screen.
    pub(super) fn mount_active(&self) -> bool {
        self.screen == Screen::Inventory && self.mount_menu.open.is_some()
    }
    /// Whether the open mount menu uses Archie's Dinosaurs' 176×188 GUI layout.
    pub(super) fn mount_is_ec_ad(&self) -> bool {
        self.mount_active()
            && self
                .mount_menu
                .open
                .as_ref()
                .is_some_and(|o| ec_ad_mount_layout(&o.mob_kind) != 0)
    }
    fn mount_mob_index(&self, id: u32) -> Option<usize> {
        self.mobs.iter().position(|m| m.id == id)
    }
    /// `AbstractHorse.openCustomInventoryScreen` for a tamed adult mount.
    pub(super) fn open_mount_menu(&mut self, index: usize) {
        let m = &self.mobs[index];
        let species = m.species();
        let is_therimoss = m.kind.id == "ec_ad:therimoss";
        if !has_mount_menu_mob(m) {
            return;
        }
        let mut items = m.extra.items.clone();
        items.resize(CHEST_SIZE, None);
        let show_armor = shows_body(species) || is_therimoss;
        self.mount_menu.open = Some(Open {
            mob: m.id,
            mob_kind: m.kind.id.clone(),
            species,
            is_therimoss,
            columns: mount_columns(m),
            saddle: m.saddle_item(),
            armor: show_armor
                .then(|| m.equipment_stacks()[6].clone())
                .flatten(),
            items,
            show_saddle: shows_saddle(species) || is_therimoss,
            show_armor,
        });
        self.show_mount_menu();
    }
    /// `ClientPacketListener.handleMountScreenOpen`: a server's horse
    /// inventory over mount `entity`, its slots to come in the menu's content.
    pub(super) fn open_remote_mount_menu(&mut self, entity: u32, columns: usize) -> bool {
        let Some((mob_kind, species, is_therimoss)) = self
            .mobs
            .iter()
            .find(|m| m.id == entity)
            .filter(|m| has_mount_menu_mob(m))
            .map(|m| {
                (
                    m.kind.id.clone(),
                    m.species(),
                    m.kind.id == "ec_ad:therimoss",
                )
            })
        else {
            return false;
        };
        self.mount_menu.open = Some(Open {
            mob: entity,
            mob_kind,
            species,
            is_therimoss,
            columns: columns.min(COLUMNS),
            saddle: None,
            armor: None,
            items: vec![None; CHEST_SIZE],
            show_saddle: shows_saddle(species) || is_therimoss,
            show_armor: shows_body(species) || is_therimoss,
        });
        self.show_mount_menu();
        true
    }
    fn show_mount_menu(&mut self) {
        if self.remote.is_none() && self.lan_acting.is_none() {
            self.carried = None;
        }
        self.station = None;
        self.container = None;
        self.craft_size = 2;
        self.set_screen(Screen::Inventory);
        self.capture(false);
    }
    /// E while riding a tamed mount opens its inventory instead of the player's.
    pub(super) fn open_ridden_mount_menu(&mut self) -> bool {
        let Some(id) = self.riding else {
            return false;
        };
        let Some(index) = self.mount_mob_index(id) else {
            return false;
        };
        let m = &self.mobs[index];
        if !has_mount_menu_mob(m) || !m.extra.tame || !m.alive() {
            return false;
        }
        self.open_mount_menu(index);
        true
    }
    /// Riding a mount that has a horse inventory (`HasCustomInventoryScreen`).
    pub(super) fn riding_mount_with_menu(&self) -> bool {
        self.riding
            .and_then(|id| self.mount_mob_index(id))
            .is_some_and(|i| has_mount_menu_mob(&self.mobs[i]))
    }
    /// A server closed its window: the screen's copy goes.
    pub(super) fn mount_menu_reset(&mut self) {
        self.mount_menu.open = None;
    }
    /// The entity type of the open mount menu's mount (`minecraft:horse`).
    pub(super) fn mount_menu_entity(&self) -> Option<String> {
        let open = self.mount_menu.open.as_ref()?;
        let m = self.mobs.iter().find(|m| m.id == open.mob)?;
        Some(m.kind.id.to_string())
    }
    /// The chest columns of the open mount menu (the server's window's).
    pub(super) fn mount_menu_columns(&self) -> Option<usize> {
        self.mount_menu.open.as_ref().map(|o| o.columns)
    }
    /// The menu ends when the mount dies or its box leaves the entity
    /// interaction range plus 4 of the player's eyes
    /// (`AbstractMountInventoryMenu.stillValid` with
    /// `Player.isWithinEntityInteractionRange(mount, 4.0)`: 7 blocks away, 9
    /// in creative).
    pub(super) fn tick_mount_menu(&mut self) {
        // A server's menu ends when the server closes it.
        if self.remote.is_some() {
            return;
        }
        let Some(open) = self.mount_menu.open.as_ref() else {
            return;
        };
        let mob = open.mob;
        let mount = self
            .mount_mob_index(mob)
            .map(|i| (self.mobs[i].alive(), self.mobs[i].bounds()));
        let valid = match mount {
            Some((true, bounds)) => self.within_entity_interaction_range(&bounds, 4.0),
            _ => false,
        };
        if !valid {
            self.close_container();
            self.set_screen(Screen::Playing);
            self.capture(true);
        }
    }
    /// Closing the screen keeps what is in the slots on the mount.
    pub(super) fn mount_closed(&mut self) {
        self.mount_sync();
        self.mount_menu.open = None;
    }
    /// Writes the menu slots to the mount, with the equip sounds. A
    /// server's menu is the server's to write.
    fn mount_sync(&mut self) {
        if self.remote.is_some() {
            return;
        }
        let Some(open) = self.mount_menu.open.as_ref() else {
            return;
        };
        let Some(index) = self.mount_mob_index(open.mob) else {
            return;
        };
        let (saddle, armor) = (open.saddle.clone(), open.armor.clone());
        let body = open.show_armor.then_some(armor);
        let items = open.items.clone();
        self.mount_store(index, saddle, body, items);
    }
    /// The slots of mount `index` as its menu shows them: the saddle, the
    /// body item (None when the slot isn't active), the chest.
    pub(super) fn mount_contents(
        &self,
        index: usize,
    ) -> (
        Option<ItemStack>,
        Option<Option<ItemStack>>,
        Vec<Option<ItemStack>>,
    ) {
        let m = &self.mobs[index];
        let body = shows_body_mob(m).then(|| m.equipment_stacks()[6].clone());
        let mut items = m.extra.items.clone();
        items.resize(mount_columns(m) * 3, None);
        (m.saddle_item(), body, items)
    }
    /// The menu's slots back on mount `index` (`body` None: not its slot),
    /// with the equip sound of what was put on (`Equippable.equipSound`).
    pub(super) fn mount_store(
        &mut self,
        index: usize,
        saddle: Option<ItemStack>,
        body: Option<Option<ItemStack>>,
        items: Vec<Option<ItemStack>>,
    ) {
        let m = &self.mobs[index];
        let at = m.center();
        let saddle_put_on = saddle.is_some() && !m.extra.saddled();
        let put_on = if saddle_put_on {
            saddle.as_ref()
        } else {
            body.as_ref()
                .and_then(Option::as_ref)
                .filter(|_| m.extra.body_id().is_none())
        };
        let sound = if saddle_put_on && nautilus::is_nautilus(m.species()) {
            // AbstractNautilus.getEquipSound: its own saddle sounds.
            Some(format!("minecraft:{}", nautilus::saddle_sound(m)))
        } else {
            put_on.map(|s| {
                horizon_client::item_sync::equip_sound(s, self.res.items())
                    .unwrap_or_else(|| "minecraft:item.armor.equip_generic".into())
            })
        };
        let slot = if saddle_put_on { "saddle" } else { "body" };
        let sound = match (sound, put_on) {
            (Some(sound), Some(stack)) => self.mod_equip_sound(stack, slot, Some(sound)),
            (sound, _) => sound,
        };
        let m = &mut self.mobs[index];
        let id = m.id;
        let pos = m.position;
        let saddle_off = m.extra.saddled() && saddle.is_none();
        let body_off = body
            .as_ref()
            .is_some_and(|b| b.is_none() && m.extra.body_id().is_some());
        let body_on = body
            .as_ref()
            .is_some_and(|b| b.is_some() && m.extra.body_id().is_none());
        m.set_saddle(saddle);
        if let Some(body) = body {
            if m.kind.id == "ec_ad:therimoss" {
                m.extra.ints[2] = match body.as_ref().map(|s| &*s.item) {
                    Some("ec_ad:theri_claw_copper") => 1,
                    Some("ec_ad:theri_claw_iron") => 2,
                    Some("ec_ad:theri_claw_gold") => 3,
                    Some("ec_ad:theri_claw_diamond") => 4,
                    Some("ec_ad:theri_claw_netherite") => 5,
                    _ => 0,
                };
            }
            m.extra.set_body_stack(body);
        }
        let mut items = items;
        let keep = m.extra.items.len().max(CHEST_SIZE);
        items.resize(keep, None);
        let mut removed_coral_drops: Vec<ItemStack> = Vec::new();
        let mut removed_coral_slots: Vec<usize> = Vec::new();
        if m.kind.id == "ec_ad:coralosaur" {
            for slot in 0..8 {
                let had = m.extra.items.get(slot).and_then(Option::as_ref).is_some();
                let now = items.get(slot).and_then(Option::as_ref).is_some();
                if had && !now {
                    removed_coral_slots.push(slot);
                }
            }
        }
        m.extra.items = items;
        if m.kind.id == "ec_ad:coralosaur" {
            let mut mask = 0i32;
            for (i, item) in m.extra.items.iter().take(8).enumerate() {
                if item.is_some() {
                    mask |= 1 << i;
                }
            }
            m.extra.ints[2] = mask;
        }
        let (x, z) = (at[0].floor() as i32 >> 4, at[2].floor() as i32 >> 4);
        self.world.modified.insert((x, z));
        // Spill & close any Coralosaur 54-slot sub-chest whose chest item was just removed.
        if !removed_coral_slots.is_empty() {
            for slot in removed_coral_slots {
                let key = crate::game::builtin_archies_dinosaurs::coral_chest_key(id, slot);
                self.store_cart_items(key);
                self.world.block_entities.remove(&key);
                if self.container == Some(key) {
                    self.container = None;
                }
                if let Some(m) = self.mobs.get_mut(index) {
                    removed_coral_drops.extend(m.extra.drain_coralosaur_chest(slot));
                }
            }
            for stack in removed_coral_drops {
                self.spawn_item_own(stack, at, 0);
            }
        }
        if let Some(sound) = sound {
            self.audio.play(&sound, Some(at), 1.0, 1.0);
        }
        if saddle_put_on || body_on {
            self.mob_equip_event(id, [pos.x, pos.y, pos.z], true);
        } else if saddle_off || body_off {
            self.mob_equip_event(id, [pos.x, pos.y, pos.z], false);
        }
    }
    pub(super) fn mount_slots(&self) -> Option<Vec<usize>> {
        let open = self
            .mount_menu
            .open
            .as_ref()
            .filter(|_| self.mount_active())?;
        let mut v: Vec<usize> = (0..36).collect();
        if open.show_saddle {
            v.push(SADDLE);
        }
        if open.show_armor {
            v.push(ARMOR);
        }
        v.extend((0..open_chest_slots(open)).map(|i| CHEST + i));
        Some(v)
    }
    /// How many slots `mount_slots` lists, counted without building it
    /// (`Game::slot_count` asks every frame).
    pub(super) fn mount_slot_count(&self) -> Option<usize> {
        let open = self
            .mount_menu
            .open
            .as_ref()
            .filter(|_| self.mount_active())?;
        Some(
            36 + usize::from(open.show_saddle)
                + usize::from(open.show_armor)
                + open_chest_slots(open),
        )
    }
    pub(super) fn mount_layout_inputs(&self) -> Option<(usize, bool, bool, u8)> {
        self.mount_menu
            .open
            .as_ref()
            .filter(|_| self.mount_active())
            .map(|s| {
                (
                    s.columns,
                    s.show_saddle,
                    s.show_armor,
                    ec_ad_mount_layout(&s.mob_kind),
                )
            })
    }
    pub(super) fn mount_slot_position(&self, i: usize) -> Option<(f32, f32)> {
        let open = self
            .mount_menu
            .open
            .as_ref()
            .filter(|_| self.mount_active())?;
        match ec_ad_mount_layout(&open.mob_kind) {
            1 => match i {
                // DinoScreen (`ec_ad:gui/dino`): single saddle slot at (80, 70).
                SADDLE => Some((80.0, 70.0)),
                _ => None,
            },
            2 => match i {
                // TherimossScreen (`ec_ad:gui/therimoss`): saddle at (71, 70), claws at (89, 70).
                SADDLE => Some((71.0, 70.0)),
                ARMOR => Some((89.0, 70.0)),
                _ => None,
            },
            3 => match i {
                // CoralosaurScreen (`ec_ad:gui/coralo`): saddle at (80, 70), 8 storage slots
                // flanking left (44, 16..70) and right (116, 16..70).
                SADDLE => Some((80.0, 70.0)),
                _ if i >= CHEST => {
                    let n = i - CHEST;
                    (n < open_chest_slots(open)).then(|| {
                        if n < 4 {
                            (44.0, 16.0 + n as f32 * 18.0)
                        } else {
                            (116.0, 16.0 + (n - 4) as f32 * 18.0)
                        }
                    })
                }
                _ => None,
            },
            _ => match i {
                SADDLE => Some((8.0, 18.0)),
                ARMOR => Some((8.0, 36.0)),
                _ if i >= CHEST => {
                    let n = i - CHEST;
                    (n < open.columns * 3).then(|| {
                        (
                            80.0 + (n % open.columns) as f32 * 18.0,
                            18.0 + (n / open.columns) as f32 * 18.0,
                        )
                    })
                }
                _ => None,
            },
        }
    }
    pub(super) fn mount_slot(&self, i: usize) -> &Option<ItemStack> {
        match self.mount_menu.open.as_ref() {
            Some(open) if i == SADDLE => &open.saddle,
            Some(open) if i == ARMOR => &open.armor,
            Some(open) if i >= CHEST && i - CHEST < CHEST_SIZE => &open.items[i - CHEST],
            _ => &self.scratch_slot,
        }
    }
    pub(super) fn mount_slot_mut(&mut self, i: usize) -> &mut Option<ItemStack> {
        match self.mount_menu.open.as_mut() {
            Some(open) if i == SADDLE => &mut open.saddle,
            Some(open) if i == ARMOR => &mut open.armor,
            Some(open) if i >= CHEST && i - CHEST < CHEST_SIZE => &mut open.items[i - CHEST],
            _ => &mut self.scratch_slot,
        }
    }
    /// `ArmorSlot.mayPlace` and the stack limits of the mount's slots.
    pub(super) fn mount_slot_rules(&self, slot: usize, stack: &ItemStack) -> (bool, u32) {
        let Some(open) = self.mount_menu.open.as_ref() else {
            return (false, 64);
        };
        match slot {
            SADDLE => (&*stack.item == "minecraft:saddle", 1),
            ARMOR => (
                if open.is_therimoss {
                    matches!(
                        &*stack.item,
                        "ec_ad:theri_claw_copper"
                            | "ec_ad:theri_claw_iron"
                            | "ec_ad:theri_claw_gold"
                            | "ec_ad:theri_claw_diamond"
                            | "ec_ad:theri_claw_netherite"
                    )
                } else {
                    body_armor_fits(open.species, &stack.item)
                },
                1,
            ),
            _ => {
                if open.mob_kind == "ec_ad:coralosaur" {
                    let n = slot.saturating_sub(CHEST);
                    (
                        n < 8 && open.saddle.is_some() && &*stack.item == "minecraft:chest",
                        1,
                    )
                } else {
                    (true, 64)
                }
            }
        }
    }
    /// Exact Java `CoralosaurScreen` 8 `"Open"` button bounds (`36×18` flanking the 8 chest slots).
    fn coralosaur_open_button_rect(ox: f32, oy: f32, idx: usize) -> [f32; 4] {
        if idx < 4 {
            [ox + 7.0, oy + 15.0 + idx as f32 * 18.0, 36.0, 18.0]
        } else {
            [ox + 133.0, oy + 15.0 + (idx - 4) as f32 * 18.0, 36.0, 18.0]
        }
    }
    /// If `(x, y)` hits one of the 8 active `"Open"` buttons on `CoralosaurScreen`, opens that
    /// chest (locally or via `ec_ad:coralosaur_chest` packet on Integrated Server / LAN).
    pub(in crate::game) fn try_click_coralosaur_open_button(
        &mut self,
        batch: &HudBatch,
        x: f32,
        y: f32,
    ) -> bool {
        let Some(open) = self
            .mount_menu
            .open
            .as_ref()
            .filter(|o| self.mount_active() && o.mob_kind == "ec_ad:coralosaur")
        else {
            return false;
        };
        if open.saddle.is_none() {
            return false;
        }
        let (ox, oy) = self.inventory_origin(batch);
        let mut hit = None;
        for idx in 0..8 {
            if open.items.get(idx).and_then(Option::as_ref).is_none() {
                continue;
            }
            let [bx, by, bw, bh] = Self::coralosaur_open_button_rect(ox, oy, idx);
            if x >= bx && y >= by && x < bx + bw && y < by + bh {
                hit = Some((open.mob, idx));
                break;
            }
        }
        let Some((mob_id, idx)) = hit else {
            return false;
        };
        self.audio
            .play("minecraft:ui.button.click", None, 0.25, 1.0);
        if self.remote.is_some() {
            let _ = self.send_mod_ability_action(
                &horizon_protocol::mod_abilities::AbilityActionPacket {
                    mod_id: "ec_ad".to_owned(),
                    ability_id: "ec_ad:coralosaur_chest".to_owned(),
                    item_id: Some(format!("{mob_id}:{idx}")),
                    slot: None,
                    kind: horizon_protocol::mod_abilities::AbilityTriggerKind::CastStart,
                },
            );
        } else {
            self.mount_sync();
            self.open_coralosaur_chest(mob_id, idx);
        }
        true
    }
    /// A click in the mount menu before the generic handling.
    pub(super) fn mount_click(&mut self, right: bool) -> bool {
        if !self.mount_active() {
            return false;
        }
        if !right
            && let Some(r) = self.renderer.as_ref()
        {
            let batch = HudBatch::new(
                [r.config.width, r.config.height],
                self.settings.gui_scale_inputs(),
            );
            if self.try_click_coralosaur_open_button(&batch, self.cursor.0, self.cursor.1) {
                return true;
            }
        }
        // A server's menu: the click goes out like any container click.
        if self.remote.is_some() {
            return false;
        }
        let Some(r) = self.renderer.as_ref() else {
            return true;
        };
        let batch = HudBatch::new(
            [r.config.width, r.config.height],
            self.settings.gui_scale_inputs(),
        );
        let Some(slot) = self.slot_at(&batch, self.cursor.0, self.cursor.1) else {
            return true;
        };
        let shift = self.has_shift_down();
        if shift {
            self.mount_quick_move(slot);
        } else if slot >= SADDLE {
            self.click_filtered(slot, right);
        } else {
            return false;
        }
        self.mount_sync();
        true
    }
    /// The inventory slot ids in menu order.
    fn mount_player_slots() -> Vec<usize> {
        (9..36).chain(0..9).collect()
    }
    /// `AbstractMountInventoryMenu.quickMoveStack`.
    fn mount_quick_move(&mut self, slot: usize) {
        let Some(open) = self.mount_menu.open.as_ref() else {
            return;
        };
        let (chest_count, show_saddle, show_armor, coralosaur_locked) = (
            open_chest_slots(open),
            open.show_saddle,
            open.show_armor,
            open.mob_kind == "ec_ad:coralosaur" && open.saddle.is_none(),
        );
        let Some(mut stack) = self.slot_mut(slot).take() else {
            return;
        };
        if slot >= SADDLE {
            let player = Self::mount_player_slots();
            self.move_to(&mut stack, &player, true);
        } else {
            let armor_free = self.mount_slot_mut(ARMOR).is_none();
            let saddle_free = self.mount_slot_mut(SADDLE).is_none();
            let armor_ok = show_armor && self.mount_slot_rules(ARMOR, &stack).0 && armor_free;
            let saddle_ok = show_saddle && self.mount_slot_rules(SADDLE, &stack).0 && saddle_free;
            if armor_ok {
                self.move_to(&mut stack, &[ARMOR], false);
            } else if saddle_ok {
                self.move_to(&mut stack, &[SADDLE], false);
            } else {
                let chest: Vec<usize> = (0..chest_count).map(|i| CHEST + i).collect();
                let moved = !coralosaur_locked && chest_count > 0 && self.move_to(&mut stack, &chest, false);
                if !moved {
                    // Between the hotbar and the main inventory.
                    let other: Vec<usize> = if slot < 9 {
                        (9..36).collect()
                    } else {
                        (0..9).collect()
                    };
                    self.move_to(&mut stack, &other, false);
                }
            }
        }
        if stack.count > 0 {
            *self.slot_mut(slot) = Some(stack);
        }
    }
    /// `HorseInventoryScreen`'s background, slot frames and the mount.
    pub(super) fn draw_mount_background(&self, batch: &mut HudBatch, ox: f32, oy: f32) {
        let Some(open) = self.mount_menu.open.as_ref() else {
            return;
        };
        let atlas = &self.gui.atlas;
        let grey = rgba(64, 64, 64, 255);
        let title = match self.mobs.iter().find(|m| m.id == open.mob) {
            Some(m) => m.custom_name.clone().unwrap_or_else(|| {
                let key = match m.kind.id.split_once(':') {
                    Some((ns, path)) => format!("entity.{ns}.{path}"),
                    None => format!("entity.minecraft.{}", m.kind.id),
                };
                self.translate_with_fallback(&key, &key)
            }),
            None => String::new(),
        };
        super::screen_info::name_container(|| title.clone());
        let inventory = self.translate_with_fallback("container.inventory", "Inventory");

        // Archie's Dinosaurs (`DinoScreen`, `TherimossScreen`, `CoralosaurScreen`):
        // 176×188 sheet with custom slot frames at y = 188..206 and player inventory at y = 106.
        let ec_ad_layout = ec_ad_mount_layout(&open.mob_kind);
        if ec_ad_layout != 0 {
            let tex = match ec_ad_layout {
                2 => "ec_ad:gui/therimoss",
                3 => "ec_ad:gui/coralo",
                _ => "ec_ad:gui/dino",
            };
            if atlas.sprites.contains_key(tex) {
                batch.sprite_region(atlas, tex, [ox, oy, 176.0, 188.0], 256.0, 256.0);
                if let Some(m) = self.mobs.iter().find(|m| m.id == open.mob) {
                    let (px0, px1, scale) = match open.mob_kind.as_str() {
                        "ec_ad:coralosaur" => (ox + 62.0, ox + 114.0, 6.5),
                        "ec_ad:lushsaur" | "ec_ad:chorusoatl" => (ox + 34.0, ox + 142.0, 8.0),
                        _ => (ox + 34.0, ox + 142.0, 9.5),
                    };
                    self.draw_mob_preview(batch, m, px0, oy + 14.0, px1, oy + 68.0, scale, 0.2);
                }
                match ec_ad_layout {
                    1 => {
                        blit_subregion(
                            batch,
                            atlas,
                            tex,
                            [ox + 79.0, oy + 69.0, 18.0, 18.0],
                            [0.0, 188.0, 256.0, 256.0],
                        );
                    }
                    2 => {
                        blit_subregion(
                            batch,
                            atlas,
                            tex,
                            [ox + 70.0, oy + 69.0, 18.0, 18.0],
                            [0.0, 188.0, 256.0, 256.0],
                        );
                        blit_subregion(
                            batch,
                            atlas,
                            tex,
                            [ox + 88.0, oy + 69.0, 18.0, 18.0],
                            [18.0, 188.0, 256.0, 256.0],
                        );
                    }
                    3 => {
                        blit_subregion(
                            batch,
                            atlas,
                            tex,
                            [ox + 79.0, oy + 69.0, 18.0, 18.0],
                            [0.0, 188.0, 256.0, 256.0],
                        );
                        let chest_u = if open.saddle.is_some() { 18.0 } else { 36.0 };
                        for row in 0..4 {
                            let sy = oy + 15.0 + row as f32 * 18.0;
                            blit_subregion(
                                batch,
                                atlas,
                                tex,
                                [ox + 43.0, sy, 18.0, 18.0],
                                [chest_u, 188.0, 256.0, 256.0],
                            );
                            blit_subregion(
                                batch,
                                atlas,
                                tex,
                                [ox + 115.0, sy, 18.0, 18.0],
                                [chest_u, 188.0, 256.0, 256.0],
                            );
                        }
                        let open_label =
                            horizon_client::text::Text::tr("gui.ec_ad.coralosaur.open_button", &[]);
                        let (mx, my) = self.cursor;
                        for idx in 0..8 {
                            let [bx, by, bw, bh] = Self::coralosaur_open_button_rect(ox, oy, idx);
                            let active = open.saddle.is_some()
                                && open.items.get(idx).and_then(Option::as_ref).is_some();
                            let hovered =
                                active && mx >= bx && my >= by && mx < bx + bw && my < by + bh;
                            horizon_client::ui::button(
                                batch,
                                atlas,
                                bx,
                                by,
                                bw,
                                bh,
                                &open_label,
                                active,
                                hovered,
                            );
                        }
                    }
                    _ => {}
                }
                self.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Background);
                batch.text(atlas, &title, ox + 8.0, oy + 6.0, grey, false);
                batch.text(atlas, &inventory, ox + 8.0, oy + 94.0, grey, false);
                return;
            }
        }

        let background = if nautilus::is_nautilus(open.species) {
            "gui/container/nautilus"
        } else {
            "gui/container/horse"
        };
        batch.sprite_region(atlas, background, [ox, oy, 176.0, 166.0], 256.0, 256.0);
        if open.columns > 0 {
            batch.sprite_region(
                atlas,
                "gui/sprites/container/horse/chest_slots",
                [ox + 79.0, oy + 17.0, open.columns as f32 * 18.0, 54.0],
                90.0,
                54.0,
            );
        }
        if open.show_saddle {
            batch.sprite(atlas, "gui/sprites/container/slot", ox + 7.0, oy + 17.0);
        }
        if open.show_armor {
            batch.sprite(atlas, "gui/sprites/container/slot", ox + 7.0, oy + 35.0);
        }
        self.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Background);
        if open.show_saddle && open.saddle.is_none() {
            batch.sprite(
                atlas,
                "gui/sprites/container/slot/saddle",
                ox + 8.0,
                oy + 18.0,
            );
        }
        if open.show_armor && open.armor.is_none() {
            let sprite = if llama::is_llama(open.species) {
                "gui/sprites/container/slot/llama_armor"
            } else if nautilus::is_nautilus(open.species) {
                "gui/sprites/container/slot/nautilus_armor_inventory"
            } else {
                "gui/sprites/container/slot/horse_armor"
            };
            batch.sprite(atlas, sprite, ox + 8.0, oy + 36.0);
        }
        batch.text(atlas, &title, ox + 8.0, oy + 6.0, grey, false);
        batch.text(atlas, &inventory, ox + 8.0, oy + 72.0, grey, false);
        if let Some(m) = self.mobs.iter().find(|m| m.id == open.mob) {
            self.draw_mob_preview(
                batch,
                m,
                ox + 26.0,
                oy + 18.0,
                ox + 78.0,
                oy + 70.0,
                17.0,
                0.25,
            );
        }
    }
    /// `extractEntityInInventoryFollowsMouse` for a mob: depth-sorted,
    /// back-face-culled quads turned toward the cursor.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::game) fn draw_mob_preview(
        &self,
        batch: &mut HudBatch,
        mob: &Mob,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        size: f32,
        offset_y: f32,
    ) {
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let x_angle = ((cx - self.cursor.0) / 40.0).atan();
        let y_angle = ((cy - self.cursor.1) / 40.0).atan();
        let mut m = mob.clone();
        m.previous = m.position;
        m.body_yaw = 180.0 + x_angle * 20.0;
        m.previous_body_yaw = m.body_yaw;
        m.head_yaw = m.body_yaw + x_angle * 20.0;
        m.previous_head_yaw = m.head_yaw;
        m.head_pitch = -y_angle * 20.0;
        m.previous_head_pitch = m.head_pitch;
        m.hurt_time = 0;
        m.death_time = 0;
        let camera = glam::DVec3::new(m.position.x, m.position.y, m.position.z);
        let atlas = &self.gui.atlas;
        let lookup = |name: &str| atlas.sprites.get(name).map(|r| [r.u0, r.v0, r.u1, r.v1]);
        let mut verts = Vec::new();
        let worn = self.mob_armor_layers(&m);
        // A screen preview: custom entity model animations see is_in_gui = 1.
        horizon_client::mobs::cem_anim::in_gui(|| {
            horizon_client::mobs::render::render_with(
                &m,
                1.0,
                camera,
                &lookup,
                240 | 240 << 8,
                self.res.mob_data(),
                &worn,
                &[],
                &mut verts,
            );
        });
        let height = m.kind.height as f32;
        let gui = glam::Mat4::from_translation(glam::Vec3::new(cx, cy, 0.0))
            * glam::Mat4::from_scale(glam::Vec3::new(size, size, -size))
            * glam::Mat4::from_translation(glam::Vec3::new(0.0, height / 2.0 + offset_y, 0.0))
            * glam::Mat4::from_rotation_z(std::f32::consts::PI)
            * glam::Mat4::from_rotation_x((y_angle * 20.0).to_radians());
        let mut quads: Vec<(f32, [[f32; 2]; 4], [[f32; 2]; 4], u32)> = Vec::new();
        for q in verts.as_chunks::<4>().0 {
            let p: [glam::Vec3; 4] =
                std::array::from_fn(|i| gui.transform_point3(glam::Vec3::from_array(q[i].pos)));
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            if n.z >= 0.0 {
                continue;
            }
            let n = n.normalize_or_zero();
            let shade = (0.55 + 0.45 * -n.z - 0.15 * n.y).clamp(0.4, 1.0);
            let c = q[0].color;
            let ch = |s: u32| ((((c >> s) & 255) as f32 * shade) as u32) << s;
            let color = (c & 0xFF00_0000) | ch(0) | ch(8) | ch(16);
            let depth = p.iter().map(|v| v.z).sum::<f32>() / 4.0;
            quads.push((
                depth,
                p.map(|v| [v.x, v.y]),
                std::array::from_fn(|i| q[i].uv),
                color,
            ));
        }
        quads.sort_by(|a, b| a.0.total_cmp(&b.0));
        let start = batch.vertices.len();
        for (_, p, uv, color) in quads {
            batch.quad(p, uv, color);
        }
        batch.clip_since(start, x0, y0, x1, y1);
    }
}

#[cfg(test)]
#[path = "tests/mount_menu_reach_tests.rs"]
mod reach_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_horses_wear_horse_armour() {
        assert!(body_armor_fits(
            Species::Horse,
            "minecraft:iron_horse_armor"
        ));
        assert!(body_armor_fits(
            Species::ZombieHorse,
            "minecraft:diamond_horse_armor"
        ));
        assert!(!body_armor_fits(
            Species::Donkey,
            "minecraft:iron_horse_armor"
        ));
        assert!(!body_armor_fits(
            Species::Horse,
            "minecraft:iron_chestplate"
        ));
    }

    #[test]
    fn llamas_wear_carpets_and_no_saddle() {
        assert!(body_armor_fits(Species::Llama, "minecraft:red_carpet"));
        assert!(!body_armor_fits(
            Species::Llama,
            "minecraft:iron_horse_armor"
        ));
        assert!(shows_body(Species::TraderLlama));
        assert!(!shows_saddle(Species::Llama));
        assert!(shows_saddle(Species::Donkey) && !shows_body(Species::Donkey));
    }
}
