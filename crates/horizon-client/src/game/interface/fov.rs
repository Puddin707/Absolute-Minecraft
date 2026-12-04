//! Field of view (`Camera.tickFov`, `calculateFov`,
//! `AbstractClientPlayer.getFieldOfViewModifier`), view and hurt bobbing
//! (`GameRenderer.bobHurt`, `bobView`), the portal and Nausea spin
//! (`GameRenderer.renderLevel`) and the spyglass (`SpyglassItem`,
//! `Hud.extractSpyglassOverlay`). The arithmetic is `horizon_client::camera`.
use super::Game;
use horizon_core::position::BlockPos;

pub(super) fn camera_effects_enabled(title: bool, studio_freecam: bool) -> bool {
    !title && !studio_freecam
}

pub(super) fn studio_draws_hand(studio_freecam: bool, ordinary_hand_visible: bool) -> bool {
    !studio_freecam && ordinary_hand_visible
}
use horizon_client::{
    camera::{
        BobState, CameraFluid, FovPlayer, HurtBob, UseItem, bob_matrix, field_of_view_modifier,
        lerp, spinning_effect_matrix,
    },
    fog::{FogType, fog_type},
    hud::HudBatch,
    hud_layout, hud_overlays,
};
use std::sync::{OnceLock, PoisonError, RwLock};

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ItemFovPhase {
    PreEffectScale,
    PostEffectScale,
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub(crate) enum ItemFovMatcher {
    Exact(&'static str),
    Prefix(&'static str),
    Suffix(&'static str),
    Predicate(fn(&str) -> bool),
}

impl ItemFovMatcher {
    pub(crate) fn matches(self, item_id: &str) -> bool {
        match self {
            Self::Exact(id) => item_id == id,
            Self::Prefix(prefix) => item_id.starts_with(prefix),
            Self::Suffix(suffix) => item_id.ends_with(suffix),
            Self::Predicate(pred) => pred(item_id),
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct ItemFovContext<'a> {
    pub item_id: &'a str,
    pub elapsed_ticks: u32,
    pub use_duration: i32,
    pub remaining_ticks: i32,
    pub first_person: bool,
    pub fov_effect_scale: f32,
}

pub(crate) type ItemFovHookFn = fn(&ItemFovContext<'_>, f32) -> f32;

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub(crate) struct ItemFovEntry {
    pub matcher: ItemFovMatcher,
    pub phase: ItemFovPhase,
    pub hook: ItemFovHookFn,
}

#[allow(dead_code)]
#[derive(Default)]
pub(crate) struct ItemFovRegistry {
    entries: Vec<ItemFovEntry>,
}

fn is_waystones_warp_stone(item_id: &str) -> bool {
    item_id == "waystones:warp_stone"
        || (item_id.starts_with("waystones:") && item_id.ends_with("_warp_stone"))
}

pub(crate) fn bow_draw_fov_modifier(ctx: &ItemFovContext<'_>, raw: f32) -> f32 {
    let scale = (ctx.elapsed_ticks as f32 / 20.0).min(1.0);
    raw * (1.0 - scale * scale * 0.15)
}

pub(crate) fn waystone_charge_fov_modifier(ctx: &ItemFovContext<'_>, _modifier: f32) -> f32 {
    let denom = if ctx.use_duration > 0 {
        ctx.use_duration as f32
    } else {
        32.0
    };
    ((ctx.remaining_ticks.max(0) as f32 / denom) * 2.0).clamp(0.1, 1.5)
}

impl ItemFovRegistry {
    pub(crate) fn with_builtins() -> Self {
        let mut reg = Self::default();
        reg.register(
            ItemFovMatcher::Exact("ec_ad:rib_bow"),
            ItemFovPhase::PreEffectScale,
            bow_draw_fov_modifier,
        );
        reg.register(
            ItemFovMatcher::Exact("ec_ad:sculk_bow"),
            ItemFovPhase::PreEffectScale,
            bow_draw_fov_modifier,
        );
        reg.register(
            ItemFovMatcher::Predicate(is_waystones_warp_stone),
            ItemFovPhase::PostEffectScale,
            waystone_charge_fov_modifier,
        );
        reg.register(
            ItemFovMatcher::Exact("waystones:bound_scroll"),
            ItemFovPhase::PostEffectScale,
            waystone_charge_fov_modifier,
        );
        reg.register(
            ItemFovMatcher::Exact("waystones:return_scroll"),
            ItemFovPhase::PostEffectScale,
            waystone_charge_fov_modifier,
        );
        reg
    }

    pub(crate) fn register(
        &mut self,
        matcher: ItemFovMatcher,
        phase: ItemFovPhase,
        hook: ItemFovHookFn,
    ) {
        self.entries.push(ItemFovEntry {
            matcher,
            phase,
            hook,
        });
    }

    pub(crate) fn has_pre_match(&self, item_id: &str) -> bool {
        self.entries
            .iter()
            .any(|e| e.phase == ItemFovPhase::PreEffectScale && e.matcher.matches(item_id))
    }

    pub(crate) fn apply_pre(&self, ctx: &ItemFovContext<'_>, mut raw: f32) -> f32 {
        for entry in &self.entries {
            if entry.phase == ItemFovPhase::PreEffectScale && entry.matcher.matches(ctx.item_id) {
                raw = (entry.hook)(ctx, raw);
            }
        }
        raw
    }

    pub(crate) fn apply_post(&self, ctx: &ItemFovContext<'_>, mut modifier: f32) -> f32 {
        for entry in &self.entries {
            if entry.phase == ItemFovPhase::PostEffectScale && entry.matcher.matches(ctx.item_id) {
                modifier = (entry.hook)(ctx, modifier);
            }
        }
        modifier
    }
}

static ITEM_FOV_REGISTRY: OnceLock<RwLock<ItemFovRegistry>> = OnceLock::new();

fn item_fov_registry() -> &'static RwLock<ItemFovRegistry> {
    ITEM_FOV_REGISTRY.get_or_init(|| RwLock::new(ItemFovRegistry::with_builtins()))
}

#[allow(dead_code)]
pub(crate) fn register_item_fov_modifier(
    matcher: ItemFovMatcher,
    phase: ItemFovPhase,
    hook: ItemFovHookFn,
) {
    let mut reg = item_fov_registry()
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    reg.register(matcher, phase, hook);
}

fn compute_base_fov_modifier(
    player: &FovPlayer,
    active: Option<&ItemFovContext<'_>>,
    first_person: bool,
    effect: f32,
    registry: &ItemFovRegistry,
) -> f32 {
    if matches!(player.using, Some((UseItem::Spyglass, _))) && first_person {
        let base = field_of_view_modifier(player, true, effect);
        return match active {
            Some(ctx) => registry.apply_post(ctx, base),
            None => base,
        };
    }
    let Some(ctx) = active else {
        return field_of_view_modifier(player, first_person, effect);
    };
    let base = if registry.has_pre_match(ctx.item_id) {
        let raw = field_of_view_modifier(player, first_person, 1.0);
        let raw = registry.apply_pre(ctx, raw);
        lerp(effect, 1.0, raw)
    } else {
        field_of_view_modifier(player, first_person, effect)
    };
    registry.apply_post(ctx, base)
}

fn valid_fov_modifier(modifier: f32, fallback: f32) -> f32 {
    if modifier.is_finite() && (0.01..=10.0).contains(&modifier) {
        modifier
    } else {
        fallback
    }
}

impl Game<'_> {
    /// `Player.isScoping`: using a spyglass.
    pub(super) fn scoping(&self) -> bool {
        self.using
            .and_then(|(slot, _)| self.stack_in(slot))
            .is_some_and(|s| &*s.item == "minecraft:spyglass")
    }
    /// `options.fovEffectScale`.
    pub(super) fn fov_effect_scale(&self) -> f32 {
        self.settings.file.double("fovEffectScale") as f32
    }
    /// `options.screenEffectScale` (Distortion Effects).
    pub(super) fn screen_effect_scale(&self) -> f32 {
        self.settings.file.double("screenEffectScale") as f32
    }
    /// `LocalPlayer.getEffectBlendFactor(NAUSEA, partial)`: 0 without the effect.
    pub(super) fn nausea_blend(&self, partial: f32) -> f32 {
        if self.potions.effects.get("nausea").is_none() {
            return 0.0;
        }
        let fx = &self.screen_fx;
        fx.o_nausea + partial * (fx.nausea - fx.o_nausea)
    }
    /// The spin `GameRenderer.renderLevel` multiplies into the level's
    /// projection: the larger of the portal and Nausea intensities, scaled by
    /// Distortion Effects squared, turning by `LocalPlayer.getSpinningEffectAngle`.
    pub(super) fn spinning_matrix(&self, partial: f32) -> glam::Mat4 {
        let fx = &self.screen_fx;
        let portal = fx.o_portal + partial * (fx.portal - fx.o_portal);
        let scale = self.screen_effect_scale();
        let intensity = portal.max(self.nausea_blend(partial)) * (scale * scale);
        spinning_effect_matrix(intensity, fx.spinning_time + partial * fx.spinning_speed)
    }
    /// What `AbstractClientPlayer.getFieldOfViewModifier` reads.
    fn fov_player(&self) -> Option<FovPlayer> {
        let p = self.player.as_ref()?;
        let using = self.using.and_then(|(slot, ticks)| {
            let stack = self.stack_in(slot)?;
            let item = match &*stack.item {
                "minecraft:bow" => UseItem::Bow,
                "minecraft:spyglass" => UseItem::Spyglass,
                _ => UseItem::Other,
            };
            Some((item, ticks as i32))
        });
        Some(FovPlayer {
            flying: p.flying,
            walking_speed: self.remote_walking_speed(),
            // Player.aiStep keeps `speed` as the float movement speed attribute.
            movement_speed: f64::from(p.speed),
            using,
        })
    }
    fn active_fov_item(
        &self,
        first_person: bool,
        fov_effect_scale: f32,
    ) -> Option<ItemFovContext<'_>> {
        let (slot, elapsed_ticks) = self.using?;
        let stack = self.stack_in(slot)?;
        let remaining_ticks = self.use_duration.saturating_sub_unsigned(elapsed_ticks);
        Some(ItemFovContext {
            item_id: &stack.item,
            elapsed_ticks,
            use_duration: self.use_duration,
            remaining_ticks,
            first_person,
            fov_effect_scale,
        })
    }
    /// `Camera.tick`: the eye height and the field-of-view modifier ease
    /// halfway toward the player's each tick.
    pub(super) fn tick_fov(&mut self) {
        let first_person = self.camera_type.is_first_person();
        let effect = self.fov_effect_scale();
        let target = self.fov_player().map_or(1.0, |player| {
            let active = self.active_fov_item(first_person, effect);
            let base = {
                let reg = item_fov_registry()
                    .read()
                    .unwrap_or_else(PoisonError::into_inner);
                compute_base_fov_modifier(&player, active.as_ref(), first_person, effect, &reg)
            };
            let mut modifier = base;
            self.native_compute_fov_modifier(&player, base, &mut modifier);
            valid_fov_modifier(modifier, base)
        });
        let target = self.zoomed_fov_target(target);
        // A server's spectator camera on a mob or an armor stand: its eye
        // height. Its modifier stays 1 (another player's own modifier is not
        // modelled here); the zoom extra still narrows it.
        if let Some(e) = self.spectated_camera_snapshot() {
            self.view
                .tick(Some(e.eye_height), self.zoomed_fov_target(1.0));
            return;
        }
        let eye = self.player.as_ref().map(|p| {
            if self.sleeping.is_some() {
                0.2
            } else {
                p.dimensions.eye_height
            }
        });
        self.view.tick(eye, target);
    }
    /// The player's `deathTime` while dead or dying: whole ticks counted by
    /// `LivingEntity.tickDeath`, so `deathTime + partialTicks` in
    /// `Camera.extractRenderState` rises smoothly across frames.
    pub(super) fn death_time(&self) -> Option<i32> {
        let p = self.player.as_ref()?;
        p.health
            .dead_or_dying()
            .then(|| self.ui.death_time.min(i32::MAX as u32) as i32)
    }
    /// `Camera.getFluidInCamera` for the camera at `camera`, where the parts of each block it
    /// reads may answer the state the camera sees there (`state_at_viewpoint`). Both paths go
    /// through the replaceable `fog_type`.
    pub(super) fn camera_fog_type(&self, camera: [f64; 3]) -> FogType {
        let (world, facts, near) = (&self.world, self.res.facts(), self.near_plane());
        if !mod_api::__private::has_scoped_hook(mod_api::HookId::StateAtViewpoint) {
            return fog_type(world, facts, camera, &near, &|state, _| state);
        }
        let seen = |state, [x, y, z]: [i32; 3]| {
            if !super::api_values::block_state::block_listens(
                mod_api::HookId::StateAtViewpoint,
                state,
            ) {
                return state;
            }
            let mut seen = state;
            self.native_state_at_viewpoint(state, BlockPos::new(x, y, z), camera, &mut seen);
            seen
        };
        fog_type(world, facts, camera, &near, &seen)
    }
    /// The fluid at the camera, as `Camera.getFluidInCamera` reports it.
    pub(super) fn camera_fluid(&self, camera: [f64; 3]) -> CameraFluid {
        match self.camera_submersion(camera) {
            FogType::Water => CameraFluid::Water,
            FogType::Lava => CameraFluid::Lava,
            FogType::PowderSnow => CameraFluid::PowderSnow,
            FogType::Atmospheric => CameraFluid::None,
        }
    }
    /// `Camera.calculateFov` with `modifyFovBasedOnDeathOrFluid`.
    pub(super) fn fov_degrees(&self, partial: f32, camera: [f64; 3]) -> f32 {
        if self.studio.flying() {
            return self.studio.freecam.fov.clamp(1.0, 179.0);
        }
        let fov = self.view.calculate_fov(
            partial,
            self.settings.fov as i32,
            self.fov_effect_scale(),
            self.death_time(),
            self.camera_fluid(camera),
            false,
        );
        let vanilla = self.zoomed_fov_degrees(fov);
        let mut degrees = vanilla;
        self.native_compute_fov(partial, camera, &mut degrees);
        if degrees.is_finite() && (1.0..=179.0).contains(&degrees) {
            degrees
        } else {
            vanilla
        }
    }
    /// How many times the view is magnified right now: the player's field of
    /// view over the one actually in use, and 1 when nothing is zooming.
    ///
    /// Reads the result rather than any one zoom, so it covers all three:
    /// the spyglass (`AbstractClientPlayer.getFieldOfViewModifier`'s tenth
    /// while `isScoping`), the zoom mod (`native_zoom`) and any mod that
    /// narrows the field of view through `native_compute_fov`.
    pub(super) fn zoom_magnification(&self, camera: [f64; 3]) -> f32 {
        let now = self.fov_degrees(1.0, camera);
        let base = self.settings.fov.clamp(1.0, 179.0);
        if now.is_finite() && now > 0.5 {
            (base / now).max(1.0)
        } else {
            1.0
        }
    }
    /// What far terrain should plan for a zoomed view, or `None` when the
    /// `lodZoomDetail` extra is off or nothing is zooming (`lod::ZoomAim`).
    pub(super) fn lod_aim(&self, camera: [f64; 3]) -> Option<horizon_client::lod::ZoomAim> {
        if !self.settings.extras.lod_zoom_detail {
            return None;
        }
        horizon_client::lod::ZoomAim::new(
            self.yaw,
            self.fov_degrees(1.0, camera),
            self.zoom_magnification(camera),
        )
    }
    /// `Camera.calculateHudFov`: the first-person hand's field of view.
    pub(super) fn hud_fov_degrees(&self, partial: f32, camera: [f64; 3]) -> f32 {
        self.view.calculate_hud_fov(
            partial,
            self.fov_effect_scale(),
            self.death_time(),
            self.camera_fluid(camera),
        )
    }
    /// The pose `GameRenderer.renderLevel` multiplies into the projection:
    /// `bobHurt`, then `bobView` with the View Bobbing option.
    pub(super) fn bob_matrix(&self, partial: f32) -> glam::Mat4 {
        let Some(p) = self.player.as_ref() else {
            return glam::Mat4::IDENTITY;
        };
        let hurt = &p.health.hurt;
        let state = BobState {
            living: Some(HurtBob {
                hurt_time: p.health.hurt_animation_time as f32 - partial,
                hurt_duration: hurt.hurt_duration,
                hurt_dir: p.health.hurt_dir,
                death_time: self.death_time().map(|t| t as f32 + partial),
            }),
            player: Some((
                self.avatar.backwards_interpolated_walk_distance(partial),
                self.avatar.interpolated_bob(partial),
            )),
        };
        let tilt = self.settings.file.double("damageTiltStrength");
        glam::Mat4::from_cols_array(&bob_matrix(&state, tilt, self.settings.view_bobbing).m)
            * self.native_shake_matrix(partial)
    }
    /// `AbstractClientPlayer.tick` and `aiStep` (`ClientAvatarState.tick`,
    /// `updateBob`), `rideTick`'s `resetBob` and `LocalPlayer.move`'s walked
    /// distance, after the player's movement this tick. `before` is the
    /// ground state, velocity and position at the start of the tick.
    pub(super) fn tick_avatar(&mut self, before: (bool, [f64; 3], [f64; 3]), riding: bool) {
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let (ground, velocity, start) = before;
        let swimming = p.pose == horizon_client::pose::Pose::Swimming;
        let alive = !p.health.dead_or_dying();
        let (dx, dz) = (
            (p.position.x - start[0]) as f32,
            (p.position.z - start[2]) as f32,
        );
        self.avatar.tick(start);
        self.avatar
            .update_bob(ground && alive && !swimming, velocity);
        if riding {
            self.avatar.reset_bob();
        } else {
            self.avatar.add_walked(dx, dz);
        }
    }
    /// `SpyglassItem.use`: the sound, then start scoping (a mod's `Start`
    /// may refuse that, not the sound).
    pub(super) fn use_spyglass(&mut self) {
        // Player.playSound: at the feet (getY), not the eyes.
        let at = self
            .player
            .as_ref()
            .map(|p| [p.position.x, p.position.y, p.position.z]);
        self.audio.play("minecraft:item.spyglass.use", at, 1.0, 1.0);
        self.award_stat("used", "minecraft:spyglass", 1);
        self.start_using_item();
    }
    /// `SpyglassItem.releaseUsing` / `finishUsingItem` (after 1200 ticks).
    pub(super) fn stop_spyglass(&mut self) {
        let at = self.eye_position();
        self.audio
            .play("minecraft:item.spyglass.stop_using", at, 1.0, 1.0);
    }
    /// `Hud.extractCameraOverlays`: the spyglass scope, its size easing
    /// towards 1.125 by half the frame's game ticks and reset to 0.5 while
    /// not scoping in first person.
    pub(super) fn draw_spyglass(&mut self, batch: &mut HudBatch) {
        self.scope_scale += 0.5 * self.frame_ticks * (1.125 - self.scope_scale);
        if !self.camera_type.is_first_person() {
            return;
        }
        if !self.scoping() {
            self.scope_scale = 0.5;
            return;
        }
        let draws =
            hud_overlays::spyglass(batch.width as i32, batch.height as i32, self.scope_scale);
        hud_layout::paint(batch, &self.gui.atlas, &draws);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ItemFovContext, ItemFovMatcher, ItemFovPhase, ItemFovRegistry, camera_effects_enabled,
        compute_base_fov_modifier, register_item_fov_modifier, studio_draws_hand,
        valid_fov_modifier,
    };
    use horizon_client::camera::{FovPlayer, UseItem, field_of_view_modifier};

    fn test_player(using: Option<(UseItem, i32)>) -> FovPlayer {
        FovPlayer {
            flying: false,
            walking_speed: 0.1,
            movement_speed: 0.1,
            using,
        }
    }

    #[test]
    fn modifier_validation() {
        assert_eq!(valid_fov_modifier(0.5, 1.0), 0.5);
        for value in [f32::NAN, f32::INFINITY, 0.0, 10.1] {
            assert_eq!(valid_fov_modifier(value, 1.0), 1.0);
        }
    }

    #[test]
    fn freecam_uses_unshaken_camera_and_player_view_keeps_hands() {
        assert!(!camera_effects_enabled(false, true));
        assert!(camera_effects_enabled(false, false));
        assert!(!camera_effects_enabled(true, false));
        assert!(studio_draws_hand(false, true));
        assert!(!studio_draws_hand(true, true));
        assert!(!studio_draws_hand(false, false));
    }

    #[test]
    fn custom_bows_match_vanilla_bow_draw_across_ticks_and_effect_scale() {
        let reg = ItemFovRegistry::with_builtins();
        for item_id in ["ec_ad:rib_bow", "ec_ad:sculk_bow"] {
            for ticks in [0u32, 10, 20, 40] {
                for effect in [0.0f32, 0.5, 1.0] {
                    let vanilla_player = test_player(Some((UseItem::Bow, ticks as i32)));
                    let expected = field_of_view_modifier(&vanilla_player, true, effect);

                    let mod_player = test_player(Some((UseItem::Other, ticks as i32)));
                    let ctx = ItemFovContext {
                        item_id,
                        elapsed_ticks: ticks,
                        use_duration: 72_000,
                        remaining_ticks: 72_000 - ticks as i32,
                        first_person: true,
                        fov_effect_scale: effect,
                    };
                    let got =
                        compute_base_fov_modifier(&mod_player, Some(&ctx), true, effect, &reg);
                    assert!(
                        (got - expected).abs() < 1.0e-6,
                        "{item_id} ticks={ticks} effect={effect}: got {got} != expected {expected}"
                    );
                }
            }
        }
    }

    #[test]
    fn waystones_charge_fov_progression_and_clamping() {
        let reg = ItemFovRegistry::with_builtins();
        for item_id in [
            "waystones:warp_stone",
            "waystones:red_warp_stone",
            "waystones:bound_scroll",
            "waystones:return_scroll",
        ] {
            let player = test_player(Some((UseItem::Other, 0)));
            let cases = [(32, 1.5f32), (16, 1.0), (8, 0.5), (0, 0.1)];
            for (remaining, expected) in cases {
                let ctx = ItemFovContext {
                    item_id,
                    elapsed_ticks: (32 - remaining) as u32,
                    use_duration: 32,
                    remaining_ticks: remaining,
                    first_person: true,
                    fov_effect_scale: 0.0, // PostEffectScale overrides even when fovEffectScale is 0
                };
                let got = compute_base_fov_modifier(&player, Some(&ctx), true, 0.0, &reg);
                assert!(
                    (got - expected).abs() < 1.0e-6,
                    "{item_id} remaining={remaining}: got {got} != expected {expected}"
                );
                // Clamped floor >= 0.1 ensures valid_fov_modifier never falls back to 1.0.
                assert_eq!(valid_fov_modifier(got, 1.0), got);
            }
        }
    }

    #[test]
    fn custom_registry_hooks_and_non_matching_items() {
        fn pre_half(_ctx: &ItemFovContext<'_>, raw: f32) -> f32 {
            raw * 0.5
        }
        fn post_double(_ctx: &ItemFovContext<'_>, modifier: f32) -> f32 {
            modifier * 1.2
        }

        let mut reg = ItemFovRegistry::with_builtins();
        reg.register(
            ItemFovMatcher::Exact("testmod:pre_scope"),
            ItemFovPhase::PreEffectScale,
            pre_half,
        );
        reg.register(
            ItemFovMatcher::Prefix("testmod:post_"),
            ItemFovPhase::PostEffectScale,
            post_double,
        );

        let player = test_player(Some((UseItem::Other, 5)));
        let pre_ctx = ItemFovContext {
            item_id: "testmod:pre_scope",
            elapsed_ticks: 5,
            use_duration: 100,
            remaining_ticks: 95,
            first_person: true,
            fov_effect_scale: 0.5,
        };
        // PreEffectScale scales 1.0 -> 0.5, then lerp(0.5, 1.0, 0.5) = 0.75.
        assert!(
            (compute_base_fov_modifier(&player, Some(&pre_ctx), true, 0.5, &reg) - 0.75).abs()
                < 1.0e-6
        );

        let post_ctx = ItemFovContext {
            item_id: "testmod:post_horn",
            ..pre_ctx
        };
        assert!(
            (compute_base_fov_modifier(&player, Some(&post_ctx), true, 0.5, &reg) - 1.2).abs()
                < 1.0e-6
        );

        let plain_ctx = ItemFovContext {
            item_id: "minecraft:apple",
            ..pre_ctx
        };
        assert_eq!(
            compute_base_fov_modifier(&player, Some(&plain_ctx), true, 0.5, &reg),
            1.0
        );

        // Also exercise global registration helper on an isolated test id.
        register_item_fov_modifier(
            ItemFovMatcher::Suffix("_test_fov_lens"),
            ItemFovPhase::PostEffectScale,
            post_double,
        );
        let global_reg = super::item_fov_registry()
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let global_ctx = ItemFovContext {
            item_id: "testmod:magic_test_fov_lens",
            ..pre_ctx
        };
        assert!(
            (compute_base_fov_modifier(&player, Some(&global_ctx), true, 0.5, &global_reg) - 1.2)
                .abs()
                < 1.0e-6
        );
    }

    #[test]
    fn spyglass_in_first_person_skips_pre_effect_scale_and_ignores_effect_scale() {
        fn bad_pre(_ctx: &ItemFovContext<'_>, _raw: f32) -> f32 {
            0.99
        }
        let mut reg = ItemFovRegistry::with_builtins();
        reg.register(
            ItemFovMatcher::Exact("minecraft:spyglass"),
            ItemFovPhase::PreEffectScale,
            bad_pre,
        );

        let player = test_player(Some((UseItem::Spyglass, 5)));
        let ctx = ItemFovContext {
            item_id: "minecraft:spyglass",
            elapsed_ticks: 5,
            use_duration: 1200,
            remaining_ticks: 1195,
            first_person: true,
            fov_effect_scale: 0.0,
        };
        assert_eq!(
            compute_base_fov_modifier(&player, Some(&ctx), true, 0.0, &reg),
            0.1
        );
        // Third person does not zoom to 0.1.
        assert_eq!(
            compute_base_fov_modifier(&player, Some(&ctx), false, 1.0, &reg),
            0.99
        );
    }
}
