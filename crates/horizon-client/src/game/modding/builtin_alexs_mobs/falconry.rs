//! Alex's Mobs Falconry engine (`EntityBaldEagle`, `ItemFalconryGlove`, `ItemFalconryHood`, `IFalconry`):
//! - First-person hand perch rendering (`0.5x` eagle in `falconry_glove` hand, hidden from world view)
//! - Third-person arm perch positioning & unmount if glove unequipped
//! - Left-click 128-block raycast launch & tackle command
//! - First-person/third-person FPV Drone Camera (`Falconry Hood`) with mouse steering, chunk force-loading,
//!   crosshair entity lock-on dive, and automatic return on Shift / timeout / distance / damage.

use super::{AlexsMobsState, EagleRuntime, LivePlayerInfo};
use crate::game::{Game, Mapping};
use horizon_client::camera::CameraType;
use horizon_client::first_person::Hand;
use horizon_client::items::ItemStack;
use horizon_client::mesher::Vertex;
use horizon_client::mobs::{Mob, Who};
use horizon_client::mod_chunk_tickets::TransientTicket;
use horizon_core::geometry::{Aabb, Vec3};
use horizon_core::random::RandomSource;
use std::collections::HashSet;

const FALCONRY_TICKET_CONTROLLER: u32 = u32::MAX - 1;
const FALCONRY_TICKET_OP: u128 = 0xA1E5_F41C_0421;

pub(crate) fn is_falconry_glove(stack: Option<&ItemStack>) -> bool {
    stack.is_some_and(|s| {
        matches!(
            &*s.item,
            "alexsmobs:falconry_glove" | "alexsmobs:falconry_glove_hand"
        )
    })
}

pub(crate) fn player_glove_hand(
    main: Option<&ItemStack>,
    off: Option<&ItemStack>,
) -> Option<Hand> {
    if is_falconry_glove(main) {
        Some(Hand::Main)
    } else if is_falconry_glove(off) {
        Some(Hand::Off)
    } else {
        None
    }
}

pub(crate) fn look_vec(yaw: f32, pitch: f32) -> Vec3 {
    let yr = (-yaw).to_radians();
    let pr = (-pitch).to_radians();
    let cy = f64::from(yr.cos());
    let sy = f64::from(yr.sin());
    let cp = f64::from(pr.cos());
    let sp = f64::from(pr.sin());
    Vec3::new(sy * cp, sp, cy * cp)
}

pub(crate) fn wrap_deg(mut deg: f32) -> f32 {
    deg %= 360.0;
    if deg >= 180.0 {
        deg -= 360.0;
    }
    if deg < -180.0 {
        deg += 360.0;
    }
    deg
}

impl Game<'_> {
    /// Returns true while the local camera is riding an actively launched, hooded Bald Eagle.
    pub(crate) fn is_falconry_camera(&self) -> bool {
        let Some(eid) = self.alexs_mobs.falconry_eagle else {
            return false;
        };
        self.is_falconry_camera_mob(eid)
    }

    pub(crate) fn is_falconry_camera_mob(&self, eid: u32) -> bool {
        if self.alexs_mobs.falconry_eagle != Some(eid) {
            return false;
        }
        let own = self.acting_owner_uuid();
        self.mobs.iter().any(|m| {
            m.id == eid
                && m.alive()
                && !m.removed
                && m.kind.id == "alexsmobs:bald_eagle"
                && m.extra.tame
                && m.extra.flag2
                && (m.extra.ints[0] & 2) != 0
                && m.extra.owner == Some(own)
        })
    }

    /// Returns true if a world-rendered mob is currently perched on the local player's hand
    /// in First Person (where `draw_falconry_hand_eagle` draws the 0.5x hand perch instead).
    pub(crate) fn skip_world_eagle_render(&self, mob: &Mob) -> bool {
        if mob.kind.id != "alexsmobs:bald_eagle" || !mob.extra.passenger {
            return false;
        }
        if !self.camera_type.is_first_person() || self.is_falconry_camera() {
            return false;
        }
        let own = self.acting_owner_uuid();
        mob.extra.tame && mob.extra.owner == Some(own)
    }

    /// Releases all temporary Falconry forced-chunk tickets.
    pub(super) fn clear_falconry_tickets(&mut self) {
        let held = std::mem::take(&mut self.alexs_mobs.falconry_tickets);
        for chunk in held {
            self.streaming.set_transient_forced(
                TransientTicket {
                    controller: FALCONRY_TICKET_CONTROLLER,
                    operation: FALCONRY_TICKET_OP,
                    chunk,
                    natural_spawning: false,
                },
                false,
            );
        }
    }

    fn update_falconry_tickets(&mut self, eagle_pos: Vec3) {
        let cx = (eagle_pos.x.floor() as i32).div_euclid(16);
        let cz = (eagle_pos.z.floor() as i32).div_euclid(16);
        let mut desired: HashSet<(i32, i32)> = HashSet::with_capacity(9);
        for dx in -1..=1 {
            for dz in -1..=1 {
                desired.insert((cx + dx, cz + dz));
            }
        }
        let prev = std::mem::take(&mut self.alexs_mobs.falconry_tickets);
        for old in prev.difference(&desired) {
            self.streaming.set_transient_forced(
                TransientTicket {
                    controller: FALCONRY_TICKET_CONTROLLER,
                    operation: FALCONRY_TICKET_OP,
                    chunk: *old,
                    natural_spawning: false,
                },
                false,
            );
        }
        for added in desired.difference(&prev) {
            self.streaming.set_transient_forced(
                TransientTicket {
                    controller: FALCONRY_TICKET_CONTROLLER,
                    operation: FALCONRY_TICKET_OP,
                    chunk: *added,
                    natural_spawning: false,
                },
                true,
            );
        }
        self.alexs_mobs.falconry_tickets = desired;
    }

    /// Redirects mouse motion to the active Falconry eagle camera while piloting a hooded eagle.
    pub(crate) fn turn_falconry_camera(&mut self, xo: f64, yo: f64) -> bool {
        if !self.is_falconry_camera() {
            return false;
        }
        let dyaw = (xo * 0.15) as f32;
        let dpitch = (yo * 0.15) as f32;
        self.alexs_mobs.falconry_yaw = wrap_deg(self.alexs_mobs.falconry_yaw + dyaw);
        self.alexs_mobs.falconry_pitch =
            (self.alexs_mobs.falconry_pitch + dpitch).clamp(-89.0, 89.0);
        if let Some(eid) = self.alexs_mobs.falconry_eagle {
            let rt = self.alexs_mobs.eagle_runtime.entry(eid).or_default();
            rt.controlled_flag = true;
            rt.last_player_control_time = 20;
            rt.target_yaw = self.alexs_mobs.falconry_yaw;
            rt.target_pitch = self.alexs_mobs.falconry_pitch;
        }
        true
    }

    /// Evaluates the Falconry FPV / third-person camera view when piloting a hooded eagle.
    pub(crate) fn falconry_camera_view(&mut self, partial: f32) -> Option<(glam::DVec3, f32, f32)> {
        let eid = self.alexs_mobs.falconry_eagle?;
        let own = self.acting_owner_uuid();
        let eagle = self.mobs.iter().find(|m| {
            m.id == eid
                && m.alive()
                && !m.removed
                && m.kind.id == "alexsmobs:bald_eagle"
                && m.extra.tame
                && m.extra.flag2
                && (m.extra.ints[0] & 2) != 0
                && m.extra.owner == Some(own)
        })?;
        let a = f64::from(partial);
        let pos = Vec3::new(
            eagle.previous.x + (eagle.position.x - eagle.previous.x) * a,
            eagle.previous.y
                + (eagle.position.y - eagle.previous.y) * a
                + eagle.kind.height * 0.68,
            eagle.previous.z + (eagle.position.z - eagle.previous.z) * a,
        );
        let yaw = self.alexs_mobs.falconry_yaw;
        let pitch = self.alexs_mobs.falconry_pitch;
        let dir = look_vec(yaw, pitch);
        let cam_pos = match self.camera_type {
            CameraType::FirstPerson => glam::DVec3::new(pos.x, pos.y, pos.z),
            CameraType::ThirdPersonBack => {
                let mut dist = 3.5;
                if let Some(hit) = self.clip_ray(
                    [pos.x, pos.y, pos.z],
                    [-dir.x, -dir.y, -dir.z],
                    dist,
                ) {
                    let hit_d = ((hit.point[0] - pos.x).powi(2)
                        + (hit.point[1] - pos.y).powi(2)
                        + (hit.point[2] - pos.z).powi(2))
                    .sqrt();
                    dist = (hit_d - 0.15).max(0.2);
                }
                glam::DVec3::new(
                    pos.x - dir.x * dist,
                    pos.y - dir.y * dist,
                    pos.z - dir.z * dist,
                )
            }
            CameraType::ThirdPersonFront => {
                let mut dist = 3.5;
                if let Some(hit) = self.clip_ray(
                    [pos.x, pos.y, pos.z],
                    [dir.x, dir.y, dir.z],
                    dist,
                ) {
                    let hit_d = ((hit.point[0] - pos.x).powi(2)
                        + (hit.point[1] - pos.y).powi(2)
                        + (hit.point[2] - pos.z).powi(2))
                    .sqrt();
                    dist = (hit_d - 0.15).max(0.2);
                }
                glam::DVec3::new(
                    pos.x + dir.x * dist,
                    pos.y + dir.y * dist,
                    pos.z + dir.z * dist,
                )
            }
        };
        let (final_yaw, final_pitch) = if self.camera_type == CameraType::ThirdPersonFront {
            (wrap_deg(yaw + 180.0), -pitch)
        } else {
            (yaw, pitch)
        };
        self.view.position = cam_pos.to_array();
        self.view.y_rot = final_yaw;
        self.view.x_rot = final_pitch;
        Some((cam_pos, final_yaw, final_pitch))
    }

    /// Renders the `0.5x` perched Bald Eagle directly onto the Falconry Glove hand in First Person
    /// (1:1 port of `ClientEvents.onRenderHand`).
    pub(crate) fn draw_falconry_hand_eagle(
        &self,
        hand: Hand,
        left_arm: bool,
        to_world: glam::Mat4,
        packed: u32,
        partial: f32,
        out: &mut Vec<Vertex>,
        runs: &mut Vec<(u32, i32)>,
    ) {
        if hand != Hand::Main || self.is_falconry_camera() {
            return;
        }
        let glove_hand = player_glove_hand(self.held(), self.offhand.as_ref());
        let Some(gh) = glove_hand else {
            return;
        };
        let own = self.acting_owner_uuid();
        let Some(eagle) = self.mobs.iter().find(|m| {
            m.kind.id == "alexsmobs:bald_eagle"
                && m.extra.passenger
                && m.alive()
                && !m.removed
                && m.extra.tame
                && m.extra.owner == Some(own)
        }) else {
            return;
        };
        let eagle_on_left = (gh == Hand::Main) == self.settings.main_hand_left
            || (gh == Hand::Off && left_arm != (self.settings.main_hand_left == (hand == Hand::Main)));
        let _ = left_arm;
        let is_left_glove = match gh {
            Hand::Main => self.settings.main_hand_left,
            Hand::Off => !self.settings.main_hand_left,
        };
        let mut render_mob = eagle.clone();
        render_mob.yaw = 0.0;
        render_mob.previous_yaw = 0.0;
        render_mob.body_yaw = 0.0;
        render_mob.previous_body_yaw = 0.0;
        render_mob.head_yaw = 0.0;
        render_mob.previous_head_yaw = 0.0;
        render_mob.head_pitch = 0.0;
        render_mob.previous_head_pitch = 0.0;
        render_mob.hurt_time = 0;

        // `ClientEvents.onRenderHand`: scale 0.5, translate (+/-handOffset, -0.6, -1.0), rotate +/-90deg
        let hand_offset = if is_left_glove { -0.8_f32 } else { 0.8_f32 };
        let rot_deg = if is_left_glove || eagle_on_left { 90.0_f32 } else { -90.0_f32 };
        let origin = to_world
            * glam::Mat4::from_scale(glam::Vec3::splat(0.5))
            * glam::Mat4::from_translation(glam::Vec3::new(hand_offset, -0.6, -1.0))
            * glam::Mat4::from_rotation_y(rot_deg.to_radians());

        runs.push((out.len() as u32, 0));
        let atlas_sprites = &self.gui.atlas.sprites;
        let lookup = |name: &str| {
            atlas_sprites
                .get(name)
                .map(|r| [r.u0, r.v0, r.u1, r.v1])
        };
        horizon_client::mobs::render::render_posed(
            &render_mob,
            partial,
            origin,
            &lookup,
            packed,
            self.res.mob_data(),
            &Default::default(),
            out,
        );
    }

    /// Finds the nearest attackable mob intersecting a ray of `max_dist` blocks (skipping owner & eagle).
    fn raycast_falconry_target(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_dist: f64,
        eagle_id: u32,
        owner_uuid: [i32; 4],
    ) -> Option<u32> {
        let block_limit = self
            .clip_ray([origin.x, origin.y, origin.z], [dir.x, dir.y, dir.z], max_dist)
            .map_or(max_dist, |h| {
                ((h.point[0] - origin.x).powi(2)
                    + (h.point[1] - origin.y).powi(2)
                    + (h.point[2] - origin.z).powi(2))
                .sqrt()
            });
        let mut best: Option<(u32, f64)> = None;
        for m in &self.mobs {
            if !m.alive() || m.removed || m.id == eagle_id {
                continue;
            }
            if m.extra.tame && m.extra.owner == Some(owner_uuid) {
                continue;
            }
            let b: Aabb = m.bounds().inflate(Vec3::new(0.5, 0.5, 0.5));
            let c = b.center();
            let half = b.size().scale(0.5);
            let mut tmin = 0.0_f64;
            let mut tmax = block_limit;
            let mut hit = true;
            for (o, d, lo, hi) in [
                (origin.x, dir.x, c.x - half.x, c.x + half.x),
                (origin.y, dir.y, c.y - half.y, c.y + half.y),
                (origin.z, dir.z, c.z - half.z, c.z + half.z),
            ] {
                if d.abs() < 1e-8 {
                    if o < lo || o > hi {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / d;
                    let mut t1 = (lo - o) * inv;
                    let mut t2 = (hi - o) * inv;
                    if t1 > t2 {
                        std::mem::swap(&mut t1, &mut t2);
                    }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        hit = false;
                        break;
                    }
                }
            }
            if hit && tmin >= 0.0 && best.is_none_or(|(_, d)| tmin < d) {
                best = Some((m.id, tmin));
            }
        }
        best.map(|(id, _)| id)
    }

    /// Handles left-click with `ItemTendonWhip`, `ItemFalconryGlove`, OR while piloting a hooded Bald Eagle.
    /// Returns true if a Tendon Whip strike, eagle launch, or Falconry attack command was handled.
    pub(crate) fn try_alexs_mobs_left_click(&mut self) -> bool {
        if self.remote.is_some() {
            return false;
        }
        let own = self.acting_owner_uuid();

        // 0. Exact 1:1 `ItemTendonWhip.onLeftClick` (`EntityTendonSegment`: 12.0 block reach, 5.0 damage, -1 durability).
        if self
            .held()
            .is_some_and(|s| &*s.item == "alexsmobs:tendon_whip")
            && let Some(p) = self.player.as_ref()
        {
            let eye = Vec3::new(
                p.position.x,
                p.position.y + f64::from(p.dimensions.eye_height),
                p.position.z,
            );
            let dir = look_vec(self.yaw, self.pitch);
            let target_id = self
                .raycast_falconry_target(eye, dir, 12.0, u32::MAX, own)
                .or_else(|| {
                    self.mobs
                        .iter()
                        .filter(|m| {
                            m.alive()
                                && !m.removed
                                && !(m.extra.tame && m.extra.owner == Some(own))
                                && m.position.distance_squared(eye) <= 144.0
                        })
                        .min_by_key(|m| (m.position.distance_squared(eye) * 100.0) as i64)
                        .map(|m| m.id)
                });
            if let Some(tid) = target_id
                && let Some(idx) = self.mobs.iter().position(|m| m.id == tid)
            {
                let mpos = self.mobs[idx].position;
                let at = [mpos.x, mpos.y + 0.8, mpos.z];
                let source = self.attack_source([eye.x, eye.y, eye.z]);
                let _ = self.hurt_by_player(idx, 5.0, source);
                let pitch = 0.8 + self.world.random.next_float() * 0.4;
                self.emit_sound("alexsmobs:tendon_whip", at, 1.0, pitch);
                self.spawn_mob_particles(horizon_client::particles::ParticleType::Crit, at, 0.25, 6);
                if !self.creative {
                    self.damage_held(1);
                }
                self.swing_arm();
                return true;
            }
            return false;
        }

        // 1. Already piloting a hooded Bald Eagle: raycast 64 blocks from eagle view -> lock tackle!
        if self.is_falconry_camera()
            && let Some(eid) = self.alexs_mobs.falconry_eagle
            && let Some(idx) = self.mobs.iter().position(|m| m.id == eid)
        {
            let eye = Vec3::new(
                self.mobs[idx].position.x,
                self.mobs[idx].position.y + self.mobs[idx].kind.height * 0.68,
                self.mobs[idx].position.z,
            );
            let dir = look_vec(self.alexs_mobs.falconry_yaw, self.alexs_mobs.falconry_pitch);
            if let Some(target_id) = self.raycast_falconry_target(eye, dir, 64.0, eid, own) {
                self.mobs[idx].ai.target = Some(Who::Mob(target_id));
                self.mobs[idx].extra.ints[0] |= 1; // tackling
                let rt = self.alexs_mobs.eagle_runtime.entry(eid).or_default();
                rt.tackle_cap_cooldown = 30;
                self.emit_sound(
                    "alexsmobs:bald_eagle_idle",
                    [eye.x, eye.y, eye.z],
                    1.0,
                    1.25,
                );
            } else {
                // Air dive bite slash
                self.mobs[idx].extra.ints[1] = 5;
                self.emit_sound(
                    "alexsmobs:bald_eagle_idle",
                    [eye.x, eye.y, eye.z],
                    0.9,
                    1.15,
                );
            }
            self.swing_arm();
            return true;
        }

        // 2. Holding Falconry Glove: launch perched (or command 1) Bald Eagle toward aim target!
        let glove = player_glove_hand(self.held(), self.offhand.as_ref());
        if glove.is_none() {
            return false;
        }
        let Some(p) = self.player.as_ref() else {
            return false;
        };
        let eye = Vec3::new(
            p.position.x,
            p.position.y + f64::from(p.dimensions.eye_height),
            p.position.z,
        );
        let player_yaw = self.yaw;
        let player_pitch = self.pitch;
        let Some(idx) = self.mobs.iter().position(|m| {
            m.kind.id == "alexsmobs:bald_eagle"
                && m.alive()
                && !m.removed
                && m.extra.tame
                && m.extra.owner == Some(own)
                && (m.extra.passenger || (m.extra.counter == 1 && !m.extra.sitting && (m.extra.ints[0] & 2) == 0))
        }) else {
            return false;
        };
        let eid = self.mobs[idx].id;
        let has_cap = self.mobs[idx].extra.flag2;
        let was_passenger = self.mobs[idx].extra.passenger;
        let dir = look_vec(player_yaw, player_pitch);
        let target_id = self.raycast_falconry_target(eye, dir, 128.0, eid, own);

        let m = &mut self.mobs[idx];
        m.extra.passenger = false;
        m.extra.sitting = false;
        m.extra.sitting_pose = false;
        m.extra.flag = true;
        m.extra.ints[0] |= 2; // isLaunched
        if was_passenger {
            m.position = eye;
            m.previous = eye;
        }
        m.velocity = Vec3::new(dir.x * 0.55, dir.y * 0.55 + 0.12, dir.z * 0.55);
        m.yaw = player_yaw;
        m.head_yaw = player_yaw;
        m.body_yaw = player_yaw;
        if let Some(tid) = target_id {
            m.ai.target = Some(Who::Mob(tid));
            m.extra.ints[0] |= 1; // isTackling
        }
        let rt = self.alexs_mobs.eagle_runtime.entry(eid).or_default();
        rt.launch_time = 0;
        rt.return_control_time = 0;
        rt.tackle_cap_cooldown = if target_id.is_some() { 40 } else { 0 };
        rt.controlled_flag = has_cap && target_id.is_none();
        rt.last_player_control_time = if rt.controlled_flag { 40 } else { 0 };
        rt.target_yaw = player_yaw;
        rt.target_pitch = player_pitch;

        if has_cap && target_id.is_none() {
            self.alexs_mobs.falconry_eagle = Some(eid);
            self.alexs_mobs.falconry_yaw = player_yaw;
            self.alexs_mobs.falconry_pitch = player_pitch;
            self.update_falconry_tickets(self.mobs[idx].position);
        }
        self.emit_sound(
            "alexsmobs:bald_eagle_idle",
            [self.mobs[idx].position.x, self.mobs[idx].position.y, self.mobs[idx].position.z],
            1.1,
            1.1,
        );
        self.swing_arm();
        true
    }

    /// Ticks active Falconry FPV camera checks (auto-return on Shift / missing glove / distance / damage / timeout)
    /// and updates forced chunk tickets around the hooded eagle.
    pub(super) fn tick_falconry_camera(&mut self) {
        let Some(eid) = self.alexs_mobs.falconry_eagle else {
            if !self.alexs_mobs.falconry_tickets.is_empty() {
                self.clear_falconry_tickets();
            }
            return;
        };
        let own = self.acting_owner_uuid();
        let glove_held = player_glove_hand(self.held(), self.offhand.as_ref()).is_some();
        let sneaking = self.keys.held(Mapping::Sneak);
        let player_dead = self
            .player
            .as_ref()
            .is_none_or(|p| p.health.dead_or_dying() || self.spectator());
        let player_pos = self.player.as_ref().map(|p| p.position).unwrap_or(Vec3::ZERO);

        let should_return = if let Some(m) = self.mobs.iter().find(|m| m.id == eid) {
            let rt = self.alexs_mobs.eagle_runtime.get(&eid);
            let launch_time = rt.map_or(0, |r| r.launch_time);
            !m.alive()
                || m.removed
                || m.extra.owner != Some(own)
                || !m.extra.flag2
                || (m.extra.ints[0] & 2) == 0
                || player_dead
                || sneaking
                || !glove_held
                || m.hurt_time > 0
                || launch_time > 12000
                || m.position.distance_squared(player_pos) > 150.0 * 150.0
        } else {
            true
        };

        if should_return {
            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == eid) {
                if let Some(rt) = self.alexs_mobs.eagle_runtime.get_mut(&eid) {
                    rt.controlled_flag = false;
                    rt.last_player_control_time = 0;
                    rt.return_control_time = 20;
                }
                // Let AILandOnGlove bring it home cleanly; if > 64 blocks away, bring near owner safely
                if m.position.distance_squared(player_pos) > 64.0 * 64.0 && !player_dead {
                    m.position = Vec3::new(player_pos.x, player_pos.y + 4.0, player_pos.z);
                    m.previous = m.position;
                }
            }
            self.alexs_mobs.falconry_eagle = None;
            self.clear_falconry_tickets();
            return;
        }

        let Some(idx) = self.mobs.iter().position(|m| m.id == eid) else {
            return;
        };
        let pos = self.mobs[idx].position;
        self.update_falconry_tickets(pos);

        // Apply `directFromPlayer`: fly along controlled (yaw, pitch)
        let (yaw, pitch) = (self.alexs_mobs.falconry_yaw, self.alexs_mobs.falconry_pitch);
        let dir = look_vec(yaw, pitch);
        let tackling = (self.mobs[idx].extra.ints[0] & 1) != 0 || self.mobs[idx].ai.target.is_some();
        let eagle = &mut self.mobs[idx];
        eagle.extra.flag = true;
        eagle.no_gravity = true;
        if !tackling {
            let speed = 0.55_f64;
            let wanted = Vec3::new(dir.x * speed, dir.y * speed, dir.z * speed);
            eagle.velocity = Vec3::new(
                eagle.velocity.x * 0.65 + wanted.x * 0.35,
                eagle.velocity.y * 0.65 + wanted.y * 0.35,
                eagle.velocity.z * 0.65 + wanted.z * 0.35,
            );
            eagle.yaw = yaw;
            eagle.head_yaw = yaw;
            eagle.body_yaw = yaw;
            let bird_pitch = (-pitch * 0.7).clamp(-65.0, 65.0);
            eagle.extra.ints[2] = (bird_pitch * 100.0) as i32;
        }
        let rt = self.alexs_mobs.eagle_runtime.entry(eid).or_default();
        rt.controlled_flag = true;
        rt.last_player_control_time = 10;
    }

    /// Performs per-tick `EntityBaldEagle` AI/rider/launch/tackle logic.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tick_bald_eagle_server(
        &mut self,
        idx: usize,
        now: i64,
        live_players: &[LivePlayerInfo],
        mob_snap: &[(u32, String, Vec3, bool, i32, i32, f64, Option<[i32; 4]>)],
        mob_melee_hits: &mut Vec<(u32, u32, f32, Vec3, Option<[f64; 2]>)>,
        sounds_to_play: &mut Vec<(&'static str, [f64; 3], f32, f32)>,
        matched_love_pairs: &mut HashSet<u32>,
        bred_babies: &mut Vec<(&'static str, Vec3)>,
        particles_to_spawn: &mut Vec<(horizon_client::particles::ParticleType, [f64; 3], [f64; 3])>,
        drops: &mut Vec<(ItemStack, [f64; 3])>,
    ) {
        let mid = self.mobs[idx].id;
        let is_baby = self.mobs[idx].is_baby();
        let owner_uuid = self.mobs[idx].extra.owner;
        let mob_at = [
            self.mobs[idx].position.x,
            self.mobs[idx].position.y + 0.5,
            self.mobs[idx].position.z,
        ];

        // 1. Periodic feather shed & breeding
        if self.remote.is_none() && !is_baby {
            if self.mobs[idx].extra.ints[5] <= 0 {
                self.mobs[idx].extra.ints[5] =
                    24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
            }
            self.mobs[idx].extra.ints[5] -= 1;
            if self.mobs[idx].extra.ints[5] <= 0 {
                drops.push((ItemStack::new("minecraft:feather", 1), mob_at));
                self.mobs[idx].extra.ints[5] =
                    24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
            }
        }
        if self.remote.is_none()
            && !is_baby
            && self.mobs[idx].extra.in_love > 0
            && !matched_love_pairs.contains(&mid)
        {
            let mpos = self.mobs[idx].position;
            if let Some((pid, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, _, love, ..)| {
                *id != mid
                    && k == "alexsmobs:bald_eagle"
                    && !baby
                    && *love > 0
                    && !matched_love_pairs.contains(id)
                    && pos.distance_squared(mpos) < 64.0
            }) {
                if ppos.distance_squared(mpos) < 3.0 {
                    matched_love_pairs.insert(mid);
                    matched_love_pairs.insert(*pid);
                    self.mobs[idx].extra.in_love = 0;
                    bred_babies.push(("alexsmobs:bald_eagle", mpos));
                    particles_to_spawn.push((
                        horizon_client::particles::ParticleType::Heart,
                        mob_at,
                        [0.0, 0.05, 0.0],
                    ));
                } else {
                    self.mobs[idx].extra.flag = true;
                    self.mobs[idx].ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.1);
                }
            }
        }

        // 2. Runtime timers
        let rt: EagleRuntime = {
            let entry = self.alexs_mobs.eagle_runtime.entry(mid).or_default();
            if (self.mobs[idx].extra.ints[0] & 2) != 0 {
                entry.launch_time += 1;
            } else {
                entry.launch_time = 0;
            }
            if entry.last_player_control_time > 0 {
                entry.last_player_control_time -= 1;
            } else {
                entry.controlled_flag = false;
            }
            if entry.return_control_time > 0 {
                entry.return_control_time -= 1;
            }
            if entry.tackle_cap_cooldown > 0 {
                entry.tackle_cap_cooldown -= 1;
            }
            *entry
        };

        // 3. Perching on owner glove (`EntityBaldEagle.rideTick`)
        if self.mobs[idx].extra.passenger {
            self.mobs[idx].extra.flag = false;
            self.mobs[idx].extra.ints[0] &= !3;
            let owner_player = owner_uuid.and_then(|u| live_players.iter().find(|p| p.uuid == u));
            let glove_ok = if let Some(p) = owner_player {
                match p.conn {
                    None => player_glove_hand(self.held(), self.offhand.as_ref()).is_some(),
                    Some(conn) => self.lan.as_ref().is_some_and(|h| {
                        h.hub.guests.iter().find(|g| g.conn == conn).is_some_and(|g| {
                            player_glove_hand(
                                g.inventory.get(g.selected).and_then(Option::as_ref),
                                g.offhand.as_ref(),
                            )
                            .is_some()
                        })
                    }),
                }
            } else {
                false
            };

            if let Some(op) = owner_player.filter(|_| glove_ok) {
                let (owner_yaw, owner_body_yaw) = match op.conn {
                    None => (
                        self.yaw,
                        self.player_model.as_ref().map_or(self.yaw, |m| m.body_yaw),
                    ),
                    Some(conn) => self
                        .lan
                        .as_ref()
                        .and_then(|h| h.hub.guests.iter().find(|g| g.conn == conn))
                        .map_or((0.0, 0.0), |g| (g.yaw, g.yaw)),
                };
                let gh = match op.conn {
                    None => player_glove_hand(self.held(), self.offhand.as_ref()),
                    Some(conn) => self
                        .lan
                        .as_ref()
                        .and_then(|h| h.hub.guests.iter().find(|g| g.conn == conn))
                        .and_then(|g| {
                            player_glove_hand(
                                g.inventory.get(g.selected).and_then(Option::as_ref),
                                g.offhand.as_ref(),
                            )
                        }),
                };
                let left_arm = match (gh, op.conn) {
                    (Some(Hand::Main), None) => self.settings.main_hand_left,
                    (Some(Hand::Off), None) => !self.settings.main_hand_left,
                    (Some(Hand::Main), Some(_)) => false,
                    (Some(Hand::Off), Some(_)) => true,
                    _ => false,
                };
                let yaw_add = if left_arm { -45.0_f32 } else { 45.0_f32 };
                let bird_yaw = wrap_deg(owner_body_yaw + yaw_add * 0.5);
                let angle = f64::from(owner_body_yaw - 180.0 + yaw_add).to_radians();
                let pos = Vec3::new(
                    op.pos.x + 0.6 * -(std::f64::consts::PI + angle).sin(),
                    op.pos.y + 0.81,
                    op.pos.z + 0.6 * angle.cos(),
                );
                let m = &mut self.mobs[idx];
                m.position = pos;
                m.previous = pos;
                m.velocity = Vec3::ZERO;
                m.yaw = wrap_deg(owner_yaw + yaw_add * 0.5);
                m.body_yaw = bird_yaw;
                m.head_yaw = bird_yaw;
                m.extra.sitting_pose = true;
                return;
            } else {
                // Glove removed or owner gone -> unmount and sit in stay mode (`setCommand(2)`)
                let m = &mut self.mobs[idx];
                m.extra.passenger = false;
                m.extra.counter = 2;
                m.extra.sitting = true;
                m.extra.sitting_pose = true;
                return;
            }
        }

        // 4. `ATTACK_TICK` melee bite (at tick 2 -> 2.0 damage)
        if self.mobs[idx].extra.ints[1] > 0 {
            let atick = self.mobs[idx].extra.ints[1];
            if atick == 2
                && let Some(Who::Mob(tid)) = self.mobs[idx].ai.target
                && let Some((_, _, tpos, .., tw, _)) = mob_snap.iter().find(|(id, ..)| *id == tid)
                && tpos.distance_squared(self.mobs[idx].position) < (tw + 2.0) * (tw + 2.0)
            {
                mob_melee_hits.push((mid, tid, 2.0, self.mobs[idx].position, None));
            }
            self.mobs[idx].extra.ints[1] -= 1;
        }

        // 5. `AITackle`: tackle dive & carried prey damage
        if self.remote.is_none()
            && !rt.controlled_flag
            && let Some(Who::Mob(tid)) = self.mobs[idx].ai.target
            && let Some((_, _, tpos, _, _, _, tw, _)) = mob_snap.iter().find(|(id, ..)| *id == tid)
        {
            let mpos = self.mobs[idx].position;
            let dist = mpos.distance_squared(*tpos).sqrt();
            if dist > 12.0 || (self.mobs[idx].extra.ints[0] & 2) != 0 {
                self.mobs[idx].extra.flag = true; // setFlying
                self.mobs[idx].extra.ints[0] |= 1; // tackling
            }
            if dist < tw + 2.5 {
                if (self.mobs[idx].extra.ints[0] & 1) != 0 {
                    if now % 15 == 0 {
                        mob_melee_hits.push((mid, tid, 5.0, mpos, None));
                        self.mobs[idx].extra.ints[1] = 5;
                        sounds_to_play.push(("alexsmobs:bald_eagle_hurt", mob_at, 0.8, 1.15));
                        // Exact 1:1 `EntityBaldEagle.awardKillScore`: launched + capped + tamed
                        // eagle killing/striking prey >= 100 blocks from owner triggers `bald_eagle_challenge`.
                        if (self.mobs[idx].extra.ints[0] & 2) != 0
                            && self.mobs[idx].extra.variant > 0
                            && self.mobs[idx].extra.tame
                            && let Some(op) = owner_uuid
                                .and_then(|u| live_players.iter().find(|p| p.uuid == u))
                            && op.pos.distance_squared(mpos) >= 10_000.0
                        {
                            self.trigger_mod_advancement("alexsmobs:bald_eagle_challenge");
                        }
                    }
                } else if self.mobs[idx].extra.ints[1] == 0 {
                    self.mobs[idx].extra.ints[1] = 5;
                }
            } else {
                let y_add = if dist > 15.0 { 3.0 } else { 0.8 };
                self.mobs[idx].ai.mov.set_wanted(tpos.x, tpos.y + y_add, tpos.z, 1.15);
            }
            return;
        }

        // 6. Clear tackling when target gone and tackle cooldown expired
        if rt.tackle_cap_cooldown == 0
            && (self.mobs[idx].extra.ints[0] & 1) != 0
            && self.mobs[idx].ai.target.is_none()
        {
            self.mobs[idx].extra.ints[0] &= !1;
        }

        // 7. `AILandOnGlove`: when launched and no target and not player-controlled, fly back to owner!
        if self.remote.is_none()
            && (self.mobs[idx].extra.ints[0] & 2) != 0
            && !rt.controlled_flag
            && self.mobs[idx].extra.tame
            && self.mobs[idx].ai.target.is_none()
            && let Some(op) = owner_uuid.and_then(|u| live_players.iter().find(|p| p.uuid == u))
        {
            let mpos = self.mobs[idx].position;
            let dx = mpos.x - op.pos.x;
            let dz = mpos.z - op.pos.z;
            let xz_dist = (dx * dx + dz * dz).sqrt();
            let y_add = if xz_dist > 14.0 { 5.0 } else { 0.0 };
            self.mobs[idx].extra.flag = true;
            self.mobs[idx].ai.mov.set_wanted(op.pos.x, op.pos.y + y_add + 1.6, op.pos.z, 1.15);
            if mpos.distance_squared(op.pos) < 4.5 {
                let already_perched = self.mobs.iter().any(|o| {
                    o.id != mid
                        && o.kind.id == "alexsmobs:bald_eagle"
                        && o.extra.passenger
                        && o.extra.owner == owner_uuid
                });
                self.mobs[idx].extra.ints[0] &= !2; // launched = false
                if !already_perched {
                    self.mobs[idx].extra.passenger = true;
                    self.mobs[idx].extra.flag = false;
                } else {
                    self.mobs[idx].extra.counter = 2;
                    self.mobs[idx].extra.sitting = true;
                    self.mobs[idx].extra.sitting_pose = true;
                }
            }
            return;
        }

        // 8. `FollowOwner` (Command 1) & `AIWanderIdle` soaring/grounding
        if self.remote.is_none()
            && self.mobs[idx].extra.tame
            && self.mobs[idx].extra.counter == 1
            && !self.mobs[idx].extra.sitting
            && let Some(op) = owner_uuid.and_then(|u| live_players.iter().find(|p| p.uuid == u))
        {
            let d2 = self.mobs[idx].position.distance_squared(op.pos);
            if d2 > 225.0 {
                self.mobs[idx].extra.flag = true;
                self.mobs[idx].ai.mov.set_wanted(op.pos.x, op.pos.y + 2.0, op.pos.z, 1.1);
            } else if d2 > 36.0 {
                let angle = (now as f64) * 0.08 + f64::from(mid % 7);
                self.mobs[idx].extra.flag = true;
                self.mobs[idx].ai.mov.set_wanted(
                    op.pos.x + angle.sin() * 4.5,
                    op.pos.y + 4.0,
                    op.pos.z + angle.cos() * 4.5,
                    1.0,
                );
            }
        } else if self.remote.is_none()
            && !self.mobs[idx].extra.sitting
            && !rt.controlled_flag
            && self.mobs[idx].ai.target.is_none()
            && !self.mobs[idx].ai.mov.has_wanted()
            && (self.mobs[idx].extra.flag
                || !self.mobs[idx].on_ground
                || (!self.mobs[idx].extra.flag2 && self.world.random.next_int_bound(30).unwrap_or(1) == 0))
        {
            if is_baby || self.mobs[idx].extra.flag2 {
                // Babies and hooded idle eagles stay on ground
                self.mobs[idx].extra.flag = false;
            } else {
                let mpos = self.mobs[idx].position;
                let fly_time = self.mobs[idx].extra.counter2;
                let angle = self.world.random.next_float() * std::f32::consts::TAU;
                let dist = 8.0 + self.world.random.next_float() * 12.0;
                let tx = mpos.x + f64::from(angle.cos() * dist);
                let tz = mpos.z + f64::from(angle.sin() * dist);
                let ty = if fly_time > 500 {
                    // Grounding descent
                    let gx = tx.floor() as i32;
                    let gz = tz.floor() as i32;
                    let cy = mpos.y.floor() as i32;
                    let mut gy_found = mpos.y - 2.0;
                    let facts = self.res.facts();
                    for gy in (cy - 18..=cy + 4).rev() {
                        if self.world.shape.contains_y(gy) && self.world.shape.contains_y(gy + 1) {
                            let b = self.world.block(gx, gy, gz);
                            let above = self.world.block(gx, gy + 1, gz);
                            if !facts.is_air(b) && facts.get(b).full_collision && facts.is_air(above) {
                                gy_found = f64::from(gy) + 1.05;
                                break;
                            }
                        }
                    }
                    gy_found
                } else {
                    mpos.y + 4.0 + f64::from(self.world.random.next_int_bound(6).unwrap_or(2))
                };
                self.mobs[idx].extra.flag = true;
                self.mobs[idx].ai.mov.set_wanted(tx, ty, tz, 1.0);
            }
        }
        let _ = (AlexsMobsState::default,);
    }
}
