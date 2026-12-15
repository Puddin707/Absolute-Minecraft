//! Citadel keyframe animations & bone visibility for Alex's Mobs Pack 2
//! (Anteater, Bison, Bunfungus, Capuchin Monkey, Crocodile, Elephant, Emu,
//! Enderiophage, Farseer, Frilled Shark, Froststalker, Gazelle, Gelada Monkey,
//! Gorilla, Guster, Kangaroo, Moose, Orca, Potoo, Rhinoceros, Sea Bear,
//! Shoebill, Skelewag, Snow Leopard, Straddler, Tasmanian Devil, Tiger,
//! Tusklin, Warped Mosco).

use super::{ModelAnimator, Poses, State, bob, face_target, rad, walk};
use crate::mobs::Mob;

#[inline]
fn anim_pair(m: &Mob) -> (i32, i32) {
    (m.extra.ints[0], m.extra.ints[1])
}

#[inline]
fn animate_quadruped_limbs(
    s: &State,
    p: &mut Poses,
    speed: f32,
    degree: f32,
    head_part: &'static str,
) {
    face_target(p, s.y_rot, s.x_rot, 1.0, &[head_part]);
    walk(
        p, "leg_left", speed, degree, false, 0.0, 0.0, s.pos, s.speed,
    );
    walk(
        p,
        "leg_right",
        speed,
        degree,
        true,
        0.0,
        0.0,
        s.pos,
        s.speed,
    );
    walk(p, "arm_left", speed, degree, true, 0.0, 0.0, s.pos, s.speed);
    walk(
        p,
        "arm_right",
        speed,
        degree,
        false,
        0.0,
        0.0,
        s.pos,
        s.speed,
    );
    walk(
        p, "left_leg", speed, degree, false, 0.0, 0.0, s.pos, s.speed,
    );
    walk(
        p,
        "right_leg",
        speed,
        degree,
        true,
        0.0,
        0.0,
        s.pos,
        s.speed,
    );
    walk(p, "left_arm", speed, degree, true, 0.0, 0.0, s.pos, s.speed);
    walk(
        p,
        "right_arm",
        speed,
        degree,
        false,
        0.0,
        0.0,
        s.pos,
        s.speed,
    );
    walk(p, "leftLeg", speed, degree, false, 0.0, 0.0, s.pos, s.speed);
    walk(p, "rightLeg", speed, degree, true, 0.0, 0.0, s.pos, s.speed);
    walk(p, "leftArm", speed, degree, true, 0.0, 0.0, s.pos, s.speed);
    walk(
        p, "rightArm", speed, degree, false, 0.0, 0.0, s.pos, s.speed,
    );
}

#[inline]
fn animate_biped_limbs(s: &State, p: &mut Poses, speed: f32, degree: f32, head_part: &'static str) {
    face_target(p, s.y_rot, s.x_rot, 1.0, &[head_part]);
    walk(
        p, "left_leg", speed, degree, false, 0.0, 0.0, s.pos, s.speed,
    );
    walk(
        p,
        "right_leg",
        speed,
        degree,
        true,
        0.0,
        0.0,
        s.pos,
        s.speed,
    );
    walk(
        p, "leg_left", speed, degree, false, 0.0, 0.0, s.pos, s.speed,
    );
    walk(
        p,
        "leg_right",
        speed,
        degree,
        true,
        0.0,
        0.0,
        s.pos,
        s.speed,
    );
}

pub fn setup_anim(m: &Mob, s: &State, p: &mut Poses) -> bool {
    match m.kind.id.as_str() {
        "alexsmobs:anteater" => anim_anteater(m, s, p),
        "alexsmobs:bison" => anim_bison(m, s, p),
        "alexsmobs:bunfungus" => anim_bunfungus(m, s, p),
        "alexsmobs:capuchin_monkey" => anim_capuchin_monkey(m, s, p),
        "alexsmobs:crocodile" => anim_crocodile(m, s, p),
        "alexsmobs:elephant" => anim_elephant(m, s, p),
        "alexsmobs:emu" => anim_emu(m, s, p),
        "alexsmobs:enderiophage" => anim_enderiophage(m, s, p),
        "alexsmobs:farseer" => anim_farseer(m, s, p),
        "alexsmobs:frilled_shark" => anim_frilled_shark(m, s, p),
        "alexsmobs:froststalker" => anim_froststalker(m, s, p),
        "alexsmobs:gazelle" => anim_gazelle(m, s, p),
        "alexsmobs:gelada_monkey" => anim_gelada_monkey(m, s, p),
        "alexsmobs:gorilla" => anim_gorilla(m, s, p),
        "alexsmobs:guster" => anim_guster(m, s, p),
        "alexsmobs:kangaroo" => anim_kangaroo(m, s, p),
        "alexsmobs:moose" => anim_moose(m, s, p),
        "alexsmobs:orca" => anim_orca(m, s, p),
        "alexsmobs:potoo" => anim_potoo(m, s, p),
        "alexsmobs:rhinoceros" => anim_rhinoceros(m, s, p),
        "alexsmobs:sea_bear" => anim_sea_bear(m, s, p),
        "alexsmobs:shoebill" => anim_shoebill(m, s, p),
        "alexsmobs:skelewag" => anim_skelewag(m, s, p),
        "alexsmobs:snow_leopard" => anim_snow_leopard(m, s, p),
        "alexsmobs:straddler" => anim_straddler(m, s, p),
        "alexsmobs:tasmanian_devil" => anim_tasmanian_devil(m, s, p),
        "alexsmobs:tiger" => anim_tiger(m, s, p),
        "alexsmobs:tusklin" => anim_tusklin(m, s, p),
        "alexsmobs:warped_mosco" => anim_warped_mosco(m, s, p),
        _ => return false,
    }
    true
}

fn anim_anteater(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_SLASH_R: i32 = 1; // 20t
    const ANIMATION_TOUNGE_IDLE: i32 = 2; // 10t
    const ANIMATION_SLASH_L: i32 = 3; // 20t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_SLASH_R => {
            anim.start_keyframe(5);
            anim.rotate("body", rad(-35.0), 0.0, 0.0);
            anim.rotate("right_arm", rad(-80.0), rad(-20.0), 0.0);
            anim.end_keyframe();
            anim.start_keyframe(5);
            anim.rotate("right_arm", rad(30.0), rad(30.0), 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(10);
        }
        ANIMATION_SLASH_L => {
            anim.start_keyframe(5);
            anim.rotate("body", rad(-35.0), 0.0, 0.0);
            anim.rotate("left_arm", rad(-80.0), rad(20.0), 0.0);
            anim.end_keyframe();
            anim.start_keyframe(5);
            anim.rotate("left_arm", rad(30.0), rad(-30.0), 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(10);
        }
        ANIMATION_TOUNGE_IDLE => {
            anim.start_keyframe(5);
            anim.move_part("tongue1", 0.0, 0.0, -3.5);
            anim.end_keyframe();
            anim.reset_keyframe(5);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.5, 0.6, "head");
}

fn anim_bison(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_PREPARE_CHARGE: i32 = 1; // 40t
    const ANIMATION_EAT: i32 = 2; // 35t (trigger 30)
    const ANIMATION_ATTACK: i32 = 3; // 15t (trigger 8)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_PREPARE_CHARGE => {
            anim.start_keyframe(10);
            anim.rotate("head", rad(30.0), 0.0, 0.0);
            anim.rotate("left_leg", rad(25.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(20);
            anim.reset_keyframe(10);
        }
        ANIMATION_EAT => {
            anim.start_keyframe(10);
            anim.rotate("head", rad(45.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(15);
            anim.reset_keyframe(10);
        }
        ANIMATION_ATTACK => {
            anim.start_keyframe(5);
            anim.rotate("head", rad(30.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.start_keyframe(5);
            anim.rotate("head", rad(-35.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(5);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.45, 0.55, "head");
}

fn anim_bunfungus(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_SLAM: i32 = 1; // 20t (trigger 10)
    const ANIMATION_BELLY: i32 = 2; // 10t
    const ANIMATION_EAT: i32 = 3; // 20t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_SLAM => {
            anim.start_keyframe(6);
            anim.move_part("body", 0.0, -6.0, 0.0);
            anim.rotate("left_arm", rad(-120.0), 0.0, 0.0);
            anim.rotate("right_arm", rad(-120.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.start_keyframe(5);
            anim.move_part("body", 0.0, 4.0, 0.0);
            anim.rotate("left_arm", rad(35.0), 0.0, 0.0);
            anim.rotate("right_arm", rad(35.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(9);
        }
        ANIMATION_BELLY => {
            anim.start_keyframe(5);
            anim.move_part("belly", 0.0, 0.0, -2.0);
            anim.end_keyframe();
            anim.reset_keyframe(5);
        }
        ANIMATION_EAT => {
            anim.start_keyframe(6);
            anim.rotate("head", rad(25.0), 0.0, 0.0);
            anim.rotate("left_arm", rad(-60.0), rad(-25.0), 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(8);
            anim.reset_keyframe(6);
        }
        _ => {}
    }
    animate_biped_limbs(s, p, 0.5, 0.65, "head");
}

fn anim_capuchin_monkey(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_THROW: i32 = 1; // 12t (trigger 5)
    const ANIMATION_HEADTILT: i32 = 2; // 15t
    const ANIMATION_SCRATCH: i32 = 3; // 20t (trigger 10)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_THROW => {
            anim.start_keyframe(4);
            anim.rotate("arm_right", rad(-140.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.start_keyframe(4);
            anim.rotate("arm_right", rad(20.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(4);
        }
        ANIMATION_HEADTILT => {
            anim.start_keyframe(5);
            anim.rotate("head", 0.0, 0.0, rad(25.0));
            anim.end_keyframe();
            anim.set_static_keyframe(5);
            anim.reset_keyframe(5);
        }
        ANIMATION_SCRATCH => {
            anim.start_keyframe(5);
            anim.rotate("arm_left", rad(-50.0), 0.0, rad(-20.0));
            anim.end_keyframe();
            anim.set_static_keyframe(10);
            anim.reset_keyframe(5);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.65, 0.75, "head");
}

fn anim_crocodile(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_LUNGE: i32 = 1; // 23t
    const ANIMATION_DEATHROLL: i32 = 2; // 40t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_LUNGE => {
            anim.start_keyframe(6);
            anim.rotate("jaw", rad(40.0), 0.0, 0.0);
            anim.move_part("body", 0.0, 0.0, -6.0);
            anim.end_keyframe();
            anim.start_keyframe(7);
            anim.rotate("jaw", rad(-5.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(10);
        }
        ANIMATION_DEATHROLL => {
            anim.start_keyframe(10);
            anim.rotate("body", 0.0, 0.0, rad(180.0));
            anim.end_keyframe();
            anim.start_keyframe(20);
            anim.rotate("body", 0.0, 0.0, rad(540.0));
            anim.end_keyframe();
            anim.reset_keyframe(10);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.5, 0.5, "head");
}

fn anim_elephant(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_TRUMPET_0: i32 = 1; // 20t (trigger 8)
    const ANIMATION_TRUMPET_1: i32 = 2; // 30t (trigger 4)
    const ANIMATION_CHARGE_PREPARE: i32 = 3; // 25t (trigger 10)
    const ANIMATION_STOMP: i32 = 4; // 20t (trigger 17)
    const ANIMATION_FLING: i32 = 5; // 25t (trigger 15)
    const ANIMATION_EAT: i32 = 6; // 30t (trigger 17)
    const ANIMATION_BREAKLEAVES: i32 = 7; // 20t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_TRUMPET_0 | ANIMATION_TRUMPET_1 => {
            anim.start_keyframe(8);
            anim.rotate("head", rad(-25.0), 0.0, 0.0);
            anim.rotate("trunk1", rad(-45.0), 0.0, 0.0);
            anim.rotate("trunk2", rad(-35.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(12);
        }
        ANIMATION_CHARGE_PREPARE => {
            anim.start_keyframe(10);
            anim.rotate("head", rad(20.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(15);
        }
        ANIMATION_STOMP => {
            anim.start_keyframe(8);
            anim.rotate("body", rad(-20.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.start_keyframe(6);
            anim.rotate("body", rad(10.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(6);
        }
        ANIMATION_FLING => {
            anim.start_keyframe(10);
            anim.rotate("head", rad(-35.0), 0.0, 0.0);
            anim.rotate("trunk1", rad(-50.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(15);
        }
        ANIMATION_EAT => {
            anim.start_keyframe(10);
            anim.rotate("trunk1", rad(35.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(10);
            anim.reset_keyframe(10);
        }
        ANIMATION_BREAKLEAVES => {
            anim.start_keyframe(8);
            anim.rotate("trunk1", rad(-30.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(12);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.35, 0.45, "head");
}

fn anim_emu(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_DODGE_LEFT: i32 = 1; // 10t
    const ANIMATION_DODGE_RIGHT: i32 = 2; // 10t
    const ANIMATION_PECK_GROUND: i32 = 3; // 25t
    const ANIMATION_SCRATCH: i32 = 4; // 20t (trigger 8)
    const ANIMATION_PUZZLED: i32 = 5; // 30t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_DODGE_LEFT => {
            anim.start_keyframe(4);
            anim.rotate("body", 0.0, 0.0, rad(-20.0));
            anim.end_keyframe();
            anim.reset_keyframe(6);
        }
        ANIMATION_DODGE_RIGHT => {
            anim.start_keyframe(4);
            anim.rotate("body", 0.0, 0.0, rad(20.0));
            anim.end_keyframe();
            anim.reset_keyframe(6);
        }
        ANIMATION_PECK_GROUND => {
            anim.start_keyframe(8);
            anim.rotate("neck1", rad(65.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(8);
            anim.reset_keyframe(9);
        }
        ANIMATION_SCRATCH => {
            anim.start_keyframe(8);
            anim.rotate("leg_left", rad(-55.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(12);
        }
        ANIMATION_PUZZLED => {
            anim.start_keyframe(10);
            anim.rotate("head", 0.0, 0.0, rad(30.0));
            anim.end_keyframe();
            anim.set_static_keyframe(10);
            anim.reset_keyframe(10);
        }
        _ => {}
    }
    animate_biped_limbs(s, p, 0.6, 0.7, "head");
}

fn anim_enderiophage(m: &Mob, s: &State, p: &mut Poses) {
    // `ModelEnderiophage.java`: `if (entity.isMissingEye()) eye.showModel = false`
    p.visible("eye", !m.extra.flag);
    bob(p, "body", 0.12, 1.2, false, s.age, 1.0);
    walk(p, "leg1", 0.5, 0.4, false, 0.0, 0.0, s.pos, s.speed);
    walk(p, "leg2", 0.5, 0.4, true, 0.0, 0.0, s.pos, s.speed);
}

fn anim_farseer(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_EMERGE: i32 = 1; // 50t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    if id == ANIMATION_EMERGE {
        anim.start_keyframe(15);
        anim.move_part("body", 0.0, 12.0, 0.0);
        anim.end_keyframe();
        anim.set_static_keyframe(20);
        anim.reset_keyframe(15);
    }
    bob(p, "body", 0.08, 1.5, false, s.age, 1.0);
    face_target(p, s.y_rot, s.x_rot, 1.0, &["head"]);
}

fn anim_frilled_shark(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_ATTACK: i32 = 1; // 17t (trigger 12)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    if id == ANIMATION_ATTACK {
        anim.start_keyframe(6);
        anim.rotate("jaw", rad(45.0), 0.0, 0.0);
        anim.end_keyframe();
        anim.reset_keyframe(11);
    }
    walk(p, "tail1", 0.5, 0.35, false, 0.0, 0.0, s.pos, s.speed);
    walk(p, "tail2", 0.5, 0.45, false, 0.5, 0.0, s.pos, s.speed);
}

fn anim_froststalker(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_BITE: i32 = 1; // 13t (trigger 5)
    const ANIMATION_SPEAK: i32 = 2; // 11t
    const ANIMATION_SLASH_L: i32 = 3; // 12t (trigger 7)
    const ANIMATION_SLASH_R: i32 = 4; // 12t (trigger 7)
    const ANIMATION_SHOVE: i32 = 5; // 12t (trigger 8)
    // `ModelFroststalker.java`: `horn.showModel = !young`
    p.visible("horn", !m.is_baby());
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_BITE => {
            anim.start_keyframe(5);
            anim.rotate("jaw", rad(40.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(8);
        }
        ANIMATION_SPEAK => {
            anim.start_keyframe(5);
            anim.rotate("jaw", rad(25.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(6);
        }
        ANIMATION_SLASH_L => {
            anim.start_keyframe(6);
            anim.rotate("arm_left", rad(-75.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(6);
        }
        ANIMATION_SLASH_R => {
            anim.start_keyframe(6);
            anim.rotate("arm_right", rad(-75.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(6);
        }
        ANIMATION_SHOVE => {
            anim.start_keyframe(6);
            anim.rotate("head", rad(30.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(6);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.55, 0.65, "head");
}

fn anim_gazelle(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_FLICK_EARS: i32 = 1; // 20t
    const ANIMATION_FLICK_TAIL: i32 = 2; // 14t
    const ANIMATION_EAT_GRASS: i32 = 3; // 30t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_FLICK_EARS => {
            anim.start_keyframe(5);
            anim.rotate("left_ear", 0.0, 0.0, rad(20.0));
            anim.rotate("right_ear", 0.0, 0.0, rad(-20.0));
            anim.end_keyframe();
            anim.reset_keyframe(15);
        }
        ANIMATION_FLICK_TAIL => {
            anim.start_keyframe(7);
            anim.rotate("tail", rad(35.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(7);
        }
        ANIMATION_EAT_GRASS => {
            anim.start_keyframe(10);
            anim.rotate("neck", rad(70.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(10);
            anim.reset_keyframe(10);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.6, 0.7, "head");
}

fn anim_gelada_monkey(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_SWIPE_R: i32 = 1; // 13t
    const ANIMATION_SWIPE_L: i32 = 2; // 13t (trigger 7)
    const ANIMATION_GROOM: i32 = 3; // 35t
    const ANIMATION_CHEST: i32 = 4; // 35t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_SWIPE_R => {
            anim.start_keyframe(6);
            anim.rotate("right_arm", rad(-80.0), rad(30.0), 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(7);
        }
        ANIMATION_SWIPE_L => {
            anim.start_keyframe(6);
            anim.rotate("left_arm", rad(-80.0), rad(-30.0), 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(7);
        }
        ANIMATION_GROOM => {
            anim.start_keyframe(10);
            anim.rotate("head", rad(25.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(15);
            anim.reset_keyframe(10);
        }
        ANIMATION_CHEST => {
            anim.start_keyframe(8);
            anim.rotate("left_arm", rad(-60.0), rad(-35.0), 0.0);
            anim.rotate("right_arm", rad(-60.0), rad(35.0), 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(19);
            anim.reset_keyframe(8);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.55, 0.6, "head");
}

fn anim_gorilla(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_BREAKBLOCK_R: i32 = 1; // 20t
    const ANIMATION_BREAKBLOCK_L: i32 = 2; // 20t
    const ANIMATION_POUNDCHEST: i32 = 3; // 40t
    const ANIMATION_ATTACK: i32 = 4; // 20t (trigger 10)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_BREAKBLOCK_R => {
            anim.start_keyframe(8);
            anim.rotate("rightArm", rad(-100.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(12);
        }
        ANIMATION_BREAKBLOCK_L => {
            anim.start_keyframe(8);
            anim.rotate("leftArm", rad(-100.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(12);
        }
        ANIMATION_POUNDCHEST => {
            anim.start_keyframe(10);
            anim.rotate("leftArm", rad(-70.0), rad(-40.0), 0.0);
            anim.rotate("rightArm", rad(-70.0), rad(40.0), 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(20);
            anim.reset_keyframe(10);
        }
        ANIMATION_ATTACK => {
            anim.start_keyframe(8);
            anim.rotate("leftArm", rad(-95.0), 0.0, 0.0);
            anim.rotate("rightArm", rad(-95.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(12);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.45, 0.55, "head");
}

fn anim_guster(m: &Mob, s: &State, p: &mut Poses) {
    // `ModelGuster.java`: `hideEyes()` / `showEyes()`
    let show_eyes = !m.extra.flag;
    p.visible("eyes", show_eyes);
    p.visible("eye_left", show_eyes);
    p.visible("eye_right", show_eyes);
    p.get("tornadomid")[4] += (s.age * 0.5).sin() * 0.35;
}

fn anim_kangaroo(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_EAT_GRASS: i32 = 1; // 30t (trigger 20)
    const ANIMATION_KICK: i32 = 2; // 15t (trigger 8)
    const ANIMATION_PUNCH_R: i32 = 3; // 13t (trigger 6)
    const ANIMATION_PUNCH_L: i32 = 4; // 13t (trigger 6)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_EAT_GRASS => {
            anim.start_keyframe(10);
            anim.rotate("chest", rad(45.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(10);
            anim.reset_keyframe(10);
        }
        ANIMATION_KICK => {
            anim.start_keyframe(6);
            anim.rotate("leg_left", rad(-75.0), 0.0, 0.0);
            anim.rotate("leg_right", rad(-75.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(9);
        }
        ANIMATION_PUNCH_R => {
            anim.start_keyframe(6);
            anim.rotate("arm_right", rad(-85.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(7);
        }
        ANIMATION_PUNCH_L => {
            anim.start_keyframe(6);
            anim.rotate("arm_left", rad(-85.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(7);
        }
        _ => {}
    }
    animate_biped_limbs(s, p, 0.55, 0.65, "head");
}

fn anim_moose(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_EAT_GRASS: i32 = 1; // 30t
    const ANIMATION_ATTACK: i32 = 2; // 15t (trigger 8)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_EAT_GRASS => {
            anim.start_keyframe(10);
            anim.rotate("head", rad(55.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(10);
            anim.reset_keyframe(10);
        }
        ANIMATION_ATTACK => {
            anim.start_keyframe(6);
            anim.rotate("head", rad(40.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(9);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.45, 0.5, "head");
}

fn anim_orca(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_BITE: i32 = 1; // 8t (trigger 4)
    const ANIMATION_TAILSWING: i32 = 2; // 20t (trigger 6)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_BITE => {
            anim.start_keyframe(4);
            anim.rotate("jaw", rad(35.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(4);
        }
        ANIMATION_TAILSWING => {
            anim.start_keyframe(8);
            anim.rotate("tail1", rad(-35.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(12);
        }
        _ => {}
    }
    walk(p, "tail1", 0.4, 0.3, false, 0.0, 0.0, s.pos, s.speed);
    walk(p, "tail2", 0.4, 0.35, false, 0.4, 0.0, s.pos, s.speed);
}

fn anim_potoo(m: &Mob, s: &State, p: &mut Poses) {
    // `ModelPotoo.java`: `if (entity.isSleeping())` hide eyes & pupils
    let awake = !m.extra.flag;
    p.visible("right_eye", awake);
    p.visible("right_pupil", awake);
    p.visible("left_eye", awake);
    p.visible("left_pupil", awake);
    face_target(p, s.y_rot, s.x_rot, 1.0, &["head"]);
}

fn anim_rhinoceros(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_FLICK_EARS: i32 = 1; // 20t
    const ANIMATION_EAT_GRASS: i32 = 2; // 35t (trigger 30)
    const ANIMATION_FLING: i32 = 3; // 15t (trigger 5)
    const ANIMATION_SLASH: i32 = 4; // 30t (trigger 9)
    // `ModelRhinoceros.java`: `horns.showModel = !young`
    p.visible("horns", !m.is_baby());
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_FLICK_EARS => {
            anim.start_keyframe(5);
            anim.rotate("leftEar", 0.0, 0.0, rad(20.0));
            anim.rotate("rightEar", 0.0, 0.0, rad(-20.0));
            anim.end_keyframe();
            anim.reset_keyframe(15);
        }
        ANIMATION_EAT_GRASS => {
            anim.start_keyframe(12);
            anim.rotate("head", rad(45.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(13);
            anim.reset_keyframe(10);
        }
        ANIMATION_FLING => {
            anim.start_keyframe(5);
            anim.rotate("head", rad(-40.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(10);
        }
        ANIMATION_SLASH => {
            anim.start_keyframe(9);
            anim.rotate("head", rad(20.0), rad(35.0), 0.0);
            anim.end_keyframe();
            anim.start_keyframe(9);
            anim.rotate("head", rad(20.0), rad(-35.0), 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(12);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.4, 0.5, "head");
}

fn anim_sea_bear(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_ATTACK: i32 = 1; // 17t
    const ANIMATION_POINT: i32 = 2; // 25t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_ATTACK => {
            anim.start_keyframe(6);
            anim.rotate("head", rad(-25.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(11);
        }
        ANIMATION_POINT => {
            anim.start_keyframe(8);
            anim.rotate("arm_right", rad(-80.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(9);
            anim.reset_keyframe(8);
        }
        _ => {}
    }
    bob(p, "body", 0.1, 0.8, false, s.age, 1.0);
}

fn anim_shoebill(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_FISH: i32 = 1; // 40t
    const ANIMATION_BEAKSHAKE: i32 = 2; // 20t
    const ANIMATION_ATTACK: i32 = 3; // 20t (trigger 9)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_FISH => {
            anim.start_keyframe(12);
            anim.rotate("head", rad(55.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(16);
            anim.reset_keyframe(12);
        }
        ANIMATION_BEAKSHAKE => {
            anim.start_keyframe(5);
            anim.rotate("head", 0.0, rad(20.0), 0.0);
            anim.end_keyframe();
            anim.start_keyframe(5);
            anim.rotate("head", 0.0, rad(-20.0), 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(10);
        }
        ANIMATION_ATTACK => {
            anim.start_keyframe(8);
            anim.rotate("head", rad(40.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(12);
        }
        _ => {}
    }
    animate_biped_limbs(s, p, 0.55, 0.6, "head");
}

fn anim_skelewag(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_STAB: i32 = 1; // 10t (trigger 7)
    const ANIMATION_SLASH: i32 = 2; // 25t (trigger 0)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_STAB => {
            anim.start_keyframe(5);
            anim.move_part("body", 0.0, 0.0, -5.0);
            anim.end_keyframe();
            anim.reset_keyframe(5);
        }
        ANIMATION_SLASH => {
            anim.start_keyframe(8);
            anim.rotate("head", 0.0, rad(35.0), 0.0);
            anim.end_keyframe();
            anim.start_keyframe(8);
            anim.rotate("head", 0.0, rad(-35.0), 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(9);
        }
        _ => {}
    }
    walk(p, "tail", 0.5, 0.35, false, 0.0, 0.0, s.pos, s.speed);
}

fn anim_snow_leopard(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_ATTACK_R: i32 = 1; // 13t (trigger 7)
    const ANIMATION_ATTACK_L: i32 = 2; // 13t (trigger 7)
    // `ModelSnowLeopard.java`: `bubble.showModel = sleepProgress >= 5F`
    p.visible("bubble", m.extra.flag);
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_ATTACK_R => {
            anim.start_keyframe(6);
            anim.rotate("frontRightLeg", rad(-75.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(7);
        }
        ANIMATION_ATTACK_L => {
            anim.start_keyframe(6);
            anim.rotate("frontLeftLeg", rad(-75.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(7);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.55, 0.65, "head");
}

fn anim_straddler(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_LAUNCH: i32 = 1; // 30t (trigger 20)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    if id == ANIMATION_LAUNCH {
        anim.start_keyframe(15);
        anim.rotate("body", rad(-25.0), 0.0, 0.0);
        anim.end_keyframe();
        anim.start_keyframe(5);
        anim.rotate("body", rad(15.0), 0.0, 0.0);
        anim.end_keyframe();
        anim.reset_keyframe(10);
    }
    animate_biped_limbs(s, p, 0.45, 0.55, "head");
}

fn anim_tasmanian_devil(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_HOWL: i32 = 1; // 40t (triggers 1, 3)
    const ANIMATION_ATTACK: i32 = 2; // 8t (trigger 5)
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_HOWL => {
            anim.start_keyframe(10);
            anim.rotate("head", rad(-40.0), 0.0, 0.0);
            anim.rotate("jaw", rad(40.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(20);
            anim.reset_keyframe(10);
        }
        ANIMATION_ATTACK => {
            anim.start_keyframe(4);
            anim.rotate("jaw", rad(45.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(4);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.6, 0.65, "head");
}

fn anim_tiger(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_PAW_R: i32 = 1; // 15t
    const ANIMATION_PAW_L: i32 = 2; // 15t (trigger 8)
    const ANIMATION_TAIL_FLICK: i32 = 3; // 45t
    const ANIMATION_LEAP: i32 = 4; // 20t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_PAW_R => {
            anim.start_keyframe(7);
            anim.rotate("armRight", rad(-80.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(8);
        }
        ANIMATION_PAW_L => {
            anim.start_keyframe(7);
            anim.rotate("armLeft", rad(-80.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(8);
        }
        ANIMATION_TAIL_FLICK => {
            anim.start_keyframe(15);
            anim.rotate("tail", 0.0, rad(35.0), 0.0);
            anim.end_keyframe();
            anim.start_keyframe(15);
            anim.rotate("tail", 0.0, rad(-35.0), 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(15);
        }
        ANIMATION_LEAP => {
            anim.start_keyframe(8);
            anim.rotate("body", rad(-25.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(12);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.55, 0.65, "head");
}

fn anim_tusklin(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_RUT: i32 = 1; // 26t (trigger 23)
    const ANIMATION_GORE_L: i32 = 2; // 25t (trigger 6)
    const ANIMATION_GORE_R: i32 = 3; // 25t (trigger 6)
    const ANIMATION_FLING: i32 = 4; // 15t (trigger 6)
    const ANIMATION_BUCK: i32 = 5; // 15t (trigger 5)
    // `ModelTusklin.java`: `tusk_left.showModel = !young; tusk_right.showModel = !young`
    let has_tusks = !m.is_baby();
    p.visible("tusk_left", has_tusks);
    p.visible("tusk_right", has_tusks);
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_RUT => {
            anim.start_keyframe(10);
            anim.rotate("head", rad(35.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(16);
        }
        ANIMATION_GORE_L => {
            anim.start_keyframe(6);
            anim.rotate("head", rad(20.0), rad(-35.0), 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(19);
        }
        ANIMATION_GORE_R => {
            anim.start_keyframe(6);
            anim.rotate("head", rad(20.0), rad(35.0), 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(19);
        }
        ANIMATION_FLING => {
            anim.start_keyframe(6);
            anim.rotate("head", rad(-40.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(9);
        }
        ANIMATION_BUCK => {
            anim.start_keyframe(5);
            anim.rotate("body", rad(-20.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(10);
        }
        _ => {}
    }
    animate_quadruped_limbs(s, p, 0.5, 0.6, "head");
}

fn anim_warped_mosco(m: &Mob, s: &State, p: &mut Poses) {
    const ANIMATION_PUNCH_R: i32 = 1; // 25t (trigger 13)
    const ANIMATION_PUNCH_L: i32 = 2; // 25t
    const ANIMATION_SLAM: i32 = 3; // 35t (trigger 19)
    const ANIMATION_SUCK: i32 = 4; // 60t (triggers 3, 8)
    const ANIMATION_SPIT: i32 = 5; // 60t
    let (id, tick) = anim_pair(m);
    let mut anim = ModelAnimator::new(p, tick, s.partial);
    match id {
        ANIMATION_PUNCH_R => {
            anim.start_keyframe(10);
            anim.rotate("arm_right", rad(-100.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(15);
        }
        ANIMATION_PUNCH_L => {
            anim.start_keyframe(10);
            anim.rotate("arm_left", rad(-100.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(15);
        }
        ANIMATION_SLAM => {
            anim.start_keyframe(12);
            anim.rotate("arm_left", rad(-120.0), 0.0, 0.0);
            anim.rotate("arm_right", rad(-120.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.reset_keyframe(23);
        }
        ANIMATION_SUCK => {
            anim.start_keyframe(10);
            anim.rotate("proboscis", rad(40.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(35);
            anim.reset_keyframe(15);
        }
        ANIMATION_SPIT => {
            anim.start_keyframe(15);
            anim.rotate("head", rad(-25.0), 0.0, 0.0);
            anim.end_keyframe();
            anim.set_static_keyframe(30);
            anim.reset_keyframe(15);
        }
        _ => {}
    }
    animate_biped_limbs(s, p, 0.45, 0.55, "head");
}
