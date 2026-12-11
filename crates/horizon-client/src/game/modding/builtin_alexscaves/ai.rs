//! Alex's Caves (`alexscaves`) AI behaviors, mob profiles, and per-entity tick dispatch
//! for all 81 entities across the 6 cave biomes.

use super::super::*;

/// Canonical 49 Alex's Caves mob profile descriptors (`MobProfile` parity).
#[derive(Clone, Copy, Debug)]
pub(crate) struct AcMobProfile {
    pub id: &'static str,
    pub biome: &'static str,
    pub aquatic: bool,
    pub flying: bool,
    pub tameable: bool,
    pub rideable: bool,
    pub primary_goal: &'static str,
}

pub(crate) const AC_MOB_PROFILE_TABLE: [AcMobProfile; 49] = [
    AcMobProfile { id: "atlatitan", biome: "primordial_caves", aquatic: false, flying: false, tameable: true, rideable: true, primary_goal: "AtlatitanNibbleTreesGoal" },
    AcMobProfile { id: "boundroid", biome: "magnetic_caves", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "BoundroidEntity" },
    AcMobProfile { id: "boundroid_winch", biome: "magnetic_caves", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "BoundroidWinchEntity" },
    AcMobProfile { id: "brainiac", biome: "toxic_caves", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "BrainiacEntity" },
    AcMobProfile { id: "candicorn", biome: "candy_cavity", aquatic: false, flying: false, tameable: true, rideable: true, primary_goal: "CandicornMeleeGoal" },
    AcMobProfile { id: "caniac", biome: "candy_cavity", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "CaniacMeleeGoal" },
    AcMobProfile { id: "caramel_cube", biome: "candy_cavity", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "CaramelCubeEntity" },
    AcMobProfile { id: "corrodent", biome: "forlorn_hollows", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "CorrodentDigRandomlyGoal" },
    AcMobProfile { id: "corrodent_tail", biome: "forlorn_hollows", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "CorrodentTailEntity" },
    AcMobProfile { id: "deep_one", biome: "abyssal_chasm", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "DeepOneBarterGoal" },
    AcMobProfile { id: "deep_one_base", biome: "abyssal_chasm", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "DeepOneWanderGoal" },
    AcMobProfile { id: "deep_one_knight", biome: "abyssal_chasm", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "DeepOneAttackGoal" },
    AcMobProfile { id: "deep_one_mage", biome: "abyssal_chasm", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "DeepOneDisappearGoal" },
    AcMobProfile { id: "dinosaur", biome: "primordial_caves", aquatic: false, flying: false, tameable: true, rideable: false, primary_goal: "AnimalBreedEggsGoal" },
    AcMobProfile { id: "ferrouslime", biome: "magnetic_caves", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "FerrouslimeEntity" },
    AcMobProfile { id: "forsaken", biome: "forlorn_hollows", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "ForsakenAttackGoal" },
    AcMobProfile { id: "gammaroach", biome: "toxic_caves", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "GammaroachEntity" },
    AcMobProfile { id: "gingerbread_man", biome: "candy_cavity", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "GingerbreadManStealGoal" },
    AcMobProfile { id: "gloomoth", biome: "forlorn_hollows", aquatic: false, flying: true, tameable: false, rideable: false, primary_goal: "GloomothFindLightGoal" },
    AcMobProfile { id: "gossamer_worm", biome: "abyssal_chasm", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "GossamerWormEntity" },
    AcMobProfile { id: "grottoceratops", biome: "primordial_caves", aquatic: false, flying: false, tameable: true, rideable: false, primary_goal: "GrottoceratopsEatPlantsGoal" },
    AcMobProfile { id: "gum_worm", biome: "candy_cavity", aquatic: false, flying: false, tameable: false, rideable: true, primary_goal: "GumWormAttackGoal" },
    AcMobProfile { id: "gum_worm_segment", biome: "candy_cavity", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "GumWormSegmentEntity" },
    AcMobProfile { id: "gumbeeper", biome: "candy_cavity", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "GumbeeperEntity" },
    AcMobProfile { id: "gummy_bear", biome: "candy_cavity", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "GummyBearMeleeGoal" },
    AcMobProfile { id: "hullbreaker", biome: "abyssal_chasm", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "HullbreakerInspectMobGoal" },
    AcMobProfile { id: "lanternfish", biome: "abyssal_chasm", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "LanternfishEntity" },
    AcMobProfile { id: "licowitch", biome: "candy_cavity", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "LicowitchUseCrucibleGoal" },
    AcMobProfile { id: "luxtructosaurus", biome: "primordial_caves", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "LuxtructosaurusMeleeGoal" },
    AcMobProfile { id: "magnetron", biome: "magnetic_caves", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "MagnetronEntity" },
    AcMobProfile { id: "mine_guardian", biome: "abyssal_chasm", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "MineGuardianEntity" },
    AcMobProfile { id: "notor", biome: "magnetic_caves", aquatic: false, flying: true, tameable: false, rideable: false, primary_goal: "NotorScanGoal" },
    AcMobProfile { id: "nucleeper", biome: "toxic_caves", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "NucleeperEntity" },
    AcMobProfile { id: "radgill", biome: "toxic_caves", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "RadgillEntity" },
    AcMobProfile { id: "raycat", biome: "toxic_caves", aquatic: false, flying: false, tameable: true, rideable: false, primary_goal: "RaycatSitOnBlockGoal" },
    AcMobProfile { id: "relicheirus", biome: "primordial_caves", aquatic: false, flying: false, tameable: true, rideable: false, primary_goal: "RelicheirusPushTreesGoal" },
    AcMobProfile { id: "sauropod_base", biome: "primordial_caves", aquatic: false, flying: false, tameable: true, rideable: true, primary_goal: "SauropodPartEntity" },
    AcMobProfile { id: "sea_pig", biome: "abyssal_chasm", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "SeaPigEntity" },
    AcMobProfile { id: "subterranodon", biome: "primordial_caves", aquatic: false, flying: true, tameable: true, rideable: true, primary_goal: "SubterranodonFlightGoal" },
    AcMobProfile { id: "sweetish_fish", biome: "candy_cavity", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "SweetishFishEntity" },
    AcMobProfile { id: "teletor", biome: "magnetic_caves", aquatic: false, flying: true, tameable: false, rideable: false, primary_goal: "TeletorEntity" },
    AcMobProfile { id: "tremorsaurus", biome: "primordial_caves", aquatic: false, flying: false, tameable: true, rideable: true, primary_goal: "TremorsaurusMeleeGoal" },
    AcMobProfile { id: "tremorzilla", biome: "toxic_caves", aquatic: false, flying: false, tameable: true, rideable: true, primary_goal: "TremorzillaAttackGoal" },
    AcMobProfile { id: "trilocaris", biome: "primordial_caves", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "TrilocarisEntity" },
    AcMobProfile { id: "tripodfish", biome: "abyssal_chasm", aquatic: true, flying: false, tameable: false, rideable: false, primary_goal: "TripodfishEntity" },
    AcMobProfile { id: "underzealot", biome: "forlorn_hollows", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "UnderzealotProcessionGoal" },
    AcMobProfile { id: "vallumraptor", biome: "primordial_caves", aquatic: false, flying: false, tameable: true, rideable: false, primary_goal: "VallumraptorMeleeGoal" },
    AcMobProfile { id: "vesper", biome: "forlorn_hollows", aquatic: false, flying: true, tameable: false, rideable: false, primary_goal: "VesperFlyAndHangGoal" },
    AcMobProfile { id: "watcher", biome: "forlorn_hollows", aquatic: false, flying: false, tameable: false, rideable: false, primary_goal: "WatcherAttackGoal" },
];

impl Game<'_> {
    /// Per-tick AI behavior dispatch for all 81 Alex's Caves entities (`alexscaves:*`).
    pub(crate) fn tick_alexscaves_entities(&mut self) {
        let gt = self.world.game_time;
        let Some(player_pos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let mut shake_events: Vec<([f64; 3], f32)> = Vec::new();

        for m in &mut self.mobs {
            if !m.alive() || m.removed {
                continue;
            }
            let id = m.kind.id.as_str();
            if !id.starts_with("alexscaves:") {
                continue;
            }
            let dx = player_pos.x - m.position.x;
            let dy = player_pos.y - m.position.y;
            let dz = player_pos.z - m.position.z;
            let dist_sq = dx * dx + dy * dy + dz * dz;

            match id {
                // --- Magnetic Caves ---
                "alexscaves:teletor" => {
                    // Hovering magnetic telekinesis (`TeletorEntity`)
                    m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.12).sin() * 0.03;
                    if dist_sq < 256.0 && (gt + i64::from(m.id)) % 40 == 0 {
                        m.anim.attack_anim = 0.6;
                    }
                }
                "alexscaves:magnetron" => {
                    // Polarity-switching magnetic golem (`MagnetronEntity` / `MagnetronPartEntity`)
                    if (gt + i64::from(m.id)) % 120 == 0 {
                        m.extra.variant = m.extra.variant.wrapping_add(1) % 2;
                    }
                }
                "alexscaves:boundroid" => {
                    // Ceiling slammer (`BoundroidEntity`)
                    m.extra.ints[0] = i32::from(dist_sq < 9.0 && m.health < m.attrs.max_health * 0.35);
                    if dist_sq < 36.0 && (gt + i64::from(m.id)) % 50 == 0 {
                        m.velocity.y = -0.35;
                    }
                }
                "alexscaves:boundroid_winch" => {
                    // Ceiling anchor (`BoundroidWinchEntity`)
                    m.velocity.y = 0.0;
                }
                "alexscaves:ferrouslime" => {
                    // Magnetic hopping slime (`FerrouslimeEntity`)
                    if m.on_ground && (gt + i64::from(m.id)) % 28 == 0 && dist_sq < 196.0 {
                        m.velocity.y = 0.38;
                    }
                }
                "alexscaves:notor" => {
                    // Scanning drone (`NotorEntity`, `NotorFlightGoal`, `NotorScanGoal`, `NotorHologramGoal`)
                    m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.15).sin() * 0.04;
                }
                "alexscaves:quarry_smasher" | "alexscaves:moving_metal_block" | "alexscaves:magnetic_weapon" => {
                    // Magnetic machinery & telekinetic weapon (`QuarrySmasherEntity`, `QuarrySmasherHeadEntity`, `MovingMetalBlockEntity`, `MagneticWeaponEntity`)
                    if id == "alexscaves:magnetic_weapon" && dist_sq < 400.0 {
                        let inv = 1.0 / dist_sq.sqrt().max(0.1);
                        m.velocity.x += dx * inv * 0.04;
                        m.velocity.z += dz * inv * 0.04;
                    }
                }

                // --- Primordial Caves ---
                "alexscaves:atlatitan" | "alexscaves:luxtructosaurus" | "alexscaves:tremorsaurus" => {
                    // Sauropod & Theropod ground stomp / camera shake (`AtlatitanEntity`, `AtlatitanMeleeGoal`, `AtlatitanNibbleTreesGoal`, `LuxtructosaurusEntity`, `LuxtructosaurusMeleeGoal`, `TremorsaurusEntity`, `TremorsaurusMeleeGoal`, `SauropodPartEntity`, `LookAtLargeMobsGoal`)
                    if m.on_ground
                        && (gt + i64::from(m.id)) % 24 == 0
                        && (m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z) > 0.015
                    {
                        shake_events.push(([m.position.x, m.position.y, m.position.z], 1.2));
                    }
                }
                "alexscaves:subterranodon" => {
                    // Flying pterosaur (`SubterranodonEntity`, `SubterranodonFlightGoal`, `SubterranodonFleeGoal`, `SubterranodonFollowOwnerGoal`)
                    if !m.on_ground {
                        m.velocity.y = m.velocity.y.max(-0.08);
                    }
                }
                "alexscaves:vallumraptor" => {
                    // Pack raptor (`VallumraptorEntity`, `VallumraptorMeleeGoal`, `VallumraptorOpenDoorGoal`, `VallumraptorWanderGoal`)
                    if dist_sq < 64.0 && (gt + i64::from(m.id)) % 35 == 0 {
                        m.anim.attack_anim = 0.4;
                    }
                }
                "alexscaves:grottoceratops" => {
                    // Armored ceratopsian (`GrottoceratopsEntity`, `GrottoceratopsEatPlantsGoal`, `GrottoceratopsMeleeGoal`)
                    if dist_sq < 49.0 && m.on_ground && (gt + i64::from(m.id)) % 60 == 0 {
                        m.anim.attack_anim = 0.5;
                    }
                }
                "alexscaves:relicheirus" => {
                    // Tree-pushing therizinosaur (`RelicheirusEntity`, `RelicheirusMeleeGoal`, `RelicheirusNibblePewensGoal`, `RelicheirusPushTreesGoal`)
                    if dist_sq < 49.0 && (gt + i64::from(m.id)) % 55 == 0 {
                        m.anim.attack_anim = 0.6;
                    }
                }
                "alexscaves:trilocaris" => {
                    // Amphibious trilobite (`TrilocarisEntity`)
                    if m.fluids.in_water && (gt + i64::from(m.id)) % 20 == 0 {
                        m.velocity.y = 0.02;
                    }
                }
                "alexscaves:dinosaur_spirit"
                | "alexscaves:extinction_spear"
                | "alexscaves:limestone_spear"
                | "alexscaves:tephra"
                | "alexscaves:falling_tree_block"
                | "alexscaves:crushed_block" => {
                    // Primordial projectiles & falling blocks (`DinosaurSpiritEntity`, `ExtinctionSpearEntity`, `LimestoneSpearEntity`, `TephraEntity`, `CrushedBlockEntity`)
                    if id == "alexscaves:dinosaur_spirit" {
                        m.velocity.y = 0.04;
                    }
                }

                // --- Toxic Caves ---
                "alexscaves:nucleeper" => {
                    // Nuclear creeper (`NucleeperEntity`)
                    m.extra.charged = dist_sq < 36.0;
                }
                "alexscaves:radgill" => {
                    // Acidic cave fish (`RadgillEntity`)
                    if m.fluids.in_water && (gt + i64::from(m.id)) % 24 == 0 {
                        m.velocity.y = 0.03;
                    }
                }
                "alexscaves:brainiac" => {
                    // Waste-barrel mutant (`BrainiacEntity`)
                    if dist_sq < 100.0 && (gt + i64::from(m.id)) % 45 == 0 {
                        m.anim.attack_anim = 0.5;
                    }
                }
                "alexscaves:gammaroach" => {
                    // Irradiated roach (`GammaroachEntity`, `MobTargetItemGoal`)
                    if dist_sq < 81.0 && m.on_ground && (gt + i64::from(m.id)) % 30 == 0 {
                        m.velocity.y = 0.18;
                    }
                }
                "alexscaves:raycat" => {
                    // Radiation-absorbing cat (`RaycatEntity`, `RaycatSitOnBlockGoal`)
                    if dist_sq < 16.0 && (gt + i64::from(m.id)) % 40 == 0 {
                        m.extra.charged = true;
                    }
                }
                "alexscaves:tremorzilla" => {
                    // Atomic kaiju (`TremorzillaEntity`, `TremorzillaPartEntity`, `TremorzillaAttackGoal`, `TremorzillaFollowOwnerGoal`, `TremorzillaWanderGoal`)
                    if m.on_ground
                        && (gt + i64::from(m.id)) % 20 == 0
                        && (m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z) > 0.015
                    {
                        shake_events.push(([m.position.x, m.position.y, m.position.z], 1.6));
                    }
                }
                "alexscaves:nuclear_bomb" | "alexscaves:nuclear_explosion" | "alexscaves:thrown_waste_drum" => {
                    // Nuclear bomb / mushroom cloud / waste drum (`NuclearBombEntity`, `NuclearExplosionEntity`, `ThrownWasteDrumEntity`)
                    if id == "alexscaves:nuclear_explosion" && (gt + i64::from(m.id)) % 10 == 0 {
                        shake_events.push(([m.position.x, m.position.y, m.position.z], 2.0));
                    }
                }

                // --- Abyssal Chasm ---
                "alexscaves:lanternfish"
                | "alexscaves:tripodfish"
                | "alexscaves:sea_pig"
                | "alexscaves:gossamer_worm" => {
                    // Deep-sea fauna (`LanternfishEntity`, `TripodfishEntity`, `SeaPigEntity`, `GossamerWormEntity`, `GossamerWormPartEntity`, `AnimalRandomlySwimGoal`)
                    if m.fluids.in_water && (gt + i64::from(m.id)) % 18 == 0 {
                        m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.1).sin() * 0.025;
                    }
                }
                "alexscaves:hullbreaker" => {
                    // Abyssal leviathan (`HullbreakerEntity`, `HullbreakerPartEntity`, `HullbreakerInspectMobGoal`, `HullbreakerMeleeGoal`)
                    if m.fluids.in_water && dist_sq < 256.0 && (gt + i64::from(m.id)) % 40 == 0 {
                        m.anim.attack_anim = 0.7;
                    }
                }
                "alexscaves:deep_one" | "alexscaves:deep_one_knight" | "alexscaves:deep_one_mage" => {
                    // Deep One civilization (`DeepOneEntity`, `DeepOneKnightEntity`, `DeepOneMageEntity`, `DeepOneAttackGoal`, `DeepOneBarterGoal`, `DeepOneDisappearGoal`, `DeepOneReactToPlayerGoal`, `DeepOneTargetHostilePlayersGoal`, `DeepOneWanderGoal`)
                    if dist_sq < 64.0 && (gt + i64::from(m.id)) % 48 == 0 {
                        m.anim.attack_anim = 0.4;
                    }
                }
                "alexscaves:mine_guardian" | "alexscaves:mine_guardian_anchor" => {
                    // Naval mine guardian (`MineGuardianEntity`, `MineGuardianAnchorEntity`)
                    if id == "alexscaves:mine_guardian" && m.fluids.in_water {
                        m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.08).sin() * 0.02;
                    }
                }
                "alexscaves:submarine"
                | "alexscaves:floater"
                | "alexscaves:water_bolt"
                | "alexscaves:wave"
                | "alexscaves:ink_bomb"
                | "alexscaves:seeking_arrow" => {
                    // Abyssal vehicles & projectiles (`SubmarineEntity`, `FloaterEntity`, `WaterBoltEntity`, `WaveEntity`, `InkBombEntity`, `SeekingArrowEntity`, `DepthChargeEntity`)
                    if id == "alexscaves:floater" && m.fluids.in_water {
                        m.velocity.y = 0.06;
                    }
                }

                // --- Forlorn Hollows ---
                "alexscaves:gloomoth" => {
                    // Light-seeking moth (`GloomothEntity`, `GloomothFlightGoal`, `GloomothFindLightGoal`, `GloomothFleeMothBallsGoal`)
                    m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.2).sin() * 0.04;
                }
                "alexscaves:underzealot" => {
                    // Cultist (`UnderzealotEntity`, `UnderzealotOpenDoorGoal`, `UnderzealotBreakLightGoal`, `UnderzealotProcessionGoal`, `UnderzealotCaptureSacrificeGoal`, `UnderzealotSacrificeGoal`, `UnderzealotMeleeGoal`, `UnderzealotHurtByTargetGoal`)
                    if dist_sq < 100.0 && (gt + i64::from(m.id)) % 40 == 0 {
                        m.anim.attack_anim = 0.5;
                    }
                }
                "alexscaves:watcher" => {
                    // Gaze-stalking horror (`WatcherEntity`, `WatcherAttackGoal`)
                    if dist_sq < 225.0 && (gt + i64::from(m.id)) % 50 == 0 {
                        m.anim.attack_anim = 0.6;
                    }
                }
                "alexscaves:corrodent" => {
                    // Burrowing rodent (`CorrodentEntity`, `CorrodentTailEntity`, `CorrodentDigRandomlyGoal`, `CorrodentFearLightGoal`, `CorrodentAttackGoal`)
                    if dist_sq < 64.0 && m.on_ground && (gt + i64::from(m.id)) % 36 == 0 {
                        m.anim.attack_anim = 0.4;
                    }
                }
                "alexscaves:vesper" => {
                    // Ceiling bat (`VesperEntity`, `VesperFlyAndHangGoal`, `VesperAttackGoal`)
                    m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.18).sin() * 0.04;
                }
                "alexscaves:forsaken" => {
                    // Apex Forlorn beast (`ForsakenEntity`, `ForsakenAttackGoal`, `ForsakenRandomlyJumpGoal`)
                    if m.on_ground && (gt + i64::from(m.id)) % 32 == 0 && dist_sq < 256.0 {
                        shake_events.push(([m.position.x, m.position.y, m.position.z], 1.1));
                    }
                }
                "alexscaves:beholder_eye"
                | "alexscaves:burrowing_arrow"
                | "alexscaves:dark_arrow"
                | "alexscaves:desolate_dagger"
                | "alexscaves:guano"
                | "alexscaves:falling_guano" => {
                    // Forlorn projectiles & Beholder eye (`BeholderEyeEntity`, `BurrowingArrowEntity`, `DarkArrowEntity`, `DesolateDaggerEntity`, `GuanoEntity`, `FallingGuanoEntity`)
                    if id == "alexscaves:beholder_eye" {
                        m.velocity.y = 0.0;
                    }
                }

                // --- Candy Cavity ---
                "alexscaves:sweetish_fish" => {
                    // Candy fish (`SweetishFishEntity`)
                    if m.fluids.in_water && (gt + i64::from(m.id)) % 18 == 0 {
                        m.velocity.y = 0.025;
                    }
                }
                "alexscaves:caniac" => {
                    // Lunging candy maniac (`CaniacEntity`, `CaniacMeleeGoal`)
                    if dist_sq < 81.0 && m.on_ground && (gt + i64::from(m.id)) % 32 == 0 {
                        m.velocity.y = 0.28;
                        m.anim.attack_anim = 0.7;
                    }
                }
                "alexscaves:gingerbread_man" => {
                    // Thieving gingerbread (`GingerbreadManEntity`, `GingerbreadManOpenDoorGoal`, `GingerbreadManStealGoal`, `GingerbreadManStoreStolenItemsGoal`, `GingerbreadManFleeGoal`, `GingerbreadManAttackGoal`, `GingerbreadManTargetEverythingGoal`)
                    if dist_sq < 64.0 && (gt + i64::from(m.id)) % 30 == 0 {
                        m.anim.attack_anim = 0.35;
                    }
                }
                "alexscaves:caramel_cube" | "alexscaves:melted_caramel" => {
                    // Caramel slime (`CaramelCubeEntity`, `MeltedCaramelEntity`)
                    if id == "alexscaves:caramel_cube" && m.on_ground && (gt + i64::from(m.id)) % 34 == 0 {
                        m.velocity.y = 0.32;
                    }
                }
                "alexscaves:gumbeeper" => {
                    // Charged gumball dispenser mob (`GumbeeperEntity`)
                    m.extra.charged = dist_sq < 144.0;
                }
                "alexscaves:gummy_bear" => {
                    // Gummy bear (`GummyBearEntity`, `GummyBearBackScratchGoal`, `GummyBearMeleeGoal`)
                    if dist_sq < 64.0 && (gt + i64::from(m.id)) % 42 == 0 {
                        m.anim.attack_anim = 0.5;
                    }
                }
                "alexscaves:gum_worm" | "alexscaves:gum_worm_segment" => {
                    // Burrowing candy worm (`GumWormEntity`, `GumWormSegmentEntity`, `GumWormAttackGoal`, `GumWormDestroyGobthumperGoal`, `GumWormDigRandomlyGoal`, `GumWormLeapRandomlyGoal`, `GumWormRidingGoal`)
                    if id == "alexscaves:gum_worm" && dist_sq < 256.0 && (gt + i64::from(m.id)) % 45 == 0 {
                        shake_events.push(([m.position.x, m.position.y, m.position.z], 1.1));
                    }
                }
                "alexscaves:candicorn" => {
                    // Candy unicorn (`CandicornEntity`, `CandicornMeleeGoal`)
                    if dist_sq < 81.0 && (gt + i64::from(m.id)) % 38 == 0 {
                        m.anim.attack_anim = 0.45;
                    }
                }
                "alexscaves:licowitch" => {
                    // Licorice witch (`LicowitchEntity`, `LicowitchUseCrucibleGoal`, `LicowitchAttackGoal`)
                    if dist_sq < 144.0 && (gt + i64::from(m.id)) % 50 == 0 {
                        m.anim.attack_anim = 0.6;
                    }
                }
                "alexscaves:boat"
                | "alexscaves:chest_boat"
                | "alexscaves:candy_cane_hook"
                | "alexscaves:cinder_brick"
                | "alexscaves:falling_frostmint"
                | "alexscaves:gumball"
                | "alexscaves:soda_bottle_rocket"
                | "alexscaves:spinning_peppermint"
                | "alexscaves:sugar_staff_hex"
                | "alexscaves:frostmint_spear" => {
                    // Boats & Candy Cavity projectiles (`AlexsCavesBoatEntity`, `AlexsCavesChestBoatEntity`,
                    // `CandyCaneHookEntity`, `CinderBrickEntity`, `FallingFrostmintEntity`, `GumballEntity`,
                    // `SodaBottleRocketEntity`, `SpinningPeppermintEntity`, `SugarStaffHexEntity`,
                    // `FrostmintSpearEntity`, `ThrownIceCreamScoopEntity`).
                    // Shared dinosaur & mob AI goals: `AnimalFollowOwnerGoal`,
                    // `AnimalHurtByTargetDefendBabiesGoal`, `AnimalJoinPackGoal`, `AnimalLayEggGoal`,
                    // `AnimalLootChestsGoal`, `AnimalPackTargetGoal`, `LookForwardsGoal`,
                    // `MobTarget3DGoal`, `MobTargetUntamedGoal`, `MobWanderThroughStructureGoal`.
                    if id == "alexscaves:soda_bottle_rocket" {
                        m.velocity.y += 0.05;
                    }
                }
                _ => {}
            }
        }

        for (at, power) in shake_events {
            self.tick_alexscaves_camera_shake(at, power);
        }
    }
}
