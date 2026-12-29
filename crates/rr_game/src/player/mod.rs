// SPDX-License-Identifier: GPL-3.0-or-later
//! First-person player: movement rules and their engine systems.
//!
//! Input is read every frame into a [`MoveIntent`]. The body is simulated in
//! `FixedUpdate` with [`motor::step`], so movement does not depend on the
//! frame rate. The camera is placed every frame between the previous and the
//! current fixed position (interpolation), plus eye height, lean and look.
//! [`PlayerState`] is the public view for other systems; footsteps and
//! landings are sent as messages so later code can turn them into noise.

pub mod motor;

use crate::collision::{Aabb, CollisionWorld};
use crate::input::{Action, ActionState, InputBindings, ReadInput, VirtualInput};
use crate::level::StaticWorld;
use crate::level::blueprint::{LevelLayout, SurfaceKind, surface_at};
use bevy::app::{RunFixedMainLoop, RunFixedMainLoopSystems};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::time::TimeSystems;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use motor::{Body, Motion, MoveInput, MoveParams, Stance};
use rr_core::inventory::ArrowKind;

/// Marks the camera that follows the player's eyes.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct PlayerCamera;

/// Movement tuning in use.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveTuning(pub MoveParams);

/// Overrides the level's spawn point (feet position, yaw and pitch in
/// radians; positive pitch looks up).
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SpawnOverride(pub Vec3, pub f32, pub f32);

/// Largest view pitch up or down in radians; short of vertical.
pub const PITCH_LIMIT: f32 = 1.5;

/// Player intent gathered from input, consumed by the fixed step.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveIntent {
    /// Local move axis: x right, y forward.
    pub axis: Vec2,
    /// Jump pressed and not yet consumed by a fixed step.
    pub jump: bool,
    /// Wants to crouch (after applying hold or toggle mode).
    pub crouch: bool,
    /// Sprint held.
    pub sprint: bool,
    /// Lean wanted: -1 left, +1 right.
    pub lean: f32,
}

/// What covers the level: nothing, the pause menu or the journal. One
/// value, so the journal can never be open while the game runs. Anything
/// but [`Overlay::None`] pauses the game (cursor released, world clock
/// held by [`world_may_run`]). Outside the level (main menu, briefing) it
/// is [`Overlay::Pause`], with the menu screen drawn instead of the card.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Overlay {
    /// The game runs.
    #[default]
    None,
    /// The pause menu (or a menu screen) holds the game.
    Pause,
    /// The journal card holds the game.
    Journal,
}

impl Overlay {
    /// True when the game is paused: something covers the level.
    pub fn is_paused(self) -> bool {
        self != Self::None
    }
}

/// Where the mission stands. Only [`Phase::Playing`] lets the player act.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    /// Normal play.
    #[default]
    Playing,
    /// The player died; the death screen is up.
    Dead,
    /// The mission is complete; the summary is up.
    Complete,
}

impl Phase {
    /// True during normal play.
    pub fn is_playing(self) -> bool {
        self == Self::Playing
    }
}

/// Multiplier on every movement speed (injury, carrying a body), set by
/// [`crate::interact::set_speed_factor`] before each step.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SpeedFactor(pub f32);

impl Default for SpeedFactor {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Highest speed of the player's step in m/s while the bow is drawn or
/// held drawn: the crouch speed of the default tuning (combat design 4.6,
/// Q63, Q81).
pub const DRAWN_BOW_SPEED: f32 = 1.6;

/// Upper bound in m/s on every speed of the player's step (walk, sprint,
/// crouch and climb), applied after the [`SpeedFactor`], so a player who is
/// slower stays slower; `None` leaves the speeds free. The motor holds the
/// real speed to it at once on the ground and at a take-off, and the whole
/// speed on a ladder, but brakes nothing in the air
/// ([`MoveParams::speed_cap`]). While it is set the sprint key does not
/// run. Set each frame by [`crate::equipment::cap_the_step`]: a drawn bow,
/// and the nock after a shot, cap the step at [`DRAWN_BOW_SPEED`].
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct SpeedCap(pub Option<f32>);

/// Movement tuning with walk, sprint and crouch speed scaled by `factor`,
/// then walk, sprint, crouch and climb speed held to `cap`, and the
/// motor's [`MoveParams::speed_cap`] set to it, so the real speed is held
/// too, not only the speed aimed for.
pub fn scaled_params(params: &MoveParams, factor: f32, cap: Option<f32>) -> MoveParams {
    let limit = cap.unwrap_or(f32::INFINITY);
    MoveParams {
        walk_speed: (params.walk_speed * factor).min(limit),
        sprint_speed: (params.sprint_speed * factor).min(limit),
        crouch_speed: (params.crouch_speed * factor).min(limit),
        climb_speed: params.climb_speed.min(limit),
        speed_cap: limit,
        ..*params
    }
}

/// Whether the game may capture the mouse; off for automated runs.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorPolicy {
    /// Grab and hide the cursor while playing.
    pub grab: bool,
}

impl Default for CursorPolicy {
    fn default() -> Self {
        Self { grab: true }
    }
}

/// Public view of the player for HUD, noise and AI code.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct PlayerState {
    /// Simulated body (position is the point under the feet).
    pub body: Body,
    /// Feet position before the last fixed step, for interpolation.
    pub previous: Vec3,
    /// View yaw in radians (0 looks north, -Z).
    pub yaw: f32,
    /// View pitch in radians (positive looks up).
    pub pitch: f32,
    /// Radians the view turned to the right in this frame's look (to the
    /// left: negative), as the mouse turned it, not brought into one
    /// circle; 0 while the view stands still, paused or not playing.
    pub turn: f32,
    /// Current smoothed lean in `-1..=1`.
    pub lean: f32,
    /// Current smoothed eye height above the feet.
    pub eye_height: f32,
    /// Seconds accumulated towards the next footstep.
    pub footstep_timer: f32,
    /// Floor material under the feet.
    pub surface: SurfaceKind,
    /// The last stand-up attempt was blocked by something overhead.
    pub stand_blocked: bool,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            body: Body::at(Vec3::ZERO),
            previous: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            turn: 0.0,
            lean: 0.0,
            eye_height: MoveParams::default().stand_eye,
            footstep_timer: 0.0,
            surface: SurfaceKind::Earth,
            stand_blocked: false,
        }
    }
}

impl PlayerState {
    /// Current stance.
    pub fn stance(&self) -> Stance {
        self.body.stance
    }

    /// Current motion.
    pub fn motion(&self) -> Motion {
        self.body.motion
    }

    /// Feet position.
    pub fn position(&self) -> Vec3 {
        self.body.position
    }

    /// Standing on the ground.
    pub fn grounded(&self) -> bool {
        self.body.grounded
    }
}

/// A footstep sounded.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct FootstepMessage {
    /// Feet position.
    pub position: Vec3,
    /// Floor material.
    pub surface: SurfaceKind,
    /// How the player was moving.
    pub motion: Motion,
}

/// The player touched down after a fall or jump.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct LandedMessage {
    /// Feet position.
    pub position: Vec3,
    /// Downward speed at impact in m/s.
    pub impact_speed: f32,
    /// Floor material.
    pub surface: SurfaceKind,
}

/// One-shot requests that later phases act on.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameCommand {
    /// Interact with what is in front.
    Interact,
    /// Primary weapon action (pressed).
    Primary,
    /// Cancel a drawn bow.
    Cancel,
    /// Select equipment slot 1, 2 or 3.
    SelectSlot(u8),
    /// Nock this arrow kind and take up the bow.
    SelectArrow(ArrowKind),
    /// Next arrow kind.
    NextArrow,
    /// Previous arrow kind.
    PrevArrow,
    /// Eat something.
    Eat,
    /// Throw a piece of meat for a dog.
    ThrowMeat,
    /// Toggle the guard debug overlay.
    ToggleDebug,
    /// Open or close the map.
    ToggleMap,
    /// Open or close the inventory.
    ToggleInventory,
    /// Quicksave.
    QuickSave,
    /// Quickload.
    QuickLoad,
}

/// Commands triggered by actions pressed this frame, in a stable order.
pub fn commands_from(actions: &ActionState) -> Vec<GameCommand> {
    [
        (Action::Interact, GameCommand::Interact),
        (Action::Primary, GameCommand::Primary),
        (Action::Cancel, GameCommand::Cancel),
        (Action::Slot1, GameCommand::SelectSlot(1)),
        (Action::Slot2, GameCommand::SelectSlot(2)),
        (Action::Slot3, GameCommand::SelectSlot(3)),
        (
            Action::BroadheadArrow,
            GameCommand::SelectArrow(ArrowKind::Broadhead),
        ),
        (
            Action::WaterArrow,
            GameCommand::SelectArrow(ArrowKind::Water),
        ),
        (Action::FireArrow, GameCommand::SelectArrow(ArrowKind::Fire)),
        (
            Action::BluntArrow,
            GameCommand::SelectArrow(ArrowKind::Blunt),
        ),
        (
            Action::PoisonArrow,
            GameCommand::SelectArrow(ArrowKind::Poison),
        ),
        (Action::NextArrow, GameCommand::NextArrow),
        (Action::PrevArrow, GameCommand::PrevArrow),
        (Action::Eat, GameCommand::Eat),
        (Action::ThrowMeat, GameCommand::ThrowMeat),
        (Action::DebugOverlay, GameCommand::ToggleDebug),
        (Action::Map, GameCommand::ToggleMap),
        (Action::Inventory, GameCommand::ToggleInventory),
        (Action::QuickSave, GameCommand::QuickSave),
        (Action::QuickLoad, GameCommand::QuickLoad),
    ]
    .into_iter()
    .filter(|(a, _)| actions.just_pressed(*a))
    .map(|(_, c)| c)
    .collect()
}

/// Updates the intent from this frame's actions. A jump press stays latched
/// until a fixed step consumes it; crouch honours the toggle option.
pub fn next_intent(
    previous: MoveIntent,
    actions: &ActionState,
    bindings: &InputBindings,
) -> MoveIntent {
    let axis_of = |neg: Action, pos: Action| {
        f32::from(u8::from(actions.held(pos))) - f32::from(u8::from(actions.held(neg)))
    };
    let crouch = if bindings.crouch_toggle {
        previous.crouch ^ actions.just_pressed(Action::Crouch)
    } else {
        actions.held(Action::Crouch)
    };
    MoveIntent {
        axis: Vec2::new(
            axis_of(Action::Left, Action::Right),
            axis_of(Action::Back, Action::Forward),
        ),
        jump: previous.jump || actions.just_pressed(Action::Jump),
        crouch,
        sprint: actions.held(Action::Sprint),
        lean: axis_of(Action::LeanLeft, Action::LeanRight),
    }
}

/// Radians the view turns to the right for mouse motion `delta`.
pub fn turn_of(delta: Vec2, bindings: &InputBindings) -> f32 {
    delta.x * bindings.mouse_sensitivity
}

/// Applies mouse motion to yaw and pitch; pitch stays short of vertical.
pub fn apply_look(yaw: f32, pitch: f32, delta: Vec2, bindings: &InputBindings) -> (f32, f32) {
    let s = bindings.mouse_sensitivity;
    let dy = if bindings.invert_y { delta.y } else { -delta.y };
    let yaw = (yaw - turn_of(delta, bindings)).rem_euclid(std::f32::consts::TAU);
    (yaw, (pitch + dy * s).clamp(-PITCH_LIMIT, PITCH_LIMIT))
}

/// Largest lean offset (signed, metres) towards `desired` that keeps the eye
/// at least `margin` away from every box.
pub fn lean_room(world: &CollisionWorld, eye: Vec3, right: Vec3, desired: f32, margin: f32) -> f32 {
    let blocked = |p: Vec3| {
        world.boxes.iter().any(|b| {
            Aabb {
                min: b.min - Vec3::splat(margin),
                max: b.max + Vec3::splat(margin),
            }
            .contains(p)
        })
    };
    let mut allowed = 0.0;
    for i in 1..=8 {
        let offset = desired * i as f32 / 8.0;
        if blocked(eye + right * offset) {
            break;
        }
        allowed = offset;
    }
    allowed
}

/// Maximum sideways lean of the eye in metres.
pub const LEAN_DISTANCE: f32 = 0.35;

/// Maximum camera roll while leaning, in radians.
pub const LEAN_ROLL: f32 = 0.1;

/// Places the player at the spawn point once the level exists.
pub fn place_player(
    layout: Option<Res<LevelLayout>>,
    spawn: Option<Res<SpawnOverride>>,
    mut state: ResMut<PlayerState>,
) {
    let (position, yaw, pitch) = match (spawn, layout) {
        (Some(s), _) => (s.0, s.1, s.2),
        (None, Some(l)) => (l.spawn, l.spawn_yaw, 0.0),
        (None, None) => (Vec3::ZERO, 0.0, 0.0),
    };
    state.body = Body::at(position);
    state.previous = position;
    state.yaw = yaw;
    state.pitch = pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
}

/// Reads actions into the movement intent. Nothing moves while paused,
/// dead or done.
pub fn gather_intent(
    actions: Res<ActionState>,
    bindings: Res<InputBindings>,
    paused: Res<Overlay>,
    phase: Res<Phase>,
    mut intent: ResMut<MoveIntent>,
) {
    *intent = if paused.is_paused() || !phase.is_playing() {
        MoveIntent {
            crouch: intent.crouch,
            ..MoveIntent::default()
        }
    } else {
        next_intent(*intent, &actions, &bindings)
    };
}

/// Turns the view with the mouse and with scripted look input.
pub fn mouse_look(
    motion: Option<Res<AccumulatedMouseMotion>>,
    bindings: Res<InputBindings>,
    paused: Res<Overlay>,
    phase: Res<Phase>,
    policy: Res<CursorPolicy>,
    mut virtual_input: ResMut<VirtualInput>,
    mut state: ResMut<PlayerState>,
) {
    let scripted = std::mem::take(&mut virtual_input.look);
    state.turn = 0.0;
    if paused.is_paused() || !phase.is_playing() {
        return;
    }
    // Without a captured cursor (an automated run) a mouse that merely
    // passes over the window must not turn the view.
    let mouse = motion
        .filter(|_| policy.grab)
        .map_or(Vec2::ZERO, |m| m.delta);
    let delta = mouse + scripted;
    let (yaw, pitch) = apply_look(state.yaw, state.pitch, delta, &bindings);
    state.yaw = yaw;
    state.pitch = pitch;
    state.turn = turn_of(delta, &bindings);
}

/// Sends one-shot commands for pressed actions. Nothing is sent while
/// paused, nor on the frame the pause state changed, so the click that
/// resumes the game does not also swing a weapon. On the death and mission
/// screens only quickload is passed on.
pub fn send_commands(
    actions: Res<ActionState>,
    paused: Res<Overlay>,
    phase: Res<Phase>,
    mut out: MessageWriter<GameCommand>,
) {
    if paused.is_paused() || paused.is_changed() {
        return;
    }
    let playing = phase.is_playing();
    out.write_batch(
        commands_from(&actions)
            .into_iter()
            .filter(|c| playing || *c == GameCommand::QuickLoad),
    );
}

/// One fixed movement step. It never runs while paused: the fixed loop
/// is held then (see [`world_running`]).
pub fn simulate_player(
    time: Res<Time>,
    world: Res<StaticWorld>,
    tuning: Res<MoveTuning>,
    speed: Res<SpeedFactor>,
    cap: Res<SpeedCap>,
    mut intent: ResMut<MoveIntent>,
    mut state: ResMut<PlayerState>,
    block: Option<Res<crate::vitals::PlayerBlock>>,
    mut footsteps: MessageWriter<FootstepMessage>,
    mut landings: MessageWriter<LandedMessage>,
) {
    let dt = time.delta_secs();
    state.previous = state.body.position;
    let input = MoveInput {
        axis: intent.axis,
        yaw: state.yaw,
        jump: intent.jump,
        crouch: intent.crouch,
        // With the cap set or the block raised nobody runs: the step, its
        // sound and the word on screen are the walk's.
        sprint: intent.sprint && cap.0.is_none() && !block.as_ref().is_some_and(|b| b.0.raised),
    };
    intent.jump = false;
    let mut body = state.body;
    // A raised block halves the step (combat design 7).
    let factor = speed.0 * block.map_or(1.0, |b| rr_core::block::walk_factor(&b.0));
    let params = scaled_params(&tuning.0, factor, cap.0);
    let events = motor::step(
        &mut body,
        &input,
        &world.collision,
        &world.ladders,
        &params,
        dt,
    );
    let surface = surface_at(&world.zones, body.position);
    let (timer, stepped) = motor::advance_footsteps(state.footstep_timer, body.motion, dt);
    if stepped {
        footsteps.write(FootstepMessage {
            position: body.position,
            surface,
            motion: body.motion,
        });
    }
    if let Some(impact_speed) = events.landed {
        landings.write(LandedMessage {
            position: body.position,
            impact_speed,
            surface,
        });
    }
    state.body = body;
    state.footstep_timer = timer;
    state.surface = surface;
    state.stand_blocked = events.stand_blocked;
}

/// Smooths eye height and lean towards their targets.
pub fn update_posture(
    time: Res<Time>,
    intent: Res<MoveIntent>,
    tuning: Res<MoveTuning>,
    mut state: ResMut<PlayerState>,
) {
    let dt = time.delta_secs();
    let target_eye = tuning.0.eye_height(state.body.stance);
    let eye_step = 3.0 * dt;
    state.eye_height += (target_eye - state.eye_height).clamp(-eye_step, eye_step);
    let lean_step = 5.0 * dt;
    let lean_target = if state.body.grounded {
        intent.lean
    } else {
        0.0
    };
    state.lean += (lean_target - state.lean).clamp(-lean_step, lean_step);
}

/// Camera transform for the player: interpolated feet + eye + lean + look.
pub fn camera_transform(state: &PlayerState, world: &CollisionWorld, alpha: f32) -> Transform {
    let feet = state
        .previous
        .lerp(state.body.position, alpha.clamp(0.0, 1.0));
    let eye = feet + Vec3::Y * state.eye_height;
    let right = motor::right_from_yaw(state.yaw);
    let offset = lean_room(world, eye, right, state.lean * LEAN_DISTANCE, 0.12);
    let rotation = Quat::from_euler(
        EulerRot::YXZ,
        state.yaw,
        state.pitch,
        -state.lean * LEAN_ROLL,
    );
    Transform::from_translation(eye + right * offset).with_rotation(rotation)
}

/// The eye the player aims, strikes and reaches from: the camera at the
/// current fixed step, with eye height and lean (see [`camera_transform`]).
pub fn aim_eye(state: &PlayerState, world: &CollisionWorld) -> Vec3 {
    camera_transform(state, world, 1.0).translation
}

/// Moves the player camera.
pub fn follow_camera(
    fixed: Res<Time<Fixed>>,
    world: Res<StaticWorld>,
    state: Res<PlayerState>,
    mut cameras: Query<&mut Transform, With<PlayerCamera>>,
) {
    let t = camera_transform(&state, &world.collision, fixed.overstep_fraction());
    for mut transform in &mut cameras {
        *transform = t;
    }
}

/// The overlay after this frame's input. `in_play` is true while a level
/// is on screen and the mission runs; the death and mission screens and the
/// menus have their own keys. In play, the pause key opens the pause menu
/// and closes the pause menu or the journal; the journal key opens and
/// closes the journal. On the pause menu the journal key belongs to the
/// menu's Journal entry. Outside play the journal shuts, and the game stays
/// paused.
pub fn next_overlay(now: Overlay, in_play: bool, pause: bool, journal: bool) -> Overlay {
    use Overlay::{Journal, Pause};
    match (now, in_play, pause, journal) {
        (Journal, false, ..) | (Overlay::None, true, true, _) => Pause,
        (Pause | Journal, true, true, _) | (Journal, true, false, true) => Overlay::None,
        (Overlay::None, true, false, true) => Journal,
        _ => now,
    }
}

/// Handles the pause and journal keys and cursor capture. Outside the
/// level (main menu, briefing) the pause key belongs to the menu and the
/// cursor stays free. On the pause menu's controls page the pause key
/// belongs to that page: it goes back to the list.
pub fn pause_and_cursor(
    actions: Res<ActionState>,
    policy: Res<CursorPolicy>,
    phase: Res<Phase>,
    screen: Option<Res<crate::flow::Screen>>,
    pause_menu: Option<Res<crate::screens::PauseMenu>>,
    mut overlay: ResMut<Overlay>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let in_level = screen.is_none_or(|s| s.is_game());
    let on_controls = *overlay == Overlay::Pause && pause_menu.is_some_and(|m| m.controls);
    let now = next_overlay(
        *overlay,
        in_level && phase.is_playing(),
        actions.just_pressed(Action::Pause) && !on_controls,
        actions.just_pressed(Action::Journal),
    );
    if now != *overlay {
        *overlay = now;
    }
    let grab = policy.grab && in_level && !overlay.is_paused() && phase.is_playing();
    for mut options in &mut cursor {
        let mode = if grab {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
        if options.grab_mode != mode || options.visible == grab {
            options.grab_mode = mode;
            options.visible = !grab;
        }
    }
}

/// True when the world may run: the game is not paused and the level is
/// on screen (no main menu or briefing; no screen at all counts as the
/// level, for apps without the game flow).
pub fn world_may_run(paused: bool, screen: Option<crate::flow::Screen>) -> bool {
    !paused && screen.is_none_or(crate::flow::Screen::is_game)
}

/// True while the world simulation may run: not while the pause menu or a
/// menu screen is up.
pub fn world_running(paused: Res<Overlay>, screen: Option<Res<crate::flow::Screen>>) -> bool {
    world_may_run(paused.is_paused(), screen.map(|s| *s))
}

/// Stops the world clock while paused or in a menu and starts it again on
/// resume. Runs before the clock advances, so a pause set during one frame
/// holds every timer from the next frame on.
pub fn hold_world_clock(
    paused: Res<Overlay>,
    screen: Option<Res<crate::flow::Screen>>,
    mut time: ResMut<Time<Virtual>>,
) {
    if world_may_run(paused.is_paused(), screen.map(|s| *s)) {
        time.unpause();
    } else {
        time.pause();
    }
}

/// Runs the player controller.
#[derive(Debug, Default)]
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MoveTuning>()
            .init_resource::<MoveIntent>()
            .init_resource::<PlayerState>()
            .init_resource::<Overlay>()
            .init_resource::<Phase>()
            .init_resource::<SpeedFactor>()
            .init_resource::<SpeedCap>()
            .init_resource::<CursorPolicy>()
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .add_message::<FootstepMessage>()
            .add_message::<LandedMessage>()
            .add_message::<GameCommand>()
            .add_systems(
                crate::level::LevelBuild,
                place_player.after(crate::level::SpawnLevel),
            )
            .add_systems(
                PreUpdate,
                (pause_and_cursor, gather_intent, mouse_look, send_commands)
                    .chain()
                    .after(ReadInput),
            )
            .add_systems(First, hold_world_clock.before(TimeSystems))
            // The frame the game is paused already has its clock step, so
            // the fixed-step world simulation is held back as well.
            .configure_sets(
                RunFixedMainLoop,
                RunFixedMainLoopSystems::FixedMainLoop.run_if(world_running),
            )
            .add_systems(FixedUpdate, simulate_player)
            .add_systems(Update, update_posture)
            .add_systems(
                PostUpdate,
                follow_camera.before(TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::InputActionsPlugin;
    use crate::level::LevelPlugin;
    use crate::textures::{TexturePlugin, TextureSettings};
    use bevy::input::ButtonInput;
    use bevy::input::keyboard::KeyCode;
    use bevy::input::mouse::MouseButton;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn near(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() < tol
    }

    #[test]
    fn the_world_runs_only_unpaused_on_the_level_screen() {
        use crate::flow::Screen;
        assert!(world_may_run(false, None));
        assert!(world_may_run(false, Some(Screen::Game)));
        assert!(!world_may_run(true, None));
        assert!(!world_may_run(true, Some(Screen::Game)));
        assert!(!world_may_run(false, Some(Screen::MainMenu)));
        assert!(!world_may_run(
            false,
            Some(Screen::Briefing(rr_core::campaign::MissionId::Mansion))
        ));
    }

    #[test]
    fn intent_axes_and_modes() {
        let b = InputBindings::default();
        let mut a = ActionState::default();
        a.press(Action::Forward);
        a.press(Action::Left);
        a.press(Action::Sprint);
        a.press(Action::LeanRight);
        let i = next_intent(MoveIntent::default(), &a, &b);
        assert_eq!(i.axis, Vec2::new(-1.0, 1.0));
        assert!(i.sprint);
        assert!(!i.crouch);
        assert!((i.lean - 1.0).abs() < f32::EPSILON);
        let mut opposite = ActionState::default();
        opposite.press(Action::Back);
        opposite.press(Action::Right);
        opposite.press(Action::LeanLeft);
        let i = next_intent(MoveIntent::default(), &opposite, &b);
        assert_eq!(i.axis, Vec2::new(1.0, -1.0));
        assert!((i.lean + 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn jump_latches_until_consumed() {
        let b = InputBindings::default();
        let mut a = ActionState::default();
        a.press(Action::Jump);
        let i = next_intent(MoveIntent::default(), &a, &b);
        assert!(i.jump);
        a.settle();
        // Still latched on the next frame if no fixed step ran.
        let i = next_intent(i, &a, &b);
        assert!(i.jump);
        let consumed = MoveIntent { jump: false, ..i };
        assert!(!next_intent(consumed, &a, &b).jump);
    }

    #[test]
    fn crouch_hold_and_toggle() {
        let mut b = InputBindings::default();
        let mut a = ActionState::default();
        a.press(Action::Crouch);
        assert!(next_intent(MoveIntent::default(), &a, &b).crouch);
        b.crouch_toggle = true;
        let on = next_intent(MoveIntent::default(), &a, &b);
        assert!(on.crouch);
        a.settle();
        let still = next_intent(on, &a, &b);
        assert!(still.crouch);
        a.press(Action::Crouch);
        assert!(!next_intent(still, &a, &b).crouch);
    }

    #[test]
    fn look_wraps_yaw_clamps_pitch_and_inverts() {
        let mut b = InputBindings {
            mouse_sensitivity: 0.01,
            ..InputBindings::default()
        };
        let (yaw, pitch) = apply_look(0.0, 0.0, Vec2::new(10.0, 10.0), &b);
        assert!(near(yaw, std::f32::consts::TAU - 0.1, 1e-5));
        assert!(near(pitch, -0.1, 1e-6));
        let (_, up) = apply_look(0.0, 0.0, Vec2::new(0.0, -1000.0), &b);
        assert!(near(up, 1.5, 1e-6));
        b.invert_y = true;
        let (_, inv) = apply_look(0.0, 0.0, Vec2::new(0.0, 10.0), &b);
        assert!(near(inv, 0.1, 1e-6));
        // The turn is not brought into one circle: 4 rad right stay 4 rad.
        assert!(near(turn_of(Vec2::new(400.0, 3.0), &b), 4.0, 1e-6));
        assert!(near(turn_of(Vec2::new(-10.0, 0.0), &b), -0.1, 1e-6));
    }

    #[test]
    fn commands_follow_pressed_actions() {
        let mut a = ActionState::default();
        assert_eq!(commands_from(&a), Vec::<GameCommand>::new());
        for act in [
            Action::Interact,
            Action::Primary,
            Action::Cancel,
            Action::Slot1,
            Action::Slot2,
            Action::Slot3,
            Action::BroadheadArrow,
            Action::WaterArrow,
            Action::FireArrow,
            Action::BluntArrow,
            Action::PoisonArrow,
            Action::NextArrow,
            Action::PrevArrow,
            Action::Eat,
            Action::ThrowMeat,
            Action::DebugOverlay,
            Action::Map,
            Action::Inventory,
            Action::QuickSave,
            Action::QuickLoad,
        ] {
            a.press(act);
        }
        assert_eq!(
            commands_from(&a),
            vec![
                GameCommand::Interact,
                GameCommand::Primary,
                GameCommand::Cancel,
                GameCommand::SelectSlot(1),
                GameCommand::SelectSlot(2),
                GameCommand::SelectSlot(3),
                GameCommand::SelectArrow(ArrowKind::Broadhead),
                GameCommand::SelectArrow(ArrowKind::Water),
                GameCommand::SelectArrow(ArrowKind::Fire),
                GameCommand::SelectArrow(ArrowKind::Blunt),
                GameCommand::SelectArrow(ArrowKind::Poison),
                GameCommand::NextArrow,
                GameCommand::PrevArrow,
                GameCommand::Eat,
                GameCommand::ThrowMeat,
                GameCommand::ToggleDebug,
                GameCommand::ToggleMap,
                GameCommand::ToggleInventory,
                GameCommand::QuickSave,
                GameCommand::QuickLoad,
            ]
        );
    }

    #[test]
    fn lean_room_stops_at_walls() {
        let wall = Aabb::from_center(Vec3::new(1.0, 1.5, 0.0), Vec3::new(0.5, 1.5, 2.0));
        let world = CollisionWorld::new(vec![wall]);
        let eye = Vec3::new(0.0, 1.6, 0.0);
        // Free to the left, blocked 0.38 m to the right (wall at 0.5 - margin 0.12).
        assert!(near(
            lean_room(&world, eye, Vec3::X, -0.35, 0.12),
            -0.35,
            1e-6
        ));
        let right = lean_room(&world, eye, Vec3::X, 0.35, 0.12);
        assert!((0.3..=0.38).contains(&right), "{right}");
        let pressed = lean_room(&world, Vec3::new(0.45, 1.6, 0.0), Vec3::X, 0.35, 0.12);
        assert!(near(pressed, 0.0, 1e-6));
    }

    #[test]
    fn overlay_transitions() {
        use Overlay::{Journal, Pause};
        let none = Overlay::None;
        // (now, in play, pause key, journal key) -> next
        // The pause key opens the pause menu and closes it or the journal.
        assert_eq!(next_overlay(none, true, true, false), Pause);
        assert_eq!(next_overlay(Pause, true, true, false), none);
        assert_eq!(next_overlay(Journal, true, true, false), none);
        // Both keys at once from play: the pause key wins.
        assert_eq!(next_overlay(none, true, true, true), Pause);
        assert_eq!(next_overlay(Pause, true, true, true), none);
        assert_eq!(next_overlay(Journal, true, true, true), none);
        // The journal key opens and closes the journal.
        assert_eq!(next_overlay(none, true, false, true), Journal);
        assert_eq!(next_overlay(Journal, true, false, true), none);
        // On the pause menu it belongs to the menu's Journal entry.
        assert_eq!(next_overlay(Pause, true, false, true), Pause);
        // No key: nothing changes. A click does not resume either: the
        // pause menu has buttons for that.
        for now in [none, Pause, Journal] {
            assert_eq!(next_overlay(now, true, false, false), now);
        }
        // Outside play (death, mission screens, menus) the keys do
        // nothing, and the journal shuts while the game stays paused.
        for (pause, journal) in [(true, true), (true, false), (false, true), (false, false)] {
            assert_eq!(next_overlay(none, false, pause, journal), none);
            assert_eq!(next_overlay(Pause, false, pause, journal), Pause);
            assert_eq!(next_overlay(Journal, false, pause, journal), Pause);
        }
        assert!(!none.is_paused());
        assert!(Pause.is_paused());
        assert!(Journal.is_paused());
    }

    #[test]
    fn phases_and_speed_scaling() {
        assert!(Phase::Playing.is_playing());
        assert!(!Phase::Dead.is_playing());
        assert!(!Phase::Complete.is_playing());
        assert_eq!(Phase::default(), Phase::Playing);
        assert!((SpeedFactor::default().0 - 1.0).abs() < f32::EPSILON);
        let p = MoveParams::default();
        let half = scaled_params(&p, 0.5, None);
        assert!(near(half.walk_speed, p.walk_speed * 0.5, 1e-6));
        assert!(near(half.sprint_speed, p.sprint_speed * 0.5, 1e-6));
        assert!(near(half.crouch_speed, p.crouch_speed * 0.5, 1e-6));
        assert!(near(half.climb_speed, p.climb_speed, 1e-6));
        assert!(near(half.jump_speed, p.jump_speed, 1e-6));
        // The cap of a drawn bow is the crouch speed, and holds every pace
        // after the factor: what is slower stays slower.
        assert_eq!(SpeedCap::default().0, None);
        assert!(near(DRAWN_BOW_SPEED, p.crouch_speed, 1e-6));
        let capped = scaled_params(&p, 1.0, Some(DRAWN_BOW_SPEED));
        assert!(near(capped.walk_speed, 1.6, 1e-6));
        assert!(near(capped.sprint_speed, 1.6, 1e-6));
        assert!(near(capped.crouch_speed, 1.6, 1e-6));
        assert!(near(capped.climb_speed, 1.6, 1e-6));
        assert!(near(capped.jump_speed, p.jump_speed, 1e-6));
        // The motor holds the real speed to the cap too, not only the
        // speed it aims for; without a cap there is no bound.
        assert_eq!(capped.speed_cap, 1.6);
        assert_eq!(half.speed_cap, f32::INFINITY);
        let slow = scaled_params(&p, 0.5, Some(DRAWN_BOW_SPEED));
        assert!(near(slow.walk_speed, 1.5, 1e-6));
        assert!(near(slow.sprint_speed, 1.6, 1e-6));
        assert!(near(slow.crouch_speed, 0.8, 1e-6));
    }

    #[test]
    fn camera_interpolates_and_applies_eye_and_lean() {
        let mut s = PlayerState {
            previous: Vec3::ZERO,
            eye_height: 1.6,
            ..PlayerState::default()
        };
        s.body.position = Vec3::new(1.0, 0.0, 0.0);
        let world = CollisionWorld::default();
        let t = camera_transform(&s, &world, 0.25);
        assert!(t.translation.abs_diff_eq(Vec3::new(0.25, 1.6, 0.0), 1e-6));
        let t = camera_transform(&s, &world, 7.0);
        assert!(t.translation.abs_diff_eq(Vec3::new(1.0, 1.6, 0.0), 1e-6));
        s.lean = 1.0;
        let t = camera_transform(&s, &world, 1.0);
        assert!(
            t.translation
                .abs_diff_eq(Vec3::new(1.0 + LEAN_DISTANCE, 1.6, 0.0), 1e-6)
        );
        let (_, _, roll) = t.rotation.to_euler(EulerRot::YXZ);
        assert!(near(roll, -LEAN_ROLL, 1e-5));
    }

    #[test]
    fn state_accessors() {
        let mut s = PlayerState::default();
        s.body.grounded = true;
        s.body.position = Vec3::ONE;
        s.body.stance = Stance::Crouching;
        s.body.motion = Motion::Sneaking;
        assert!(s.grounded());
        assert_eq!(s.position(), Vec3::ONE);
        assert_eq!(s.stance(), Stance::Crouching);
        assert_eq!(s.motion(), Motion::Sneaking);
        assert!(CursorPolicy::default().grab);
    }

    #[derive(Resource, Default)]
    struct Heard(Vec<SurfaceKind>);

    #[derive(Resource, Default)]
    struct Landings(usize);

    #[derive(Resource, Default)]
    struct Got(Vec<GameCommand>);

    /// Headless game with the level, input and player plugins.
    fn game(frame: Duration) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .insert_resource(TextureSettings { max_size: 8 })
            .insert_resource(TimeUpdateStrategy::ManualDuration(frame))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_plugins((InputActionsPlugin, TexturePlugin, LevelPlugin, PlayerPlugin));
        app.world_mut().spawn((PlayerCamera, Transform::default()));
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
    }

    fn release_all(app: &mut App) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release_all();
        keys.clear();
    }

    fn run(app: &mut App, frames: usize) {
        for _ in 0..frames {
            app.update();
            // Without the input plugin nothing clears "just pressed".
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .clear();
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .clear();
        }
    }

    #[test]
    fn spawns_at_the_level_start_and_walks_out_of_the_hideout() {
        let mut app = game(Duration::from_millis(16));
        run(&mut app, 3);
        let layout = app.world().resource::<LevelLayout>().clone();
        let start = app.world().resource::<PlayerState>().position();
        assert!(start.distance(layout.spawn) < 0.05, "{start}");
        assert!(near(
            app.world().resource::<PlayerState>().yaw,
            layout.spawn_yaw,
            1e-6
        ));
        press(&mut app, KeyCode::KeyW);
        run(&mut app, 240);
        let s = *app.world().resource::<PlayerState>();
        assert!(s.position().z > -8.0, "{}", s.position());
        assert_eq!(s.motion(), Motion::Walking);
        assert!(s.grounded());
        let cam = app
            .world_mut()
            .query_filtered::<&Transform, With<PlayerCamera>>()
            .single(app.world())
            .unwrap();
        assert!(near(cam.translation.y, s.position().y + s.eye_height, 0.05));
    }

    #[test]
    fn footsteps_report_the_surface() {
        let mut app = game(Duration::from_millis(16));
        app.insert_resource(SpawnOverride(Vec3::new(0.0, 0.0, 12.0), 0.0, 0.0));
        app.init_resource::<Heard>();
        app.add_systems(
            Update,
            |mut r: MessageReader<FootstepMessage>, mut h: ResMut<Heard>| {
                h.0.extend(r.read().map(|m| m.surface));
            },
        );
        run(&mut app, 3);
        press(&mut app, KeyCode::KeyW);
        run(&mut app, 120);
        let heard = &app.world().resource::<Heard>().0;
        assert!(heard.len() >= 2, "{heard:?}");
        assert_eq!(heard[0], SurfaceKind::Cobble);
    }

    #[test]
    fn a_jump_press_is_not_lost_between_fixed_steps() {
        // 5 ms frames: most frames run no fixed step at 60 Hz.
        let mut app = game(Duration::from_millis(5));
        app.insert_resource(SpawnOverride(Vec3::new(10.0, 0.0, 8.0), 0.0, 0.0));
        run(&mut app, 20);
        assert!(app.world().resource::<PlayerState>().grounded());
        press(&mut app, KeyCode::Space);
        run(&mut app, 1);
        release_all(&mut app);
        run(&mut app, 12);
        let s = *app.world().resource::<PlayerState>();
        assert!(s.position().y > 0.1, "{}", s.position());
    }

    #[test]
    fn a_long_frame_jumps_only_once() {
        // 50 ms frames: three fixed steps per frame consume one press once.
        let mut app = game(Duration::from_millis(50));
        app.insert_resource(SpawnOverride(Vec3::new(10.0, 0.0, 8.0), 0.0, 0.0));
        app.init_resource::<Landings>();
        app.add_systems(
            Update,
            |mut r: MessageReader<LandedMessage>, mut l: ResMut<Landings>| {
                l.0 += r.read().count();
            },
        );
        run(&mut app, 10);
        app.world_mut().resource_mut::<Landings>().0 = 0;
        press(&mut app, KeyCode::Space);
        run(&mut app, 1);
        // Keep holding: holding must not re-jump.
        run(&mut app, 40);
        assert_eq!(app.world().resource::<Landings>().0, 1);
        assert!(!app.world().resource::<MoveIntent>().jump);
    }

    #[test]
    fn escape_pauses_and_freezes_movement() {
        let mut app = game(Duration::from_millis(16));
        app.insert_resource(SpawnOverride(Vec3::new(10.0, 0.0, 8.0), 0.0, 0.0));
        run(&mut app, 3);
        press(&mut app, KeyCode::Escape);
        run(&mut app, 1);
        assert!(app.world().resource::<Overlay>().is_paused());
        release_all(&mut app);
        press(&mut app, KeyCode::KeyW);
        run(&mut app, 30);
        let p = app.world().resource::<PlayerState>().position();
        assert!(near(p.z, 8.0, 1e-3), "{p}");
        app.insert_resource(Overlay::None);
        run(&mut app, 30);
        assert!(!app.world().resource::<Overlay>().is_paused());
        assert!(app.world().resource::<PlayerState>().position().z < 7.5);
        // Dead players do not walk either.
        app.insert_resource(Phase::Dead);
        let before = app.world().resource::<PlayerState>().position();
        run(&mut app, 30);
        let after = app.world().resource::<PlayerState>().position();
        assert!(after.distance(before) < 0.2, "{before} -> {after}");
    }

    #[test]
    fn cursor_is_grabbed_only_while_playing() {
        let mut app = game(Duration::from_millis(16));
        let window = app
            .world_mut()
            .spawn((PrimaryWindow, CursorOptions::default()))
            .id();
        run(&mut app, 2);
        let grabbed = app.world().get::<CursorOptions>(window).unwrap().clone();
        assert_eq!(grabbed.grab_mode, CursorGrabMode::Locked);
        assert!(!grabbed.visible);
        press(&mut app, KeyCode::Escape);
        run(&mut app, 1);
        let free = app.world().get::<CursorOptions>(window).unwrap().clone();
        assert_eq!(free.grab_mode, CursorGrabMode::None);
        assert!(free.visible);
        app.insert_resource(CursorPolicy { grab: false });
        release_all(&mut app);
        app.insert_resource(Overlay::None);
        run(&mut app, 2);
        assert!(!app.world().resource::<Overlay>().is_paused());
        assert_eq!(
            app.world().get::<CursorOptions>(window).unwrap().grab_mode,
            CursorGrabMode::None
        );
        // The death screen frees the cursor even when grabbing is allowed.
        app.insert_resource(CursorPolicy { grab: true });
        app.insert_resource(Phase::Dead);
        run(&mut app, 1);
        assert!(app.world().get::<CursorOptions>(window).unwrap().visible);
        // A cursor that is free but hidden is shown again.
        app.world_mut()
            .get_mut::<CursorOptions>(window)
            .unwrap()
            .visible = false;
        run(&mut app, 1);
        let shown = app.world().get::<CursorOptions>(window).unwrap().clone();
        assert_eq!(shown.grab_mode, CursorGrabMode::None);
        assert!(shown.visible);
    }

    #[test]
    fn mouse_motion_turns_the_view_unless_paused() {
        let mut app = game(Duration::from_millis(16));
        app.insert_resource(AccumulatedMouseMotion {
            delta: Vec2::new(-100.0, 0.0),
        });
        run(&mut app, 3);
        let yaw = app.world().resource::<PlayerState>().yaw;
        let layout_yaw = app.world().resource::<LevelLayout>().spawn_yaw;
        assert!(yaw > layout_yaw, "{yaw}");
        // The turn of each frame is kept as the mouse made it: to the left.
        let turn = app.world().resource::<PlayerState>().turn;
        assert!(near(turn, -0.22, 1e-6), "{turn}");
        app.insert_resource(Overlay::Pause);
        run(&mut app, 3);
        assert!(near(app.world().resource::<PlayerState>().yaw, yaw, 1e-6));
        assert_eq!(app.world().resource::<PlayerState>().turn, 0.0);
        app.insert_resource(Overlay::None);
        app.insert_resource(CursorPolicy { grab: false });
        run(&mut app, 3);
        assert!(near(app.world().resource::<PlayerState>().yaw, yaw, 1e-6));
        assert_eq!(app.world().resource::<PlayerState>().turn, 0.0);
        // Scripted look turns the view even without a captured cursor, once.
        app.world_mut().resource_mut::<VirtualInput>().look = Vec2::new(-100.0, 0.0);
        run(&mut app, 1);
        assert!(near(
            app.world().resource::<PlayerState>().turn,
            -0.22,
            1e-6
        ));
        run(&mut app, 2);
        assert_eq!(app.world().resource::<PlayerState>().turn, 0.0);
        let turned = app.world().resource::<PlayerState>().yaw;
        assert!(near(turned, yaw + 0.22, 1e-4), "{turned}");
        assert_eq!(app.world().resource::<VirtualInput>().look, Vec2::ZERO);
        app.insert_resource(Phase::Complete);
        app.world_mut().resource_mut::<VirtualInput>().look = Vec2::new(-100.0, 0.0);
        run(&mut app, 1);
        assert!(near(
            app.world().resource::<PlayerState>().yaw,
            turned,
            1e-6
        ));
    }

    #[test]
    fn crouching_lowers_the_eyes_and_leaning_shifts_them() {
        let mut app = game(Duration::from_millis(16));
        app.insert_resource(SpawnOverride(Vec3::new(10.0, 0.0, 8.0), 0.0, 0.0));
        run(&mut app, 3);
        press(&mut app, KeyCode::KeyC);
        press(&mut app, KeyCode::KeyE);
        run(&mut app, 60);
        let s = *app.world().resource::<PlayerState>();
        assert_eq!(s.stance(), Stance::Crouching);
        assert!(near(s.eye_height, 0.88, 1e-3));
        assert!(near(s.lean, 1.0, 1e-6));
    }

    #[test]
    fn commands_are_sent_while_playing_only() {
        let mut app = game(Duration::from_millis(16));
        app.init_resource::<Got>();
        app.add_systems(
            Update,
            |mut r: MessageReader<GameCommand>, mut g: ResMut<Got>| {
                g.0.extend(r.read().copied());
            },
        );
        run(&mut app, 2);
        press(&mut app, KeyCode::F5);
        run(&mut app, 1);
        assert_eq!(
            app.world().resource::<Got>().0,
            vec![GameCommand::QuickSave]
        );
        app.insert_resource(Overlay::Pause);
        press(&mut app, KeyCode::F9);
        run(&mut app, 1);
        assert_eq!(
            app.world().resource::<Got>().0,
            vec![GameCommand::QuickSave]
        );
        // The frame play resumes sends nothing, so the resume click is not
        // also an attack.
        release_all(&mut app);
        app.insert_resource(Overlay::None);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        run(&mut app, 1);
        assert!(!app.world().resource::<Overlay>().is_paused());
        assert_eq!(
            app.world().resource::<Got>().0,
            vec![GameCommand::QuickSave]
        );
        // The next click while playing is.
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        run(&mut app, 1);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        run(&mut app, 1);
        assert_eq!(
            app.world().resource::<Got>().0,
            vec![GameCommand::QuickSave, GameCommand::Primary]
        );
        // On the death screen only quickload gets through.
        release_all(&mut app);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        run(&mut app, 1);
        app.insert_resource(Phase::Dead);
        press(&mut app, KeyCode::F5);
        press(&mut app, KeyCode::F9);
        run(&mut app, 1);
        assert_eq!(
            app.world().resource::<Got>().0,
            vec![
                GameCommand::QuickSave,
                GameCommand::Primary,
                GameCommand::QuickLoad
            ]
        );
    }

    #[test]
    fn without_a_level_the_player_starts_at_the_origin() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<PlayerState>()
            .add_systems(Startup, place_player);
        app.world_mut().resource_mut::<PlayerState>().body.position = Vec3::ONE;
        app.update();
        assert_eq!(app.world().resource::<PlayerState>().position(), Vec3::ZERO);
        assert_eq!(app.world().resource::<PlayerState>().pitch, 0.0);
    }

    #[test]
    fn a_spawn_override_sets_the_pitch_within_the_limit() {
        let place = |pitch: f32| {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .init_resource::<PlayerState>()
                .insert_resource(SpawnOverride(Vec3::new(1.0, 0.0, 2.0), 0.5, pitch))
                .add_systems(Startup, place_player);
            app.update();
            let state = app.world().resource::<PlayerState>();
            assert_eq!(state.position(), Vec3::new(1.0, 0.0, 2.0));
            assert!(near(state.yaw, 0.5, 1e-6));
            state.pitch
        };
        assert!(near(place(0.35), 0.35, 1e-6));
        assert!(near(place(-0.2), -0.2, 1e-6));
        // Straight up or down is clamped like the mouse look.
        assert!(near(place(3.0), PITCH_LIMIT, 1e-6));
        assert!(near(place(-3.0), -PITCH_LIMIT, 1e-6));
    }
}
