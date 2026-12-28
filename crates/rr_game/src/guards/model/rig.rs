// SPDX-License-Identifier: GPL-3.0-or-later
//! Joints below the limb pivots, the meshes on them, and the pose system.
//!
//! [`crate::guards::spawn_guard`] makes one pivot per [`Limb`];
//! [`dress_limb`] hangs the [`Segment`]s of that limb below it, each on
//! its own [`GuardJoint`] where it bends (waist, elbows, knees).
//! [`crate::guards::animate_guards`] swings the pivots; [`pose_guards`]
//! runs after it and adds knees, elbows, breathing, weight shift, the head
//! turned towards the last noise, the investigating lean and the slack or
//! carried body (see [`super::pose`]).

pub mod draw;

use super::body::weapon::grip_to_tip;
use super::body::{Joint, Segment, segment_armed};
use super::dress::LANTERN_LIGHT;
use super::paint::{LANTERN_GLOW, Paint, refine_paints};
use super::pose::arm::{FightInput, GRIP, blade_turn};
use super::pose::fight::{FightStandIn, fight_now, weapon_of};
use super::pose::{
    NECK_FORWARD, Pose, PoseInput, about_waist, body_sway, chest_scale, look_angles, pose,
    side_index, upper_body, weapon_arm,
};
use super::{HIP, Limb, Look, Side, WAIST, eye_height, scale};
use crate::flinch::Flinch;
use crate::guards::{
    ARM_RAISE_TIME, Carried, FOLLOW_THROUGH, GuardBody, GuardBrain, GuardInfo, GuardWalk,
    LimbPivot, animate_guards,
};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use draw::{GuardDraw, Wearer, draw_weapons, pose_weapons, spawn_outfit};
use rr_core::body::CATCH_REACH;
use std::collections::HashMap;

/// Brightness of a guard's lantern in lumens.
pub const LANTERN_LUMENS: f32 = 140.0;

/// A joint below a limb pivot.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GuardJoint {
    /// Which joint.
    pub joint: Joint,
    /// Rest position relative to the limb pivot.
    pub rest: Vec3,
    /// The guard body this joint belongs to.
    pub body: Entity,
}

/// The lamp in a guard's lantern.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GuardLantern;

/// The shared material of a paint, made plain until the palette exists.
pub fn paint_material(
    paint: Paint,
    materials: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    let handle = paint.handle();
    if materials.get(handle.id()).is_none() {
        // Inserting under a fixed id cannot fail for a uuid handle.
        let _ = materials.insert(handle.id(), paint.fallback());
    }
    handle
}

/// The lantern lamp's components, in the frame of the left forearm.
pub fn lantern_lamp(look: &Look) -> (PointLight, Transform, GuardLantern) {
    let [r, g, b] = LANTERN_GLOW;
    (
        PointLight {
            color: Color::srgb(r, g, b),
            intensity: LANTERN_LUMENS,
            range: 6.0,
            radius: 0.05,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(LANTERN_LIGHT * scale(look)),
        GuardLantern,
    )
}

/// Adds the joints and meshes of one limb below its pivot, with the
/// weapon of the guard's look.
pub fn dress_limb(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    body: Entity,
    pivot: Entity,
    look: &Look,
    limb: Limb,
) {
    let wearer = Wearer {
        body,
        look,
        weapon: weapon_of(look),
    };
    dress_limb_armed(commands, meshes, materials, wearer, pivot, limb);
}

/// [`dress_limb`] for a guard who carries `wearer.weapon`: the torso
/// gets what of it hangs on the belt, the right forearm the weapon in the
/// hand (see [`draw`]).
pub fn dress_limb_armed(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    wearer: Wearer,
    pivot: Entity,
    limb: Limb,
) {
    let (body, look) = (wearer.body, wearer.look);
    for seg in Segment::ALL.into_iter().filter(|s| s.limb() == limb) {
        let parent = match seg.joint() {
            Some(joint) => {
                let rest = joint.rest(look);
                commands
                    .spawn((
                        GuardJoint { joint, rest, body },
                        Transform::from_translation(rest),
                        Visibility::default(),
                        ChildOf(pivot),
                    ))
                    .id()
            }
            None => pivot,
        };
        let outfit = segment_armed(look, seg, wearer.weapon);
        spawn_outfit(commands, meshes, materials, parent, outfit);
        if look.lantern && seg == Segment::Forearm(Side::Left) {
            commands.spawn((lantern_lamp(look), NotShadowCaster, ChildOf(parent)));
        }
        if seg == Segment::Forearm(Side::Right) {
            draw::spawn_hand_weapon(commands, meshes, materials, wearer, parent);
        }
    }
    if limb == Limb::Torso {
        draw::spawn_belt_weapon(commands, meshes, materials, wearer, pivot);
    }
}

/// A small per-guard number from an entity, so guards do not breathe in
/// step.
pub fn entity_seed(e: Entity) -> f32 {
    (e.index_u32() % 97) as f32 * 0.61
}

/// What the weapon arm of a guard with `draw` is doing (nothing without
/// a weapon).
fn fight_input(draw: Option<&GuardDraw>, fight: Option<&FightStandIn>) -> FightInput {
    let (phase, parry) = fight_now(fight);
    draw.map_or_else(FightInput::default, |d| FightInput {
        weapon: d.weapon,
        drawn: d.drawn,
        phase,
        parry,
    })
}

/// The turn of the weapon in the right hand of a guard of `look` in pose
/// `p`, whose body and right arm pivot stand at `body` and `arm` in his
/// own frame: aimed at the reach as the pose says.
fn hand_turn(p: &Pose, look: &Look, body: Transform, arm: Transform) -> Quat {
    let Some(blade) = p.blade else {
        return Quat::IDENTITY;
    };
    let joint = Joint::Elbow(Side::Right);
    let elbow = joint_transform(
        &GuardJoint {
            joint,
            rest: joint.rest(look),
            body: Entity::PLACEHOLDER,
        },
        p,
    );
    let fore = body.mul_transform(arm).mul_transform(elbow);
    let grip = fore.transform_point(Vec3::Y * GRIP * scale(look));
    blade_turn(
        fore.rotation,
        grip,
        &blade,
        grip_to_tip(blade.weapon),
        CATCH_REACH,
    )
}

/// Adds knees, elbows, breath, weight shift, lean and head turns on top
/// of the walking swing, and the weapon arm.
#[allow(clippy::type_complexity)] // Four kinds of transform, kept apart.
pub fn pose_guards(
    time: Res<Time>,
    guards: Query<(
        &GuardBrain,
        &GuardWalk,
        &GuardInfo,
        &Transform,
        Has<Carried>,
        Option<&Flinch>,
        Option<&FightStandIn>,
        &Children,
    )>,
    mut bodies: Query<
        (
            &GuardBody,
            Option<&mut GuardDraw>,
            &mut Transform,
            &Children,
        ),
        Without<GuardBrain>,
    >,
    mut pivots: Query<
        (&LimbPivot, &mut Transform),
        (Without<GuardBody>, Without<GuardBrain>, Without<GuardJoint>),
    >,
    mut joints: Query<
        (&GuardJoint, &mut Transform),
        (Without<GuardBody>, Without<GuardBrain>, Without<LimbPivot>),
    >,
) {
    let mut poses = HashMap::new();
    for (brain, walk, info, root, carried, flinch, fight, children) in &guards {
        let look = &info.look();
        let s = scale(look);
        for child in children.iter() {
            let Ok((body, mut draw, mut body_t, limbs)) = bodies.get_mut(child) else {
                continue;
            };
            let eye = root.translation + root.rotation * Vec3::Y * eye_height(look);
            let look_at = brain
                .0
                .last_known
                .map(|k| look_angles(eye, root.rotation, Vec3::new(k.x, k.y, k.z)));
            let mut p = pose(&PoseInput {
                phase: walk.phase,
                stride: walk.stride,
                slump: body.slump,
                time: time.elapsed_secs(),
                seed: entity_seed(child),
                state: brain.0.state,
                carried,
                look_at,
                peg: look.peg,
                bored: body.bored,
                flinch: flinch.map_or(0.0, |f| f.weight()),
                fight: fight_input(draw.as_deref(), fight),
            });
            if p.blade.is_none() {
                p.weapon = weapon_arm(walk.arm / ARM_RAISE_TIME, walk.blow / FOLLOW_THROUGH);
            }
            let (offset, roll) = body_sway(&p, HIP * s);
            let slumped = body_t.rotation;
            body_t.translation += slumped * offset;
            body_t.rotation *= roll;
            let waist = WAIST * s;
            let mut arm = Transform::IDENTITY;
            for limb in limbs.iter() {
                let Ok((pivot, mut t)) = pivots.get_mut(limb) else {
                    continue;
                };
                pose_limb(pivot, &mut t, &p, waist, s);
                if pivot.limb == Limb::RightArm {
                    arm = *t;
                }
            }
            if let Some(d) = draw.as_deref_mut() {
                d.blade = p.blade;
                d.turn = hand_turn(&p, look, *body_t, arm);
            }
            poses.insert(child, p);
        }
    }
    for (joint, mut t) in &mut joints {
        if let Some(p) = poses.get(&joint.body) {
            *t = joint_transform(joint, p);
        }
    }
}

/// Poses one limb pivot on top of the walking swing already in `t`: the
/// shoulders and the neck turn with the chest about the waist at height
/// `waist`, the legs take their extra turn, a carried body folds.
pub fn pose_limb(pivot: &LimbPivot, t: &mut Transform, p: &Pose, waist: f32, s: f32) {
    let upper = upper_body(p);
    match pivot.limb {
        Limb::Torso => {}
        Limb::Head => {
            let forward = Vec3::NEG_Z * NECK_FORWARD * s;
            t.translation = about_waist(pivot.rest + forward, waist, upper);
            let turn = p.head.unwrap_or(t.rotation);
            // The head stays level: it follows the lean, not the twist.
            t.rotation = Quat::from_rotation_x(-p.lean)
                * turn
                * Quat::from_rotation_y(p.glance)
                * Quat::from_rotation_x(-p.nod);
        }
        Limb::LeftArm | Limb::RightArm => {
            let side = if pivot.limb == Limb::LeftArm {
                Side::Left
            } else {
                Side::Right
            };
            let lift = Vec3::Y * 0.004 * p.breath * s;
            t.translation = about_waist(pivot.rest + lift, waist, upper);
            let out = Quat::from_rotation_z(side.sign() * p.arms_out);
            let walking = t.rotation * Quat::from_rotation_x(p.arms_forward) * out;
            let arm = if side == Side::Right {
                let weapon = Quat::from_rotation_y(p.weapon.across)
                    * Quat::from_rotation_x(p.weapon.shoulder)
                    * out;
                walking.slerp(weapon, p.weapon.weight)
            } else {
                walking
            };
            t.rotation = upper * arm;
        }
        Limb::LeftLeg | Limb::RightLeg => {
            let i = usize::from(pivot.limb != Limb::LeftLeg);
            t.rotation = Quat::from_rotation_x(p.hip_fold) * p.legs[i] * t.rotation;
        }
    }
}

/// The transform of a joint in a pose.
pub fn joint_transform(joint: &GuardJoint, p: &Pose) -> Transform {
    let t = Transform::from_translation(joint.rest);
    match joint.joint {
        Joint::Chest => t
            .with_rotation(upper_body(p))
            .with_scale(chest_scale(p.breath)),
        Joint::Elbow(side) => {
            let walking = p.elbows[side_index(side)];
            let bend = if side == Side::Right {
                walking + (p.weapon.elbow - walking) * p.weapon.weight
            } else {
                walking
            };
            t.with_rotation(Quat::from_rotation_x(bend))
        }
        Joint::Knee(side) => t.with_rotation(Quat::from_rotation_x(-p.knees[side_index(side)])),
    }
}

/// Guard meshes, materials and poses.
#[derive(Debug, Default)]
pub struct GuardArtPlugin;

impl Plugin for GuardArtPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                refine_paints,
                draw_weapons.before(pose_guards),
                pose_guards.after(animate_guards),
                pose_weapons.after(pose_guards),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guards::model::body::Joint;
    use crate::guards::model::paint::GuardPaint;
    use crate::guards::model::{GERALD, OTTOKAR};
    use crate::guards::{GuardInfo, spawn_guard};
    use crate::hud::VoiceId;
    use bevy::ecs::system::RunSystemOnce;
    use rr_core::ai::{AwarenessState, Guard, GuardId};
    use rr_core::math::V3;

    /// Sideways part of where the head looks: the idle glance turns it,
    /// the forward lean and the nod leave it alone.
    fn head_aside(app: &mut App) -> f32 {
        (pivot(app, Limb::Head).rotation * Vec3::NEG_Z).x
    }

    /// Runs `frames` frames of `step` seconds each.
    fn run(app: &mut App, step: f32, frames: usize) {
        use bevy::time::TimeUpdateStrategy;
        let step = std::time::Duration::from_secs_f32(step);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
        for _ in 0..frames {
            app.update();
        }
    }

    /// Runs coarse frames until the head is near the peak of an idle
    /// glance; returns how far aside it looks.
    fn wait_for_glance(app: &mut App) -> f32 {
        for _ in 0..400 {
            let aside = head_aside(app);
            if aside.abs() > 0.4 {
                return aside;
            }
            run(app, 0.2, 1);
        }
        panic!("no idle glance in 80 s");
    }

    #[test]
    fn a_bored_guard_who_turns_alert_brings_his_head_round_smoothly() {
        let mut app = app();
        app.add_systems(Update, animate_guards.before(pose_guards));
        let g = spawn(&mut app, GERALD);
        let before = wait_for_glance(&mut app);
        app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.state = AwarenessState::Alerted;
        run(&mut app, 1.0 / 60.0, 1);
        let after = head_aside(&mut app);
        // One frame of the fade (0.45 * 2.5 / 60, about 0.019), not the
        // whole glance at once.
        assert!((after - before).abs() < 0.03, "{before} -> {after}");
        // Within half a second the head looks straight ahead.
        run(&mut app, 1.0 / 60.0, 30);
        assert!(
            head_aside(&mut app).abs() < 1e-4,
            "{}",
            head_aside(&mut app)
        );
        // Bored again, a guard picked up mid-glance stops glancing too.
        app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.state = AwarenessState::Routine;
        wait_for_glance(&mut app);
        app.world_mut().entity_mut(g).insert(Carried);
        run(&mut app, 1.0 / 60.0, 30);
        assert!(
            head_aside(&mut app).abs() < 1e-4,
            "{}",
            head_aside(&mut app)
        );
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .add_systems(Update, pose_guards);
        app
    }

    fn spawn(app: &mut App, look: Look) -> Entity {
        app.world_mut()
            .run_system_once(
                move |mut commands: Commands,
                      mut meshes: ResMut<Assets<Mesh>>,
                      mut materials: ResMut<Assets<StandardMaterial>>| {
                    let brain = Guard::new(GuardId(3), V3::new(0.0, 1.7, 0.0), vec![], 1);
                    let info = GuardInfo {
                        name: "Test".to_string(),
                        voice: VoiceId::Trainee,
                        body: look,
                        peg: None,
                    };
                    spawn_guard(&mut commands, &mut meshes, &mut materials, info, brain)
                },
            )
            .unwrap()
    }

    fn joint(app: &mut App, which: Joint) -> Transform {
        let mut q = app.world_mut().query::<(&GuardJoint, &Transform)>();
        q.iter(app.world())
            .find(|(j, _)| j.joint == which)
            .map(|(_, t)| *t)
            .unwrap()
    }

    fn pivot(app: &mut App, limb: Limb) -> Transform {
        let mut q = app.world_mut().query::<(&LimbPivot, &Transform)>();
        q.iter(app.world())
            .find(|(p, _)| p.limb == limb)
            .map(|(_, t)| *t)
            .unwrap()
    }

    #[test]
    fn a_flinching_guard_leans_back_until_the_flinch_ends() {
        let mut app = app();
        let g = spawn(&mut app, GERALD);
        app.world_mut().entity_mut(g).insert(Flinch { age: 0.05 });
        app.update();
        let up = joint(&mut app, Joint::Chest).rotation * Vec3::Y;
        let back = super::super::pose::FLINCH_LEAN.sin();
        assert!((up.z - back).abs() < 2e-3, "{up}");
        app.world_mut().entity_mut(g).remove::<Flinch>();
        app.update();
        let up = joint(&mut app, Joint::Chest).rotation * Vec3::Y;
        assert!(up.z.abs() < 2e-3, "{up}");
    }

    #[test]
    fn guards_are_dressed_with_joints_and_shared_paints() {
        let mut app = app();
        let g = spawn(&mut app, GERALD);
        app.update();
        let world = app.world_mut();
        let joints: Vec<GuardJoint> = world.query::<&GuardJoint>().iter(world).copied().collect();
        assert_eq!(joints.len(), 5);
        for j in &joints {
            assert!(world.get::<GuardBody>(j.body).is_some());
            assert_eq!(j.rest, j.joint.rest(&GERALD));
        }
        let paints: Vec<Paint> = world
            .query::<&GuardPaint>()
            .iter(world)
            .map(|p| p.0)
            .collect();
        // One mesh per paint and segment: few draw calls.
        assert!((20..40).contains(&paints.len()), "{}", paints.len());
        let materials = world.resource::<Assets<StandardMaterial>>();
        for p in &paints {
            assert!(materials.get(p.handle().id()).is_some(), "{p:?}");
        }
        assert_eq!(world.query::<&GuardLantern>().iter(world).count(), 0);
        assert!(world.get::<GuardBrain>(g).is_some());
        // Ottokar carries a lit lantern in his left hand.
        spawn(&mut app, OTTOKAR);
        let world = app.world_mut();
        let lamps: Vec<&PointLight> = world
            .query_filtered::<&PointLight, With<GuardLantern>>()
            .iter(world)
            .collect();
        assert_eq!(lamps.len(), 1);
        assert!((lamps[0].intensity - LANTERN_LUMENS).abs() < 1e-3);
    }

    #[test]
    fn suspicious_guards_lean_and_turn_their_head_to_the_noise() {
        let mut app = app();
        let g = spawn(&mut app, GERALD);
        {
            let mut brain = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
            brain.0.state = AwarenessState::Investigating;
            // Off to the guard's left (-X when facing -Z), level with the eyes.
            brain.0.last_known = Some(V3::new(-3.0, eye_height(&GERALD), -3.0));
        }
        app.update();
        // The chest leans forward; standing, it only rolls a little against
        // the hips over the leg that carries the weight.
        let chest = joint(&mut app, Joint::Chest);
        let up = chest.rotation * Vec3::Y;
        assert!((up.z + 0.22f32.sin()).abs() < 2e-3, "{up}");
        assert!(up.x.abs() < 0.04, "{up}");
        let head = pivot(&mut app, Limb::Head);
        let forward = head.rotation * Vec3::NEG_Z;
        assert!(forward.x < -0.5, "looks left: {forward}");
        assert!(forward.y < 0.0, "peers down a little: {forward}");
        // The head moved forward with the lean.
        assert!(head.translation.z < -0.05, "{}", head.translation);
        let arm = pivot(&mut app, Limb::LeftArm);
        assert!(arm.translation.z < -0.05);
        // Standing still, the knees stay nearly straight (the free one eases).
        for side in Side::BOTH {
            let knee = joint(&mut app, Joint::Knee(side));
            assert!(knee.rotation.angle_between(Quat::IDENTITY) < 0.13);
        }
        let elbow = joint(&mut app, Joint::Elbow(Side::Right));
        let rest = Quat::from_rotation_x(super::super::pose::ELBOW_REST);
        assert!(elbow.rotation.abs_diff_eq(rest, 1e-5));
    }

    #[test]
    fn carried_guards_fold_and_walking_guards_bend_their_knees() {
        let mut app = app();
        let g = spawn(&mut app, GERALD);
        app.world_mut().get_mut::<GuardWalk>(g).unwrap().stride = 1.0;
        app.update();
        let knee = joint(&mut app, Joint::Knee(Side::Left));
        assert!(knee.rotation.abs_diff_eq(Quat::from_rotation_x(-0.9), 1e-5));
        app.world_mut().entity_mut(g).insert(Carried);
        app.world_mut().get_mut::<GuardWalk>(g).unwrap().stride = 0.0;
        app.update();
        // Folded at the hips: the legs point forward.
        let leg = pivot(&mut app, Limb::RightLeg);
        let down = leg.rotation * Vec3::NEG_Y;
        let fold = super::super::pose::CARRIED_FOLD;
        assert!(down.z < -fold.sin() + 0.02, "{down}");
    }

    #[test]
    fn joints_follow_the_pose() {
        let rest = Vec3::new(0.0, 1.0, 0.0);
        let p = Pose {
            lean: 0.2,
            head: None,
            nod: 0.0,
            breath: 1.0,
            shift: 0.0,
            knees: [0.3, 0.4],
            elbows: [0.5, 0.6],
            arms_out: 0.0,
            hip_fold: 0.0,
            roll: 0.0,
            lift: 0.0,
            twist: 0.0,
            tilt: 0.0,
            glance: 0.0,
            legs: [Quat::IDENTITY; 2],
            arms_forward: 0.0,
            weapon: crate::guards::model::pose::WeaponArm::default(),
            blade: None,
        };
        let body = Entity::PLACEHOLDER;
        let at = |joint: Joint| joint_transform(&GuardJoint { joint, rest, body }, &p);
        let chest = at(Joint::Chest);
        assert_eq!(chest.translation, rest);
        assert!(
            chest
                .rotation
                .abs_diff_eq(Quat::from_rotation_x(-0.2), 1e-6)
        );
        assert_eq!(chest.scale, chest_scale(1.0));
        let e = at(Joint::Elbow(Side::Right));
        assert!(e.rotation.abs_diff_eq(Quat::from_rotation_x(0.6), 1e-6));
        assert_eq!(e.scale, Vec3::ONE);
        // A quarter raised weapon arm bends the right elbow a quarter of the
        // way to its own bend; the left elbow keeps the walk.
        let armed = Pose {
            weapon: crate::guards::model::pose::WeaponArm {
                weight: 0.25,
                shoulder: 1.0,
                elbow: 1.4,
                across: 0.0,
            },
            ..p
        };
        let elbow = |side| {
            joint_transform(
                &GuardJoint {
                    joint: Joint::Elbow(side),
                    rest,
                    body,
                },
                &armed,
            )
        };
        let right = elbow(Side::Right).rotation;
        assert!(
            right.abs_diff_eq(Quat::from_rotation_x(0.8), 1e-6),
            "{right}"
        );
        let left = elbow(Side::Left).rotation;
        assert!(left.abs_diff_eq(Quat::from_rotation_x(0.5), 1e-6), "{left}");
        let k = at(Joint::Knee(Side::Left));
        assert!(k.rotation.abs_diff_eq(Quat::from_rotation_x(-0.3), 1e-6));
    }

    #[test]
    fn lamps_seeds_and_materials() {
        let (light, t, _) = lantern_lamp(&OTTOKAR);
        assert!(!light.shadow_maps_enabled);
        assert!((light.range - 6.0).abs() < 1e-6);
        assert!(
            t.translation
                .abs_diff_eq(LANTERN_LIGHT * scale(&OTTOKAR), 1e-6)
        );
        let a = entity_seed(Entity::from_raw_u32(5).unwrap());
        assert!((a - 5.0 * 0.61).abs() < 1e-5);
        let b = entity_seed(Entity::from_raw_u32(97 + 5).unwrap());
        assert!((a - b).abs() < 1e-6);
        let mut materials = Assets::<StandardMaterial>::default();
        let h = paint_material(Paint::Eye, &mut materials);
        assert_eq!(h, Paint::Eye.handle());
        materials.get_mut(h.id()).unwrap().perceptual_roughness = 0.77;
        let again = paint_material(Paint::Eye, &mut materials);
        assert!((materials.get(again.id()).unwrap().perceptual_roughness - 0.77).abs() < 1e-6);
    }
}
