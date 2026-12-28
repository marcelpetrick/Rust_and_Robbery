// SPDX-License-Identifier: GPL-3.0-or-later
//! Remappable input: logical actions, their default bindings, and a resource
//! that holds this frame's action state for every other system to read.
//!
//! Physical keys, mouse buttons and the mouse wheel are merged with
//! [`VirtualInput`], a second "keyboard" that scripted play (the autoplay
//! run and tests) presses. Both go through the same [`ActionState`], so the
//! game cannot tell them apart.

use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseButton};
use bevy::input::{ButtonInput, InputSystems};
use bevy::prelude::*;
use rr_core::inventory::ArrowKind;
use std::collections::{HashMap, HashSet};

/// The action that nocks each arrow kind, in quiver order.
pub const ARROW_ACTIONS: [(Action, ArrowKind); 5] = [
    (Action::BroadheadArrow, ArrowKind::Broadhead),
    (Action::WaterArrow, ArrowKind::Water),
    (Action::FireArrow, ArrowKind::Fire),
    (Action::BluntArrow, ArrowKind::Blunt),
    (Action::PoisonArrow, ArrowKind::Poison),
];

/// The default key of an arrow kind: the digit of its slot number.
fn arrow_key(kind: ArrowKind) -> KeyCode {
    match kind.slot_number() {
        4 => KeyCode::Digit4,
        5 => KeyCode::Digit5,
        6 => KeyCode::Digit6,
        7 => KeyCode::Digit7,
        _ => KeyCode::Digit8,
    }
}

/// Everything the player can ask the game to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    /// Walk forwards.
    Forward,
    /// Walk backwards.
    Back,
    /// Step left.
    Left,
    /// Step right.
    Right,
    /// Jump, or mantle when facing a ledge.
    Jump,
    /// Crouch (hold or toggle).
    Crouch,
    /// Sprint while held.
    Sprint,
    /// Lean left while held.
    LeanLeft,
    /// Lean right while held.
    LeanRight,
    /// Interact, pick up, use a door.
    Interact,
    /// Attack: swing, or draw the bow while held.
    Primary,
    /// Ease a drawn bow without shooting.
    Cancel,
    /// Select equipment slot 1.
    Slot1,
    /// Select equipment slot 2.
    Slot2,
    /// Select equipment slot 3.
    Slot3,
    /// Nock a broadhead arrow (and take up the bow).
    BroadheadArrow,
    /// Nock a water arrow.
    WaterArrow,
    /// Nock a fire arrow.
    FireArrow,
    /// Nock a blunt arrow.
    BluntArrow,
    /// Nock a poison arrow.
    PoisonArrow,
    /// Next arrow kind.
    NextArrow,
    /// Previous arrow kind.
    PrevArrow,
    /// Eat something from the satchel.
    Eat,
    /// Throw (or drop) a piece of meat for a dog.
    ThrowMeat,
    /// Open the map.
    Map,
    /// Show the objectives at a glance, without stopping the game.
    Inventory,
    /// Open the journal: the task, a hint and what is done. Stops the game.
    Journal,
    /// Quicksave.
    QuickSave,
    /// Quickload.
    QuickLoad,
    /// Restart the mission (from the death screen).
    Restart,
    /// Show the guard debug overlay.
    DebugOverlay,
    /// Pause and release the mouse.
    Pause,
    /// Leave the game (from the pause menu only).
    Quit,
}

/// Direction of a mouse wheel notch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WheelDir {
    /// Away from the player.
    Up,
    /// Towards the player.
    Down,
}

/// A physical input that can trigger an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Binding {
    /// A keyboard key.
    Key(KeyCode),
    /// A mouse button.
    Mouse(MouseButton),
    /// A turn of the mouse wheel (one frame long).
    Wheel(WheelDir),
}

impl Binding {
    /// Short label for hints and menus. Plain ASCII so every font can show it.
    pub fn label(self) -> String {
        match self {
            Self::Key(k) => key_label(k),
            Self::Mouse(MouseButton::Left) => "Left Mouse".to_string(),
            Self::Mouse(MouseButton::Right) => "Right Mouse".to_string(),
            Self::Mouse(MouseButton::Middle) => "Middle Mouse".to_string(),
            Self::Mouse(other) => format!("{other:?} Mouse"),
            Self::Wheel(WheelDir::Up) => "Wheel Up".to_string(),
            Self::Wheel(WheelDir::Down) => "Wheel Down".to_string(),
        }
    }
}

/// Readable name of a key, for example `KeyW` becomes `W`.
pub fn key_label(key: KeyCode) -> String {
    let raw = format!("{key:?}");
    let named = match key {
        KeyCode::ControlLeft | KeyCode::ControlRight => "Ctrl",
        KeyCode::ShiftLeft | KeyCode::ShiftRight => "Shift",
        KeyCode::Space => "Space",
        KeyCode::Escape => "Esc",
        KeyCode::ArrowUp => "Up",
        KeyCode::ArrowDown => "Down",
        KeyCode::ArrowLeft => "Left",
        KeyCode::ArrowRight => "Right",
        _ => "",
    };
    if !named.is_empty() {
        return named.to_string();
    }
    raw.strip_prefix("Key")
        .or_else(|| raw.strip_prefix("Digit"))
        .unwrap_or(&raw)
        .to_string()
}

/// Player-editable mapping from actions to inputs, plus look options.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct InputBindings {
    /// Inputs bound to each action. Several inputs may share one action.
    pub map: HashMap<Action, Vec<Binding>>,
    /// Radians of view rotation per pixel of mouse motion.
    pub mouse_sensitivity: f32,
    /// Invert vertical look.
    pub invert_y: bool,
    /// Crouch toggles on press instead of being held.
    pub crouch_toggle: bool,
}

impl Default for InputBindings {
    fn default() -> Self {
        use Binding::{Key, Mouse, Wheel};
        let arrows = ARROW_ACTIONS.map(|(action, kind)| (action, vec![Key(arrow_key(kind))]));
        let map = [
            (
                Action::Forward,
                vec![Key(KeyCode::KeyW), Key(KeyCode::ArrowUp)],
            ),
            (
                Action::Back,
                vec![Key(KeyCode::KeyS), Key(KeyCode::ArrowDown)],
            ),
            (
                Action::Left,
                vec![Key(KeyCode::KeyA), Key(KeyCode::ArrowLeft)],
            ),
            (
                Action::Right,
                vec![Key(KeyCode::KeyD), Key(KeyCode::ArrowRight)],
            ),
            (Action::Jump, vec![Key(KeyCode::Space)]),
            (
                Action::Crouch,
                vec![
                    Key(KeyCode::ControlLeft),
                    Key(KeyCode::ControlRight),
                    Key(KeyCode::KeyC),
                ],
            ),
            (
                Action::Sprint,
                vec![Key(KeyCode::ShiftLeft), Key(KeyCode::ShiftRight)],
            ),
            (Action::LeanLeft, vec![Key(KeyCode::KeyQ)]),
            (Action::LeanRight, vec![Key(KeyCode::KeyE)]),
            (Action::Interact, vec![Key(KeyCode::KeyF)]),
            (Action::Primary, vec![Mouse(MouseButton::Left)]),
            (Action::Cancel, vec![Mouse(MouseButton::Right)]),
            (Action::Slot1, vec![Key(KeyCode::Digit1)]),
            (Action::Slot2, vec![Key(KeyCode::Digit2)]),
            (Action::Slot3, vec![Key(KeyCode::Digit3)]),
            (Action::NextArrow, vec![Wheel(WheelDir::Down)]),
            (Action::PrevArrow, vec![Wheel(WheelDir::Up)]),
            (Action::Eat, vec![Key(KeyCode::KeyH)]),
            (Action::ThrowMeat, vec![Key(KeyCode::KeyG)]),
            (Action::Map, vec![Key(KeyCode::KeyM)]),
            (Action::Inventory, vec![Key(KeyCode::Tab)]),
            (Action::Journal, vec![Key(KeyCode::KeyJ)]),
            (Action::QuickSave, vec![Key(KeyCode::F5)]),
            (Action::QuickLoad, vec![Key(KeyCode::F9)]),
            (Action::Restart, vec![Key(KeyCode::KeyR)]),
            (Action::DebugOverlay, vec![Key(KeyCode::F3)]),
            (Action::Pause, vec![Key(KeyCode::Escape)]),
            (Action::Quit, vec![Key(KeyCode::KeyQ)]),
        ]
        .into_iter()
        .chain(arrows)
        .collect();
        Self {
            map,
            mouse_sensitivity: 0.0022,
            invert_y: false,
            crouch_toggle: false,
        }
    }
}

impl InputBindings {
    /// Replaces every binding of `action` with a single input.
    pub fn rebind(&mut self, action: Action, binding: Binding) {
        self.map.insert(action, vec![binding]);
    }

    /// Inputs bound to `action` (empty if unbound).
    pub fn bindings(&self, action: Action) -> &[Binding] {
        self.map.get(&action).map_or(&[], Vec::as_slice)
    }

    /// Label of the first input bound to `action`, or "(unbound)".
    pub fn label(&self, action: Action) -> String {
        self.bindings(action)
            .first()
            .map_or_else(|| "(unbound)".to_string(), |b| b.label())
    }

    /// Label for an action name in a hint (`"move"`, `"interact"`,
    /// `"slot_3"`, `"map"`...). Movement shows all four direction keys.
    pub fn label_for_name(&self, name: &str) -> String {
        let action = match name {
            "move" => {
                return [Action::Forward, Action::Left, Action::Back, Action::Right]
                    .iter()
                    .map(|a| self.label(*a))
                    .collect::<Vec<_>>()
                    .join(" ");
            }
            "sprint" => Action::Sprint,
            "crouch" => Action::Crouch,
            "jump" => Action::Jump,
            "interact" => Action::Interact,
            "attack" => Action::Primary,
            "cancel" => Action::Cancel,
            "slot_1" => Action::Slot1,
            "slot_2" => Action::Slot2,
            "slot_3" => Action::Slot3,
            "forward" => Action::Forward,
            "map" => Action::Map,
            "journal" => Action::Journal,
            "inventory" => Action::Inventory,
            "throw_meat" => Action::ThrowMeat,
            _ => return format!("[{name}]"),
        };
        self.label(action)
    }
}

/// A second, scriptable keyboard: actions held here count as held keys.
///
/// `look` is a mouse movement in pixels applied once on the next frame.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct VirtualInput {
    /// Actions held this frame.
    pub held: HashSet<Action>,
    /// Mouse movement to apply this frame, in pixels.
    pub look: Vec2,
    previous: HashSet<Action>,
}

impl VirtualInput {
    /// Holds or releases one action.
    pub fn set(&mut self, action: Action, down: bool) {
        if down {
            self.held.insert(action);
        } else {
            self.held.remove(&action);
        }
    }

    /// Releases every action.
    pub fn release_all(&mut self) {
        self.held.clear();
    }
}

/// Snapshot of which actions are held, which started and which ended this frame.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionState {
    held: HashSet<Action>,
    just_pressed: HashSet<Action>,
    just_released: HashSet<Action>,
}

impl ActionState {
    /// True while any input for `action` is down.
    pub fn held(&self, action: Action) -> bool {
        self.held.contains(&action)
    }

    /// True on the frame an input for `action` went down.
    pub fn just_pressed(&self, action: Action) -> bool {
        self.just_pressed.contains(&action)
    }

    /// True on the frame the last input for `action` came up.
    pub fn just_released(&self, action: Action) -> bool {
        self.just_released.contains(&action)
    }

    /// Builds the state from raw keyboard, mouse and wheel input.
    pub fn from_input(
        bindings: &InputBindings,
        keys: &ButtonInput<KeyCode>,
        mouse: &ButtonInput<MouseButton>,
        wheel: f32,
    ) -> Self {
        let mut state = Self::default();
        for (&action, list) in &bindings.map {
            for binding in list {
                let (down, started, ended) = match *binding {
                    Binding::Key(k) => {
                        (keys.pressed(k), keys.just_pressed(k), keys.just_released(k))
                    }
                    Binding::Mouse(b) => (
                        mouse.pressed(b),
                        mouse.just_pressed(b),
                        mouse.just_released(b),
                    ),
                    Binding::Wheel(WheelDir::Up) => (wheel > 0.0, wheel > 0.0, false),
                    Binding::Wheel(WheelDir::Down) => (wheel < 0.0, wheel < 0.0, false),
                };
                if down {
                    state.held.insert(action);
                }
                if started {
                    state.just_pressed.insert(action);
                }
                if ended {
                    state.just_released.insert(action);
                }
            }
        }
        // An action is only released when no other input still holds it.
        let held = state.held.clone();
        state.just_released.retain(|a| !held.contains(a));
        state
    }

    /// Adds the scripted keyboard: newly held actions are "just pressed",
    /// actions it let go of (and nothing else holds) are "just released".
    pub fn merge_virtual(&mut self, held: &HashSet<Action>, previous: &HashSet<Action>) {
        for &a in held {
            if !previous.contains(&a) {
                self.just_pressed.insert(a);
            }
            self.held.insert(a);
            self.just_released.remove(&a);
        }
        for &a in previous {
            if !held.contains(&a) && !self.held.contains(&a) {
                self.just_released.insert(a);
            }
        }
    }

    /// Marks an action as held and just pressed (used by tests and replays).
    pub fn press(&mut self, action: Action) {
        self.held.insert(action);
        self.just_pressed.insert(action);
    }

    /// Ends the "just pressed" and "just released" phase while keeping held actions.
    pub fn settle(&mut self) {
        self.just_pressed.clear();
        self.just_released.clear();
    }
}

/// Reads the keyboard, mouse, wheel and [`VirtualInput`] into
/// [`ActionState`]. Missing input resources (as in headless tests) count as
/// nothing pressed.
pub fn update_action_state(
    bindings: Res<InputBindings>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    scroll: Option<Res<AccumulatedMouseScroll>>,
    mut virtual_input: ResMut<VirtualInput>,
    mut state: ResMut<ActionState>,
) {
    let no_keys = ButtonInput::<KeyCode>::default();
    let no_mouse = ButtonInput::<MouseButton>::default();
    let wheel = scroll.map_or(0.0, |s| s.delta.y);
    let mut next = ActionState::from_input(
        &bindings,
        keys.as_deref().unwrap_or(&no_keys),
        mouse.as_deref().unwrap_or(&no_mouse),
        wheel,
    );
    let v = &mut *virtual_input;
    next.merge_virtual(&v.held, &v.previous);
    v.previous.clone_from(&v.held);
    *state = next;
}

/// System set that fills [`ActionState`]; read actions after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadInput;

/// Registers bindings and the per-frame action snapshot.
#[derive(Debug, Default)]
pub struct InputActionsPlugin;

impl Plugin for InputActionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InputBindings>()
            .init_resource::<ActionState>()
            .init_resource::<VirtualInput>()
            .add_systems(
                PreUpdate,
                update_action_state.in_set(ReadInput).after(InputSystems),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::mouse::MouseScrollUnit;

    #[test]
    fn defaults_follow_the_vision_controls() {
        let b = InputBindings::default();
        assert_eq!(
            b.bindings(Action::Forward),
            &[Binding::Key(KeyCode::KeyW), Binding::Key(KeyCode::ArrowUp)]
        );
        assert_eq!(b.bindings(Action::Pause), &[Binding::Key(KeyCode::Escape)]);
        assert_eq!(b.bindings(Action::Quit), &[Binding::Key(KeyCode::KeyQ)]);
        assert_eq!(
            b.bindings(Action::Primary),
            &[Binding::Mouse(MouseButton::Left)]
        );
        assert_eq!(
            b.bindings(Action::Cancel),
            &[Binding::Mouse(MouseButton::Right)]
        );
        assert_eq!(b.bindings(Action::Restart), &[Binding::Key(KeyCode::KeyR)]);
        assert_eq!(
            b.bindings(Action::NextArrow),
            &[Binding::Wheel(WheelDir::Down)]
        );
        assert_eq!(b.bindings(Action::QuickLoad), &[Binding::Key(KeyCode::F9)]);
        assert_eq!(
            b.bindings(Action::ThrowMeat),
            &[Binding::Key(KeyCode::KeyG)]
        );
        assert_eq!(b.bindings(Action::Inventory), &[Binding::Key(KeyCode::Tab)]);
        assert_eq!(b.bindings(Action::Journal), &[Binding::Key(KeyCode::KeyJ)]);
        assert_eq!(b.map.len(), 33);
        let digits = [
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
        ];
        for ((action, kind), key) in ARROW_ACTIONS.into_iter().zip(digits) {
            assert_eq!(b.bindings(action), &[Binding::Key(key)], "{kind:?}");
        }
        assert!(!b.invert_y);
        assert!(!b.crouch_toggle);
        assert!((b.mouse_sensitivity - 0.0022).abs() < f32::EPSILON);
    }

    #[test]
    fn labels_are_short_and_ascii() {
        assert_eq!(key_label(KeyCode::KeyW), "W");
        assert_eq!(key_label(KeyCode::Digit3), "3");
        assert_eq!(key_label(KeyCode::F5), "F5");
        assert_eq!(key_label(KeyCode::ControlLeft), "Ctrl");
        assert_eq!(key_label(KeyCode::ShiftRight), "Shift");
        assert_eq!(key_label(KeyCode::Space), "Space");
        assert_eq!(key_label(KeyCode::Escape), "Esc");
        assert_eq!(key_label(KeyCode::ArrowUp), "Up");
        assert_eq!(key_label(KeyCode::ArrowDown), "Down");
        assert_eq!(key_label(KeyCode::ArrowLeft), "Left");
        assert_eq!(key_label(KeyCode::ArrowRight), "Right");
        assert_eq!(key_label(KeyCode::Tab), "Tab");
        assert_eq!(Binding::Mouse(MouseButton::Left).label(), "Left Mouse");
        assert_eq!(Binding::Mouse(MouseButton::Right).label(), "Right Mouse");
        assert_eq!(Binding::Mouse(MouseButton::Middle).label(), "Middle Mouse");
        assert_eq!(Binding::Mouse(MouseButton::Back).label(), "Back Mouse");
        assert_eq!(Binding::Wheel(WheelDir::Up).label(), "Wheel Up");
        assert_eq!(Binding::Wheel(WheelDir::Down).label(), "Wheel Down");
        let b = InputBindings::default();
        for list in b.map.values() {
            for binding in list {
                assert!(binding.label().is_ascii(), "{binding:?}");
            }
        }
    }

    #[test]
    fn tutorial_names_map_to_real_keys() {
        let mut b = InputBindings::default();
        assert_eq!(b.label_for_name("move"), "W A S D");
        assert_eq!(b.label_for_name("sprint"), "Shift");
        assert_eq!(b.label_for_name("crouch"), "Ctrl");
        assert_eq!(b.label_for_name("jump"), "Space");
        assert_eq!(b.label_for_name("interact"), "F");
        assert_eq!(b.label_for_name("attack"), "Left Mouse");
        assert_eq!(b.label_for_name("slot_1"), "1");
        assert_eq!(b.label_for_name("slot_2"), "2");
        assert_eq!(b.label_for_name("slot_3"), "3");
        assert_eq!(b.label_for_name("forward"), "W");
        assert_eq!(b.label_for_name("map"), "M");
        assert_eq!(b.label_for_name("journal"), "J");
        assert_eq!(b.label_for_name("throw_meat"), "G");
        assert_eq!(b.label_for_name("cancel"), "Right Mouse");
        assert_eq!(b.label_for_name("fly"), "[fly]");
        b.rebind(Action::Interact, Binding::Key(KeyCode::KeyG));
        assert_eq!(b.label_for_name("interact"), "G");
        b.map.remove(&Action::Jump);
        assert_eq!(b.label(Action::Jump), "(unbound)");
    }

    #[test]
    fn every_arrow_kind_has_its_own_action_in_quiver_order() {
        let kinds: Vec<ArrowKind> = ARROW_ACTIONS.iter().map(|(_, k)| *k).collect();
        assert_eq!(kinds, ArrowKind::ALL.to_vec());
        let actions: HashSet<Action> = ARROW_ACTIONS.iter().map(|(a, _)| *a).collect();
        assert_eq!(actions.len(), ArrowKind::ALL.len(), "one action per kind");
        // Rebinding an arrow works like any other action.
        let mut b = InputBindings::default();
        b.rebind(Action::FireArrow, Binding::Key(KeyCode::KeyZ));
        assert_eq!(b.label(Action::FireArrow), "Z");
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::KeyZ);
        let s = ActionState::from_input(&b, &keys, &ButtonInput::default(), 0.0);
        assert!(s.just_pressed(Action::FireArrow));
    }

    #[test]
    fn rebinding_replaces_and_unbound_is_empty() {
        let mut b = InputBindings::default();
        b.rebind(Action::Jump, Binding::Key(KeyCode::KeyX));
        assert_eq!(b.bindings(Action::Jump), &[Binding::Key(KeyCode::KeyX)]);
        b.map.remove(&Action::Map);
        assert_eq!(b.bindings(Action::Map), &[] as &[Binding]);
    }

    #[test]
    fn state_reflects_keys_mouse_and_wheel() {
        let b = InputBindings::default();
        let mut keys = ButtonInput::<KeyCode>::default();
        let mut mouse = ButtonInput::<MouseButton>::default();
        keys.press(KeyCode::ArrowUp);
        mouse.press(MouseButton::Right);
        let s = ActionState::from_input(&b, &keys, &mouse, 1.0);
        assert!(s.held(Action::Forward));
        assert!(s.just_pressed(Action::Forward));
        assert!(s.held(Action::Cancel));
        assert!(!s.held(Action::Back));
        assert!(s.just_pressed(Action::PrevArrow));
        assert!(!s.just_pressed(Action::NextArrow));
        keys.clear();
        mouse.clear();
        let s = ActionState::from_input(&b, &keys, &mouse, -2.0);
        assert!(s.held(Action::Forward));
        assert!(!s.just_pressed(Action::Forward));
        assert!(s.held(Action::Cancel));
        assert!(!s.just_pressed(Action::Cancel));
        assert!(s.just_pressed(Action::NextArrow));
        assert!(!s.held(Action::PrevArrow));
        mouse.release(MouseButton::Right);
        let s = ActionState::from_input(&b, &keys, &mouse, 0.0);
        assert!(s.just_released(Action::Cancel));
        assert!(!s.held(Action::Cancel));
        assert!(!s.just_released(Action::Forward));
    }

    #[test]
    fn release_counts_only_when_no_other_input_holds_the_action() {
        let b = InputBindings::default();
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::KeyW);
        keys.press(KeyCode::ArrowUp);
        keys.clear();
        keys.release(KeyCode::KeyW);
        let s = ActionState::from_input(&b, &keys, &ButtonInput::default(), 0.0);
        assert!(s.held(Action::Forward));
        assert!(!s.just_released(Action::Forward));
    }

    #[test]
    fn virtual_input_presses_holds_and_releases() {
        let mut held = HashSet::new();
        held.insert(Action::Primary);
        let mut s = ActionState::default();
        s.merge_virtual(&held, &HashSet::new());
        assert!(s.held(Action::Primary) && s.just_pressed(Action::Primary));
        let mut s = ActionState::default();
        s.merge_virtual(&held, &held);
        assert!(s.held(Action::Primary) && !s.just_pressed(Action::Primary));
        let mut s = ActionState::default();
        s.merge_virtual(&HashSet::new(), &held);
        assert!(s.just_released(Action::Primary));
        // A real button still down keeps the action held: no release.
        let mut s = ActionState::default();
        s.press(Action::Primary);
        s.merge_virtual(&HashSet::new(), &held);
        assert!(!s.just_released(Action::Primary));
        // Pressing virtually cancels a physical release on the same frame.
        let mut s = ActionState {
            just_released: [Action::Jump].into_iter().collect(),
            ..ActionState::default()
        };
        let jump: HashSet<Action> = [Action::Jump].into_iter().collect();
        s.merge_virtual(&jump, &jump);
        assert!(!s.just_released(Action::Jump));
        let mut v = VirtualInput::default();
        v.set(Action::Jump, true);
        v.set(Action::Crouch, true);
        v.set(Action::Jump, false);
        assert_eq!(v.held, [Action::Crouch].into_iter().collect());
        v.release_all();
        assert!(v.held.is_empty());
    }

    #[test]
    fn press_and_settle() {
        let mut s = ActionState::default();
        s.press(Action::Jump);
        assert!(s.held(Action::Jump) && s.just_pressed(Action::Jump));
        s.just_released.insert(Action::Crouch);
        s.settle();
        assert!(s.held(Action::Jump));
        assert!(!s.just_pressed(Action::Jump));
        assert!(!s.just_released(Action::Crouch));
    }

    #[test]
    fn plugin_reads_input_resources_each_frame() {
        let mut app = App::new();
        app.add_plugins(InputActionsPlugin);
        app.init_resource::<ButtonInput<KeyCode>>();
        app.insert_resource(AccumulatedMouseScroll {
            unit: MouseScrollUnit::Line,
            delta: Vec2::new(0.0, -1.0),
        });
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyC);
        app.update();
        let s = app.world().resource::<ActionState>();
        assert!(s.held(Action::Crouch));
        assert!(s.just_pressed(Action::NextArrow));
    }

    #[test]
    fn plugin_merges_the_virtual_keyboard() {
        let mut app = App::new();
        app.add_plugins(InputActionsPlugin);
        app.world_mut()
            .resource_mut::<VirtualInput>()
            .set(Action::Interact, true);
        app.update();
        assert!(
            app.world()
                .resource::<ActionState>()
                .just_pressed(Action::Interact)
        );
        app.update();
        let s = app.world().resource::<ActionState>();
        assert!(s.held(Action::Interact) && !s.just_pressed(Action::Interact));
        app.world_mut().resource_mut::<VirtualInput>().release_all();
        app.update();
        assert!(
            app.world()
                .resource::<ActionState>()
                .just_released(Action::Interact)
        );
    }

    #[test]
    fn plugin_without_input_resources_sees_nothing() {
        let mut app = App::new();
        app.add_plugins(InputActionsPlugin);
        app.world_mut()
            .resource_mut::<ActionState>()
            .press(Action::Jump);
        app.update();
        assert_eq!(
            *app.world().resource::<ActionState>(),
            ActionState::default()
        );
    }
}
