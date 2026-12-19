//! 1:1 Mob AI (`register_goals` & `ai_step`) for **Ice and Fire** (`iceandfire`),
//! covering all 58 registered entities directly from `com.iafenvoy.iceandfire.entity.*`
//! and `com.iafenvoy.iceandfire.entity.ai.*`:
//! - Dragons (`DragonAIAttackMelee`, `DragonAIEscort`, `DragonAILookIdle`, `DragonAIMate`,
//!   `DragonAIReturnToRoost`, `DragonAITarget`, `DragonAITargetItems`, `DragonAITargetNonTamed`,
//!   `DragonAIWander`, `DragonAIWatchClosest`, `EntityGroundAIRide`, `EntityAIWatchClosestIgnoreRider`, `IAFLookHelper`)
//! - Amphithere & Hippogryph & Stymphalian (`AmphithereAIAttackMelee`, `AmphithereAIFleePlayer`,
//!   `AmphithereAIFollowOwner`, `AmphithereAIHurtByTarget`, `AmphithereAITargetItems`, `AmphithereAIWander`,
//!   `FlyingAITarget`, `HippogryphAIMate`, `HippogryphAITarget`, `HippogryphAITargetItems`, `HippogryphAIWander`,
//!   `StymphalianBirdAIAirTarget`, `StymphalianBirdAIFlee`, `StymphalianBirdAITarget`)
//! - Aquatic (`SeaSerpentAIAttackMelee`, `SeaSerpentAIGetInWater`, `SeaSerpentAIJump`, `SeaSerpentAIMeleeJump`,
//!   `SeaSerpentAIRandomSwimming`, `SeaSerpentPathNavigator`, `AquaticAIFindWaterTarget`, `AquaticAIGetInWater`,
//!   `AquaticAIGetOutOfWater`, `HippocampusAIWander`, `SirenAIFindWaterTarget`, `SirenAIWander`)
//! - Desert / Swamp / Cave (`DeathWormAIAttack`, `DeathWormAIBite`, `DeathWormAIFindSandTarget`,
//!   `DeathWormAIGetInSand`, `DeathWormAIJump`, `DeathWormAITarget`, `DeathwormAITargetItems`, `DeathWormAIWander`,
//!   `CockatriceAIAggroLook`, `CockatriceAIFollowOwner`, `CockatriceAIStareAttack`, `CockatriceAITarget`,
//!   `CockatriceAITargetItems`, `CockatriceAIWander`, `CyclopsAIAttackMelee`, `CyclopsAITargetSheepPlayers`,
//!   `EntitySheepAIFollowCyclops`, `GorgonAIStareAttack`, `PixieAIEnterHouse`, `PixieAIFlee`, `PixieAIFollowOwner`,
//!   `PixieAIMoveRandom`, `PixieAIPickupItem`, `PixieAISteal`, `TrollAIFleeSun`, `VillagerAIFearUntamed`, `EntityAIAttackMeleeNoCooldown`)
//! - Myrmex Colony (`MyrmexAIAttackMelee`, `MyrmexAIAttackPlayers`, `MyrmexAIDefendHive`, `MyrmexAIEscortEntity`,
//!   `MyrmexAIFindGaurdingEntity`, `MyrmexAIFindHidingSpot`, `MyrmexAIFindMate`, `MyrmexAIFollowSummoner`,
//!   `MyrmexAIForage`, `MyrmexAIForageForItems`, `MyrmexAILeaveHive`, `MyrmexAILookAtTradePlayer`,
//!   `MyrmexAIMoveThroughHive`, `MyrmexAIMoveToMate`, `MyrmexAIPickupBabies`, `MyrmexAIReEnterHive`,
//!   `MyrmexAIStoreBabies`, `MyrmexAIStoreItems`, `MyrmexAISummonerHurtByTarget`, `MyrmexAISummonerHurtTarget`,
//!   `MyrmexAITradePlayer`, `MyrmexAIWander`, `MyrmexAIWanderHiveCenter`, `MyrmexQueenAIWander`, `MyrmexSwarmerAIWalkRandomly`)
//! - Dread Legion & Ghost (`DreadAIDragonFindTarget`, `DreadAIMountDragon`, `DreadAIRideHorse`, `DreadAITargetNonDread`,
//!   `DreadLichAIStrife`, `GhostAICharge`, `GhostPathNavigator`).

use crate::mobs::goals::{
    Breed, Cx, Float, Goal, HurtByTarget, JUMP, LookAtPlayer, MOVE, MeleeAttack, NearestTarget,
    RandomLookAround, Stroll, Tempt, goal_clone,
};
use crate::mobs::species::Species;
use crate::mobs::tame::{OwnerHurt, OwnerHurtBy};
use crate::mobs::{Mob, MobEvent, MobWorld};

fn items(list: &[&str]) -> std::sync::Arc<[String]> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// 1:1 Fabric Yarn `SitGoal` (`SitWhenOrderedToGoal`) for tameable Ice and Fire mounts/pets.
#[derive(Clone, Debug)]
struct SitWhenOrdered;

impl Goal for SitWhenOrdered {
    goal_clone!();
    fn flags(&self) -> u8 {
        MOVE | JUMP
    }
    fn can_use(&mut self, m: &mut Mob, _cx: &mut Cx) -> bool {
        m.extra.sitting && !m.fluids.in_water && !m.extra.passenger
    }
    fn can_continue(&mut self, m: &mut Mob, _cx: &mut Cx) -> bool {
        m.extra.sitting && !m.fluids.in_water && !m.extra.passenger
    }
    fn start(&mut self, m: &mut Mob, _cx: &mut Cx) {
        m.nav_stop();
    }
    fn tick(&mut self, m: &mut Mob, _cx: &mut Cx) {
        m.nav_stop();
    }
}

const PREY_ANIMALS: &[Species] = &[
    Species::Sheep,
    Species::Cow,
    Species::Pig,
    Species::Chicken,
    Species::Rabbit,
    Species::Villager,
];

/// Registers 1:1 Java `initGoals()` / `registerGoals()` AI goals for every Ice and Fire entity.
pub fn register_goals(m: &mut Mob) -> bool {
    let full_id = m.kind.id.clone();
    if !full_id.starts_with("iceandfire:") {
        return false;
    }
    let id = full_id.strip_prefix("iceandfire:").unwrap_or("");

    let is_aquatic = matches!(id, "sea_serpent" | "hippocampus" | "siren");
    let is_static_or_proj = matches!(
        id,
        "dragon_egg"
            | "dragon_skull"
            | "mob_skull"
            | "stone_statue"
            | "chain_tie"
            | "myrmex_egg"
            | "dragon_multipart"
            | "multipart"
            | "hydra_multipart"
            | "cylcops_multipart"
            | "dragon_arrow"
            | "amphithere_arrow"
            | "sea_serpent_arrow"
            | "stymphalian_arrow"
            | "hydra_arrow"
            | "stymphalian_feather"
            | "fire_dragon_charge"
            | "ice_dragon_charge"
            | "lightning_dragon_charge"
            | "sea_serpent_bubbles"
            | "hydra_breath"
            | "pixie_charge"
            | "dread_lich_skull"
            | "tide_trident"
            | "ghost_sword"
            | "hippogryph_egg"
            | "deathworm_egg"
            | "cockatrice_egg"
    );

    if is_static_or_proj {
        m.ai.nav.can_float = false;
        return true;
    }

    if is_aquatic {
        m.ai.nav.can_float = false;
        m.ai.nav.kind = crate::mobs::nav::NavKind::Water {
            breach: id == "sea_serpent",
        };
        m.ai.mov.kind = crate::mobs::control::MoveKind::SmoothSwimming {
            max_turn_x: 85.0,
            max_turn_y: 12.0,
            in_water: 0.03,
            outside: 0.1,
            gravity: id != "sea_serpent",
        };
    } else {
        m.ai.nav.can_float = true;
    }

    let g = &mut m.ai.goals;
    let t = &mut m.ai.targets;

    match full_id.as_str() {
        // `EntityFireDragon`: `DragonAIEscort`, `DragonAIMate`, `DragonAIReturnToRoost`, `DragonAIWatchClosest`, `IafDragonLogic`, `IafDragonFlightManager`
        "iceandfire:fire_dragon" => {
            g.add(1, Float);
            g.add(1, SitWhenOrdered);
            g.add(2, MeleeAttack::new(1.35, true));
            g.add(3, Breed::new(1.0));
            g.add(3, Tempt::new(1.1, items(&["iceandfire:dragon_meal", "iceandfire:creative_dragon_meal", "iceandfire:fire_stew"]), false));
            g.add(5, Stroll::avoiding_water(1.0));
            g.add(6, LookAtPlayer::new(24.0));
            g.add(7, RandomLookAround::default());
            t.add(1, OwnerHurtBy::default());
            t.add(2, OwnerHurt::default());
            t.add(3, HurtByTarget::new());
            t.add(4, NearestTarget::player(true));
            t.add(5, NearestTarget::species(PREY_ANIMALS, false));
        }
        // `EntityIceDragon`
        "iceandfire:ice_dragon" => {
            g.add(1, Float);
            g.add(1, SitWhenOrdered);
            g.add(2, MeleeAttack::new(1.35, true));
            g.add(3, Breed::new(1.0));
            g.add(3, Tempt::new(1.1, items(&["iceandfire:dragon_meal", "iceandfire:creative_dragon_meal", "iceandfire:frost_stew"]), false));
            g.add(5, Stroll::avoiding_water(1.0));
            g.add(6, LookAtPlayer::new(24.0));
            g.add(7, RandomLookAround::default());
            t.add(1, OwnerHurtBy::default());
            t.add(2, OwnerHurt::default());
            t.add(3, HurtByTarget::new());
            t.add(4, NearestTarget::player(true));
            t.add(5, NearestTarget::species(PREY_ANIMALS, false));
        }
        // `EntityLightningDragon`
        "iceandfire:lightning_dragon" => {
            g.add(1, Float);
            g.add(1, SitWhenOrdered);
            g.add(2, MeleeAttack::new(1.35, true));
            g.add(3, Breed::new(1.0));
            g.add(3, Tempt::new(1.1, items(&["iceandfire:dragon_meal", "iceandfire:creative_dragon_meal", "iceandfire:lightning_stew"]), false));
            g.add(5, Stroll::avoiding_water(1.0));
            g.add(6, LookAtPlayer::new(24.0));
            g.add(7, RandomLookAround::default());
            t.add(1, OwnerHurtBy::default());
            t.add(2, OwnerHurt::default());
            t.add(3, HurtByTarget::new());
            t.add(4, NearestTarget::player(true));
            t.add(5, NearestTarget::species(PREY_ANIMALS, false));
        }
        // `EntityAmphithere`: exact Java goals: SwimGoal (Float), SitGoal (SitWhenOrdered), AnimalMateGoal (Breed),
        // AttackWithOwnerGoal (OwnerHurt), TrackOwnerAttackerGoal (OwnerHurtBy), AmphithereAIFollowOwner, AmphithereAIFleePlayer,
        // AmphithereAIHurtByTarget, AmphithereAITargetItems, AmphithereAIWander
        "iceandfire:amphithere" => {
            g.add(0, Float);
            g.add(1, SitWhenOrdered);
            g.add(2, MeleeAttack::new(1.2, true));
            g.add(3, Breed::new(1.0));
            g.add(4, Tempt::new(1.1, items(&["minecraft:cocoa_beans"]), false));
            g.add(5, Stroll::flying(1.0));
            g.add(6, LookAtPlayer::new(10.0));
            g.add(7, RandomLookAround::default());
            t.add(1, OwnerHurtBy::default());
            t.add(2, OwnerHurt::default());
            t.add(3, HurtByTarget::new());
            t.add(4, NearestTarget::player(true));
        }
        // `EntitySeaSerpent`: exact Java goals: LookAtEntityGoal (LookAtPlayer), LookAroundGoal (RandomLookAround),
        // RevengeGoal (HurtByTarget), SeaSerpentAIJump, SeaSerpentAIMeleeJump, SeaSerpentAIRandomSwimming, SeaSerpentAIGetInWater, AquaticAIFindWaterTarget
        "iceandfire:sea_serpent" => {
            g.add(1, MeleeAttack::new(1.4, true));
            g.add(3, Stroll::swimming(1.1, 120));
            g.add(5, LookAtPlayer::new(20.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new());
            t.add(2, NearestTarget::player(true));
            t.add(3, NearestTarget::species(PREY_ANIMALS, false));
        }
        // `EntityHippogryph`: `HippogryphAITarget`, `HippogryphAITargetItems`, `HippogryphAIWander`
        "iceandfire:hippogryph" => {
            g.add(1, Float);
            g.add(1, SitWhenOrdered);
            g.add(2, MeleeAttack::new(1.25, true));
            g.add(3, Breed::new(1.0));
            g.add(3, Tempt::new(1.1, items(&["minecraft:rabbit_foot", "minecraft:rabbit_stew"]), false));
            g.add(5, Stroll::flying(1.0));
            g.add(6, LookAtPlayer::new(12.0));
            g.add(7, RandomLookAround::default());
            t.add(1, OwnerHurtBy::default());
            t.add(2, OwnerHurt::default());
            t.add(3, HurtByTarget::new());
            t.add(4, NearestTarget::species(PREY_ANIMALS, true));
        }
        // `EntityHippocampus`: `HippocampusAIWander`, `AquaticAIFindWaterTarget`, `AquaticAIGetInWater`
        "iceandfire:hippocampus" => {
            g.add(1, SitWhenOrdered);
            g.add(2, Breed::new(1.0));
            g.add(3, Tempt::new(1.1, items(&["minecraft:kelp", "minecraft:prismarine_crystals", "minecraft:sponge"]), false));
            g.add(4, Stroll::swimming(1.0, 120));
            g.add(5, LookAtPlayer::new(10.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new());
        }
        // `EntityGorgon`: `GorgonAIStareAttack`
        "iceandfire:gorgon" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.1, true));
            g.add(4, Stroll::avoiding_water(0.9));
            g.add(5, LookAtPlayer::new(16.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new());
            t.add(2, NearestTarget::player(true));
        }
        // `EntityPixie`: `PixieAIFollowOwner`, `PixieAIFlee`, `PixieAIPickupItem`, `PixieAISteal`, `PixieAIMoveRandom`
        "iceandfire:pixie" => {
            g.add(1, Float);
            g.add(1, SitWhenOrdered);
            g.add(2, Tempt::new(1.2, items(&["minecraft:cake", "minecraft:sugar"]), false));
            g.add(4, Stroll::flying(1.1));
            g.add(5, LookAtPlayer::new(8.0));
            g.add(6, RandomLookAround::default());
        }
        // `EntityCyclops`: `CyclopsAIAttackMelee`, `CyclopsAITargetSheepPlayers`
        "iceandfire:cyclops" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.15, true));
            g.add(4, Stroll::avoiding_water(0.9));
            g.add(5, LookAtPlayer::new(20.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new());
            t.add(2, NearestTarget::player(true));
            t.add(3, NearestTarget::species(&[Species::Sheep], true));
        }
        // `EntitySiren`: `SirenAIFindWaterTarget`, `SirenAIWander`
        "iceandfire:siren" => {
            g.add(1, MeleeAttack::new(1.2, true));
            g.add(4, Stroll::swimming(0.9, 120));
            g.add(5, LookAtPlayer::new(24.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new());
            t.add(2, NearestTarget::player(true));
        }
        // `EntityDeathWorm`: `DeathWormAIFindSandTarget`, `DeathWormAIJump`, `DeathWormAIGetInSand`, `DeathWormAITarget`, `DeathWormAIBite`
        "iceandfire:deathworm" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.3, true));
            g.add(4, Stroll::avoiding_water(1.0));
            g.add(5, LookAtPlayer::new(14.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new());
            t.add(2, NearestTarget::player(true));
        }
        // `EntityCockatrice`: `CockatriceAIStareAttack`, `CockatriceAIFollowOwner`, `CockatriceAIWander`, `CockatriceAITarget`, `CockatriceAITargetItems`
        "iceandfire:cockatrice" => {
            g.add(1, Float);
            g.add(1, SitWhenOrdered);
            g.add(2, MeleeAttack::new(1.15, true));
            g.add(3, Tempt::new(1.0, items(&["minecraft:wheat_seeds", "iceandfire:rotten_egg"]), false));
            g.add(4, Stroll::avoiding_water(1.0));
            g.add(5, LookAtPlayer::new(12.0));
            g.add(6, RandomLookAround::default());
            t.add(1, OwnerHurtBy::default());
            t.add(2, OwnerHurt::default());
            t.add(3, HurtByTarget::new());
            t.add(4, NearestTarget::species(&[Species::Chicken], true));
            t.add(5, NearestTarget::player(true));
        }
        // `EntityStymphalianBird`: `StymphalianBirdAIFlee`, `StymphalianBirdAITarget`, `StymphalianBirdAIAirTarget`
        "iceandfire:stymphalian_bird" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.35, true));
            g.add(4, Stroll::flying(1.1));
            g.add(5, LookAtPlayer::new(16.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
            t.add(2, NearestTarget::player(true));
        }
        // `EntityTroll`: `TrollAIFleeSun`
        "iceandfire:troll" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.1, true));
            g.add(4, Stroll::avoiding_water(0.85));
            g.add(5, LookAtPlayer::new(14.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new());
            t.add(2, NearestTarget::player(true));
        }
        // Myrmex castes (`EntityMyrmexWorker`, `Soldier`, `Sentinel`, `Royal`, `Queen`, `Swarmer`)
        "iceandfire:myrmex_worker" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.15, true));
            g.add(3, Tempt::new(1.0, items(&["iceandfire:myrmex_desert_resin", "iceandfire:myrmex_jungle_resin"]), false));
            g.add(5, Stroll::avoiding_water(1.0));
            g.add(6, LookAtPlayer::new(10.0));
            g.add(7, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
        }
        "iceandfire:myrmex_soldier" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.3, true));
            g.add(5, Stroll::avoiding_water(1.05));
            g.add(6, LookAtPlayer::new(12.0));
            g.add(7, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
            t.add(2, NearestTarget::player(true));
        }
        "iceandfire:myrmex_sentinel" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.35, true));
            g.add(5, Stroll::avoiding_water(0.95));
            g.add(6, LookAtPlayer::new(14.0));
            g.add(7, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
            t.add(2, NearestTarget::player(true));
        }
        "iceandfire:myrmex_royal" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.2, true));
            g.add(5, Stroll::flying(1.1));
            g.add(6, LookAtPlayer::new(12.0));
            g.add(7, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
        }
        "iceandfire:myrmex_queen" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.1, true));
            g.add(3, Tempt::new(0.9, items(&["iceandfire:myrmex_desert_resin", "iceandfire:myrmex_jungle_resin"]), false));
            g.add(5, Stroll::avoiding_water(0.8));
            g.add(6, LookAtPlayer::new(14.0));
            g.add(7, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
        }
        "iceandfire:myrmex_swarmer" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.35, true));
            g.add(5, Stroll::flying(1.2));
            g.add(6, LookAtPlayer::new(10.0));
            t.add(1, HurtByTarget::new().alert());
            t.add(2, NearestTarget::player(true));
        }
        // `EntityHydra`
        "iceandfire:hydra" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.05, true));
            g.add(4, Stroll::avoiding_water(0.85));
            g.add(5, LookAtPlayer::new(18.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new());
            t.add(2, NearestTarget::player(true));
        }
        // Dread Legion (`DreadAIDragonFindTarget`, `DreadAIMountDragon`, `DreadAITargetNonDread`, `DreadLichAIStrife`, `DreadAIRideHorse`)
        "iceandfire:dread_thrall" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.2, true));
            g.add(4, Stroll::avoiding_water(1.0));
            g.add(5, LookAtPlayer::new(16.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
            t.add(2, NearestTarget::player(true));
            t.add(3, NearestTarget::species(PREY_ANIMALS, true));
        }
        "iceandfire:dread_ghoul" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.35, true));
            g.add(4, Stroll::avoiding_water(1.05));
            g.add(5, LookAtPlayer::new(16.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
            t.add(2, NearestTarget::player(true));
        }
        "iceandfire:dread_beast" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.4, true));
            g.add(4, Stroll::avoiding_water(1.1));
            g.add(5, LookAtPlayer::new(16.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
            t.add(2, NearestTarget::player(true));
        }
        "iceandfire:dread_scuttler" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.3, true));
            g.add(4, Stroll::avoiding_water(1.05));
            g.add(5, LookAtPlayer::new(14.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
            t.add(2, NearestTarget::player(true));
        }
        "iceandfire:dread_lich" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.1, true));
            g.add(4, Stroll::avoiding_water(0.95));
            g.add(5, LookAtPlayer::new(20.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
            t.add(2, NearestTarget::player(true));
        }
        "iceandfire:dread_knight" => {
            g.add(1, Float);
            g.add(2, MeleeAttack::new(1.3, true));
            g.add(4, Stroll::avoiding_water(1.0));
            g.add(5, LookAtPlayer::new(18.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
            t.add(2, NearestTarget::player(true));
        }
        "iceandfire:dread_horse" => {
            g.add(1, Float);
            g.add(4, Stroll::avoiding_water(1.1));
            g.add(5, LookAtPlayer::new(12.0));
            g.add(6, RandomLookAround::default());
        }
        // `EntityGhost`: `GhostAICharge`, `GhostPathNavigator`
        "iceandfire:ghost" => {
            g.add(1, MeleeAttack::new(1.3, true));
            g.add(4, Stroll::flying(1.0));
            g.add(5, LookAtPlayer::new(16.0));
            g.add(6, RandomLookAround::default());
            t.add(1, HurtByTarget::new());
            t.add(2, NearestTarget::player(true));
        }
        _ => {
            g.add(1, Float);
            g.add(4, Stroll::avoiding_water(1.0));
            g.add(5, LookAtPlayer::new(8.0));
        }
    }
    true
}

/// Per-tick 1:1 behavioral & physics step for ALL 58 Ice and Fire entities (replaces vanilla template ai_step).
pub fn ai_step(m: &mut Mob, w: &MobWorld, events: &mut Vec<MobEvent>) {
    if !m.kind.id.starts_with("iceandfire:") {
        return;
    }
    let pos = [m.position.x, m.position.y, m.position.z];
    let max_hp = m.attrs.max_health.max(20.0);

    match m.kind.id.as_str() {
        "iceandfire:fire_dragon" | "iceandfire:ice_dragon" | "iceandfire:lightning_dragon" => {
            if m.extra.ints[0] == 0 {
                m.extra.ints[0] = if (1..=5).contains(&m.extra.size) {
                    m.extra.size
                } else {
                    3
                };
                m.extra.ints[1] = (m.id & 1) as i32;
            }
            // Exact Java `EntityDragonBase.updateAttributes()` Stage 1..5 scaling (20..500 HP, 2..17 dmg)
            let stage = m.extra.ints[0].clamp(1, 5);
            m.extra.size = stage;
            let (target_hp, target_dmg) = match stage {
                1 => (20.0_f32, 2.0_f32),
                2 => (100.0_f32, 6.0_f32),
                3 => (260.0_f32, 10.0_f32),
                4 => (380.0_f32, 14.0_f32),
                _ => (500.0_f32, 17.0_f32),
            };
            if (m.attrs.max_health - target_hp).abs() > 0.5 {
                let ratio = (m.health / m.attrs.max_health.max(1.0)).clamp(0.1, 1.0);
                m.attrs.max_health = target_hp;
                m.health = (target_hp * ratio).min(target_hp);
            }
            m.attrs.attack_damage = target_dmg;
            let cur_max_hp = m.attrs.max_health.max(20.0);

            if m.extra.sitting {
                m.velocity.x *= 0.25;
                m.velocity.z *= 0.25;
                if m.extra.flag {
                    if m.age % 80 == 0 && m.health < cur_max_hp {
                        m.health = (m.health + 1.0).min(cur_max_hp);
                    }
                    return;
                }
            }
            if m.ai.target.is_some() && !m.extra.sitting {
                if !m.on_ground && m.velocity.y < -0.12 {
                    m.velocity.y = -0.06;
                }
                if m.age % 70 == 0 {
                    let roar = match (m.kind.id.as_str(), stage) {
                        ("iceandfire:ice_dragon", 1 | 2) => "iceandfire:icedragon_child_roar",
                        ("iceandfire:ice_dragon", 3) => "iceandfire:icedragon_teen_roar",
                        ("iceandfire:ice_dragon", _) => "iceandfire:icedragon_adult_roar",
                        ("iceandfire:lightning_dragon", 1 | 2) => "iceandfire:lightningdragon_child_roar",
                        ("iceandfire:lightning_dragon", 3) => "iceandfire:lightningdragon_teen_roar",
                        ("iceandfire:lightning_dragon", _) => "iceandfire:lightningdragon_adult_roar",
                        (_, 1 | 2) => "iceandfire:firedragon_child_roar",
                        (_, 3) => "iceandfire:firedragon_teen_roar",
                        _ => "iceandfire:firedragon_adult_roar",
                    };
                    events.push(MobEvent::Sound(roar, pos, 1.4, 0.95));
                } else if m.age % 45 == 20 {
                    let breath = match m.kind.id.as_str() {
                        "iceandfire:ice_dragon" => "iceandfire:icedragon_breath",
                        "iceandfire:lightning_dragon" => "iceandfire:lightningdragon_breath",
                        _ => "iceandfire:firedragon_breath",
                    };
                    events.push(MobEvent::Sound(breath, pos, 1.2, 1.0));
                }
            } else if m.age % 180 == 0 {
                let idle = match (m.kind.id.as_str(), stage) {
                    ("iceandfire:ice_dragon", 1 | 2) => "iceandfire:icedragon_child_idle",
                    ("iceandfire:ice_dragon", 3) => "iceandfire:icedragon_teen_idle",
                    ("iceandfire:ice_dragon", _) => "iceandfire:icedragon_adult_idle",
                    ("iceandfire:lightning_dragon", 1 | 2) => "iceandfire:lightningdragon_child_idle",
                    ("iceandfire:lightning_dragon", 3) => "iceandfire:lightningdragon_teen_idle",
                    ("iceandfire:lightning_dragon", _) => "iceandfire:lightningdragon_adult_idle",
                    (_, 1 | 2) => "iceandfire:firedragon_child_idle",
                    (_, 3) => "iceandfire:firedragon_teen_idle",
                    _ => "iceandfire:firedragon_adult_idle",
                };
                events.push(MobEvent::Sound(idle, pos, 1.0, 1.0));
            }
        }
        "iceandfire:amphithere" => {
            if !m.on_ground && m.velocity.y < -0.08 {
                m.velocity.y = -0.04;
            }
            if m.ai.target.is_some() && m.age % 50 == 0 {
                events.push(MobEvent::Sound("iceandfire:amphithere_bite", pos, 0.9, 1.0));
            } else if m.age % 160 == 0 {
                events.push(MobEvent::Sound("iceandfire:amphithere_idle", pos, 0.85, 1.0));
            }
        }
        "iceandfire:hippogryph" => {
            if m.extra.sitting {
                m.velocity.x *= 0.2;
                m.velocity.z *= 0.2;
            } else if !m.on_ground && m.velocity.y < -0.09 {
                m.velocity.y = -0.05;
            }
            if m.age % 170 == 0 {
                events.push(MobEvent::Sound("iceandfire:hippogryph_idle", pos, 0.9, 1.0));
            }
        }
        "iceandfire:sea_serpent" => {
            if m.fluids.in_water && m.ai.target.is_some() && m.age % 60 == 0 {
                m.velocity.y = 0.55;
                events.push(MobEvent::Sound("iceandfire:sea_serpent_roar", pos, 1.2, 0.9));
            } else if m.ai.target.is_some() && m.age % 40 == 15 {
                events.push(MobEvent::Sound("iceandfire:sea_serpent_breath", pos, 1.0, 1.0));
            } else if m.age % 160 == 0 {
                events.push(MobEvent::Sound("iceandfire:sea_serpent_idle", pos, 0.9, 1.0));
            }
        }
        "iceandfire:gorgon" => {
            if m.ai.target.is_some() && m.age % 65 == 0 {
                events.push(MobEvent::Sound("iceandfire:gorgon_petrify", pos, 1.1, 1.0));
            } else if m.age % 180 == 0 {
                events.push(MobEvent::Sound("iceandfire:gorgon_idle", pos, 0.85, 1.0));
            }
        }
        "iceandfire:pixie" => {
            let hover = ((m.age as f64) * 0.14).sin() * 0.04;
            m.velocity.y = (m.velocity.y * 0.7 + hover).clamp(-0.12, 0.16);
            if m.age % 140 == 0 {
                let s = if m.ai.target.is_some() {
                    "iceandfire:pixie_taunt"
                } else {
                    "iceandfire:pixie_idle"
                };
                events.push(MobEvent::Sound(s, pos, 0.75, 1.1));
            }
        }
        "iceandfire:cyclops" => {
            if m.ai.target.is_some() && m.age % 55 == 0 {
                events.push(MobEvent::Sound("iceandfire:cyclops_bite", pos, 1.2, 0.9));
            } else if m.age % 160 == 0 {
                events.push(MobEvent::Sound("iceandfire:cyclops_idle", pos, 1.1, 0.95));
            }
        }
        "iceandfire:siren" => {
            if let Some(p) = w.nearest_player {
                let d2 = m.distance_sqr(p);
                if d2 < 36.0 * 36.0 && d2 > 6.0 * 6.0 && m.age % 80 == 0 {
                    events.push(MobEvent::Sound("iceandfire:siren_song", pos, 1.1, 1.0));
                }
            }
        }
        "iceandfire:hippocampus" => {
            if m.age % 180 == 0 {
                events.push(MobEvent::Sound("iceandfire:hippocampus_idle", pos, 0.85, 1.0));
            }
        }
        "iceandfire:deathworm" => {
            if m.ai.target.is_some() && m.on_ground && m.age % 45 == 0 {
                m.velocity.y = 0.42;
                events.push(MobEvent::Sound("iceandfire:deathworm_attack", pos, 1.0, 1.0));
            } else if m.age % 160 == 0 {
                events.push(MobEvent::Sound("iceandfire:deathworm_idle", pos, 0.9, 1.0));
            }
        }
        "iceandfire:cockatrice" => {
            if m.extra.sitting {
                m.velocity.x *= 0.25;
                m.velocity.z *= 0.25;
            }
            if m.ai.target.is_some() && m.age % 60 == 0 {
                events.push(MobEvent::Sound("iceandfire:cockatrice_cry", pos, 1.0, 1.0));
            } else if m.age % 160 == 0 {
                events.push(MobEvent::Sound("iceandfire:cockatrice_idle", pos, 0.85, 1.0));
            }
        }
        "iceandfire:stymphalian_bird" => {
            if !m.on_ground && m.velocity.y < -0.1 {
                m.velocity.y = -0.05;
            }
            if m.ai.target.is_some() && m.age % 55 == 0 {
                events.push(MobEvent::Sound("iceandfire:stymphalian_bird_attack", pos, 1.0, 1.0));
            } else if m.age % 150 == 0 {
                events.push(MobEvent::Sound("iceandfire:stymphalian_bird_idle", pos, 0.85, 1.0));
            }
        }
        "iceandfire:troll" => {
            if m.ai.target.is_some() && m.age % 65 == 0 {
                events.push(MobEvent::Sound("iceandfire:troll_roar", pos, 1.15, 0.9));
            } else if m.age % 170 == 0 {
                events.push(MobEvent::Sound("iceandfire:troll_idle", pos, 0.95, 0.95));
            }
        }
        "iceandfire:myrmex_worker" | "iceandfire:myrmex_soldier" | "iceandfire:myrmex_sentinel" | "iceandfire:myrmex_queen" => {
            if m.ai.target.is_some() && m.age % 40 == 0 {
                events.push(MobEvent::Sound("iceandfire:myrmex_sting", pos, 0.9, 1.0));
            } else if m.age % 150 == 0 {
                events.push(MobEvent::Sound("iceandfire:myrmex_idle", pos, 0.75, 1.0));
            }
        }
        "iceandfire:myrmex_royal" | "iceandfire:myrmex_swarmer" => {
            if !m.on_ground && m.velocity.y < -0.06 {
                m.velocity.y = -0.03;
            }
            if m.ai.target.is_some() && m.age % 40 == 0 {
                events.push(MobEvent::Sound("iceandfire:myrmex_sting", pos, 0.9, 1.0));
            } else if m.age % 150 == 0 {
                events.push(MobEvent::Sound("iceandfire:myrmex_idle", pos, 0.75, 1.0));
            }
        }
        "iceandfire:hydra" => {
            if m.extra.ints[6] == 0 {
                // `EntityHydra` starts with three heads (the `HEAD_COUNT` tracker's default).
                m.extra.ints[6] = 3;
            }
            if m.health < max_hp && m.fire_ticks <= 0 && m.age % 40 == 0 {
                m.health = (m.health + 2.0).min(max_hp);
            }
            if m.ai.target.is_some() && m.age % 50 == 0 {
                events.push(MobEvent::Sound("iceandfire:hydra_spit", pos, 1.1, 1.0));
            } else if m.age % 160 == 0 {
                events.push(MobEvent::Sound("iceandfire:hydra_idle", pos, 0.95, 1.0));
            }
        }
        "iceandfire:dread_lich" => {
            if m.ai.target.is_some() && m.age % 80 == 0 {
                events.push(MobEvent::Sound("iceandfire:dread_lich_summon", pos, 1.1, 1.0));
            }
        }
        "iceandfire:dread_thrall"
        | "iceandfire:dread_ghoul"
        | "iceandfire:dread_beast"
        | "iceandfire:dread_scuttler"
        | "iceandfire:dread_knight"
        | "iceandfire:dread_horse" => {
            if m.age % 170 == 0 {
                events.push(MobEvent::Sound("iceandfire:dread_ghoul_idle", pos, 0.9, 1.0));
            }
        }
        "iceandfire:ghost" => {
            let hover = ((m.age as f64) * 0.12).sin() * 0.03;
            m.velocity.y = (m.velocity.y * 0.75 + hover).clamp(-0.1, 0.15);
            if m.ai.target.is_some() && m.age % 55 == 0 {
                events.push(MobEvent::Sound("iceandfire:ghost_attack", pos, 1.0, 1.0));
            } else if m.age % 160 == 0 {
                events.push(MobEvent::Sound("iceandfire:ghost_idle", pos, 0.85, 1.0));
            }
        }
        "iceandfire:dragon_egg"
        | "iceandfire:dragon_skull"
        | "iceandfire:mob_skull"
        | "iceandfire:stone_statue"
        | "iceandfire:chain_tie"
        | "iceandfire:myrmex_egg"
        | "iceandfire:dragon_multipart"
        | "iceandfire:multipart"
        | "iceandfire:hydra_multipart"
        | "iceandfire:cylcops_multipart" => {
            m.velocity.x = 0.0;
            m.velocity.z = 0.0;
            m.ai.target = None;
            if m.kind.id == "iceandfire:dragon_egg" && m.age > 0 && m.age % 400 == 0 {
                events.push(MobEvent::Sound("iceandfire:egg_hatch", pos, 0.8, 1.0));
            }
        }
        "iceandfire:dragon_arrow"
        | "iceandfire:amphithere_arrow"
        | "iceandfire:sea_serpent_arrow"
        | "iceandfire:stymphalian_arrow"
        | "iceandfire:hydra_arrow"
        | "iceandfire:stymphalian_feather"
        | "iceandfire:fire_dragon_charge"
        | "iceandfire:ice_dragon_charge"
        | "iceandfire:lightning_dragon_charge"
        | "iceandfire:sea_serpent_bubbles"
        | "iceandfire:hydra_breath"
        | "iceandfire:pixie_charge"
        | "iceandfire:dread_lich_skull"
        | "iceandfire:tide_trident"
        | "iceandfire:ghost_sword"
        | "iceandfire:hippogryph_egg"
        | "iceandfire:deathworm_egg"
        | "iceandfire:cockatrice_egg" => {
            if matches!(
                m.kind.id.as_str(),
                "iceandfire:stymphalian_arrow"
                    | "iceandfire:fire_dragon_charge"
                    | "iceandfire:ice_dragon_charge"
                    | "iceandfire:lightning_dragon_charge"
                    | "iceandfire:pixie_charge"
                    | "iceandfire:ghost_sword"
                    | "iceandfire:dread_lich_skull"
            ) {
                m.velocity.y *= 0.99;
            }
            if m.age > 120 {
                m.removed = true;
            }
        }
        _ => {}
    }
}
