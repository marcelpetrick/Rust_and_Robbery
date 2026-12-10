// SPDX-License-Identifier: GPL-3.0-or-later
//! Remappable input: logical actions, their default bindings, and a resource
//! that holds this frame's action state for every other system to read.

use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::MouseButton;
use bevy::input::{ButtonInput, InputSystems};
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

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
    /// Primary weapon action.
    Primary,
    /// Secondary action.
    Secondary,
    /// Cancel a drawn bow.
    Cancel,
    /// Select equipment slot 1.
    Slot1,
    /// Select equipment slot 2.
    Slot2,
    /// Select equipment slot 3.
    Slot3,
    /// Open the map.
    Map,
    /// Open the inventory and objectives.
    Inventory,
    /// Quicksave.
    QuickSave,
    /// Quickload.
    QuickLoad,
    /// Pause and release the mouse.
    Pause,
}

/// A physical input that can trigger an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Binding {
    /// A keyboard key.
    Key(KeyCode),
    /// A mouse button.
    Mouse(MouseButton),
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
        use Binding::{Key, Mouse};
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
            (Action::Secondary, vec![Mouse(MouseButton::Right)]),
            (Action::Cancel, vec![Key(KeyCode::KeyR)]),
            (Action::Slot1, vec![Key(KeyCode::Digit1)]),
            (Action::Slot2, vec![Key(KeyCode::Digit2)]),
            (Action::Slot3, vec![Key(KeyCode::Digit3)]),
            (Action::Map, vec![Key(KeyCode::KeyM)]),
            (
                Action::Inventory,
                vec![Key(KeyCode::Tab), Key(KeyCode::KeyJ)],
            ),
            (Action::QuickSave, vec![Key(KeyCode::F5)]),
            (Action::QuickLoad, vec![Key(KeyCode::F9)]),
            (Action::Pause, vec![Key(KeyCode::Escape)]),
        ]
        .into_iter()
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
}

/// Snapshot of which actions are held and which started this frame.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionState {
    held: HashSet<Action>,
    just_pressed: HashSet<Action>,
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

    /// Builds the state from raw keyboard and mouse input.
    pub fn from_input(
        bindings: &InputBindings,
        keys: &ButtonInput<KeyCode>,
        mouse: &ButtonInput<MouseButton>,
    ) -> Self {
        let mut state = Self::default();
        for (&action, list) in &bindings.map {
            for binding in list {
                let (down, started) = match *binding {
                    Binding::Key(k) => (keys.pressed(k), keys.just_pressed(k)),
                    Binding::Mouse(b) => (mouse.pressed(b), mouse.just_pressed(b)),
                };
                if down {
                    state.held.insert(action);
                }
                if started {
                    state.just_pressed.insert(action);
                }
            }
        }
        state
    }

    /// Marks an action as held and just pressed (used by tests and replays).
    pub fn press(&mut self, action: Action) {
        self.held.insert(action);
        self.just_pressed.insert(action);
    }

    /// Ends the "just pressed" phase while keeping held actions.
    pub fn settle(&mut self) {
        self.just_pressed.clear();
    }
}

/// Reads the keyboard and mouse into [`ActionState`]. Missing input
/// resources (as in headless tests) count as nothing pressed.
pub fn update_action_state(
    bindings: Res<InputBindings>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    mut state: ResMut<ActionState>,
) {
    let no_keys = ButtonInput::<KeyCode>::default();
    let no_mouse = ButtonInput::<MouseButton>::default();
    *state = ActionState::from_input(
        &bindings,
        keys.as_deref().unwrap_or(&no_keys),
        mouse.as_deref().unwrap_or(&no_mouse),
    );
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
            .add_systems(
                PreUpdate,
                update_action_state.in_set(ReadInput).after(InputSystems),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_the_vision_controls() {
        let b = InputBindings::default();
        assert_eq!(
            b.bindings(Action::Forward),
            &[Binding::Key(KeyCode::KeyW), Binding::Key(KeyCode::ArrowUp)]
        );
        assert_eq!(b.bindings(Action::Pause), &[Binding::Key(KeyCode::Escape)]);
        assert_eq!(
            b.bindings(Action::Primary),
            &[Binding::Mouse(MouseButton::Left)]
        );
        assert_eq!(b.bindings(Action::QuickLoad), &[Binding::Key(KeyCode::F9)]);
        assert_eq!(b.map.len(), 21);
        assert!(!b.invert_y);
        assert!(!b.crouch_toggle);
        assert!((b.mouse_sensitivity - 0.0022).abs() < f32::EPSILON);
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
    fn state_reflects_keys_and_mouse() {
        let b = InputBindings::default();
        let mut keys = ButtonInput::<KeyCode>::default();
        let mut mouse = ButtonInput::<MouseButton>::default();
        keys.press(KeyCode::ArrowUp);
        mouse.press(MouseButton::Right);
        let s = ActionState::from_input(&b, &keys, &mouse);
        assert!(s.held(Action::Forward));
        assert!(s.just_pressed(Action::Forward));
        assert!(s.held(Action::Secondary));
        assert!(!s.held(Action::Back));
        keys.clear();
        mouse.clear();
        let s = ActionState::from_input(&b, &keys, &mouse);
        assert!(s.held(Action::Forward));
        assert!(!s.just_pressed(Action::Forward));
        assert!(s.held(Action::Secondary));
        assert!(!s.just_pressed(Action::Secondary));
    }

    #[test]
    fn press_and_settle() {
        let mut s = ActionState::default();
        s.press(Action::Jump);
        assert!(s.held(Action::Jump) && s.just_pressed(Action::Jump));
        s.settle();
        assert!(s.held(Action::Jump));
        assert!(!s.just_pressed(Action::Jump));
    }

    #[test]
    fn plugin_reads_input_resources_each_frame() {
        let mut app = App::new();
        app.add_plugins(InputActionsPlugin);
        app.init_resource::<ButtonInput<KeyCode>>();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyC);
        app.update();
        assert!(app.world().resource::<ActionState>().held(Action::Crouch));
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
