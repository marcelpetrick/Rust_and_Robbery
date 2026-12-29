// SPDX-License-Identifier: GPL-3.0-or-later
//! Game flow: which screen is up, the player's campaign profile, and the
//! moves between the main menu, a briefing, a mission and the debrief.
//!
//! [`Screen`] says what the player looks at. Menus and briefings keep
//! the game paused ([`Overlay::Pause`]), so no gameplay input reaches the world, and game time
//! (`Time<Virtual>`) and the fixed-step world stop while the game is
//! paused or a menu is up (see [`crate::player::world_running`]).
//! Everything that changes the screen is a [`FlowRequest`]; [`apply_flow`]
//! carries the requests out in order. Starting a mission clears the old
//! level, resets the run state and builds the new level
//! ([`start_mission`]). The profile lives in `profile.json` in the save
//! folder; a completed mission is recorded the moment its summary opens.
//!
//! Mission rules that the tutorial yard does not need live here too:
//! leaving through the extraction zone ends a mission, and a key opens the
//! locked doors that name it.

use crate::arrows::Arrow;
use crate::arrows::stay::{HeldBy, drop_off, in_leaf, off_leaf};
use crate::cli::MenuStart;
use crate::collision::Aabb;
use crate::equipment::Hands;
use crate::graphics::GraphicsQuality;
use crate::guards::{AlarmCalls, AttackTokens, Nav};
use crate::hud::{Notify, Subtitles};
use crate::interact::{Mission, Pickup, PlayerInventory, YardState, tutorial_mission};
use crate::level::blueprint::Stuff;
use crate::level::{
    Collider, LevelBlueprint, LevelBuild, SpawnLevel, StaticWorld, build_level, clear_level,
};
use crate::map::ExploredMap;
use crate::mission_level::{DoorLeaf, MissionDoor, MissionLevel, SelectedMission, select_level};
use crate::player::{MoveIntent, Overlay, Phase, PlayerState};
use crate::savegame::{
    FISHY, LEGACY_QUICKSAVE, LoadError, SaveDir, SaveRootState, apply, prepared_save_dir,
    quicksave_name, read_save, refusal_reason, save_dir_for_write, write_atomic,
};
use crate::tutorial::{LessonTracker, ObjectivesShown, Tutorial};
use crate::vitals::{DeathCause, IdleRecovery, PlayerHealth};
use bevy::prelude::*;
use rr_core::campaign::layout::DoorAccess;
use rr_core::campaign::{
    MissionId, Outcome, Profile, mission_def, new_mission_state, outcome, starting_inventory,
};
use rr_core::inventory::KeyId;
use rr_core::menu::{MainMenu, MenuEntry, MenuInput};
use rr_core::mission::{MissionState, TutorialProgress, TutorialStep};
use rr_core::settings::GraphicsPreset;
use std::path::Path;

/// File name of the campaign profile in the save folder.
pub const PROFILE_FILE: &str = "profile.json";

/// Where an unreadable profile is kept before a new one replaces it.
pub const BAD_PROFILE_FILE: &str = "profile.json.bad";

/// What the player looks at.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Screen {
    /// The main menu with its pages (job board, controls, credits, About).
    MainMenu,
    /// The briefing of a mission, before it starts.
    Briefing(MissionId),
    /// The level, with the HUD, the pause menu and the end screens.
    #[default]
    Game,
}

impl Screen {
    /// True while the level is on screen.
    pub fn is_game(self) -> bool {
        self == Self::Game
    }
}

/// The menu screen to open at startup (set by the launcher; tests start in
/// the level).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StartInMenu(pub Option<MenuStart>);

/// The graphics preset named on the command line (`--quality`), if any.
/// It wins over the profile's preset for this run and is never saved
/// (WISH-084).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QualityFromCommandLine(pub Option<GraphicsQuality>);

/// The campaign profile of the player.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct CurrentProfile(pub Profile);

/// The main menu state while it is open.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct MenuState(pub MainMenu);

impl Default for MenuState {
    fn default() -> Self {
        Self(MainMenu::new(&Profile::new(), false))
    }
}

/// A short message on the menu card, for example a damaged save.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuNotice(pub Option<String>);

/// How the last mission ended, for the debrief.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DebriefInfo {
    /// Which mission.
    pub mission: MissionId,
    /// Success, partial or incomplete.
    pub outcome: Outcome,
    /// Crowns credited to the profile (0 for a replay).
    pub paid: u32,
}

/// The debrief of the mission on the summary screen, if one is up.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Debrief(pub Option<DebriefInfo>);

/// A request to change the screen.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowRequest {
    /// Open the main menu; on the job board when `jobs` is set.
    OpenMenu {
        /// Open the mission list instead of the main page.
        jobs: bool,
    },
    /// Show the briefing of a mission.
    Brief(MissionId),
    /// Build the mission and play it.
    Start(MissionId),
    /// Load the newest quicksave.
    Continue,
    /// Forget the profile and the quicksave, then brief the tutorial.
    NewGame,
    /// Open a page of the main menu (controls, credits or About).
    OpenPage(MenuEntry),
    /// Store the free choice of jobs setting in the profile (WISH-036).
    /// The menu already shows the new state.
    SetFreeChoice(bool),
    /// Use this graphics preset at once and store it in the profile
    /// (WISH-084). The menu already shows the new state.
    SetGraphics(GraphicsPreset),
}

/// The mission state a run starts with.
pub fn mission_state_for(id: MissionId) -> MissionState {
    match id {
        MissionId::Tutorial => tutorial_mission(),
        _ => new_mission_state(id),
    }
}

/// The tutorial progress a run starts with: the lessons in the yard,
/// nothing to learn on a real job.
pub fn tutorial_for(id: MissionId) -> TutorialProgress {
    match id {
        MissionId::Tutorial => TutorialProgress::new(),
        _ => TutorialProgress {
            step_index: TutorialStep::ALL.len(),
            early: 0,
        },
    }
}

/// The profile in `dir`; a new one when there is none or it cannot be
/// read. The next save overwrites an unreadable profile, so it is first
/// copied to [`BAD_PROFILE_FILE`], byte for byte (MENU-A9).
pub fn load_profile(dir: &Path) -> Profile {
    let path = dir.join(PROFILE_FILE);
    match std::fs::read_to_string(&path).map(|text| Profile::from_json(&text)) {
        Ok(Ok(profile)) => profile,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Profile::new(),
        _ => {
            // Best effort: a profile that cannot even be copied is lost
            // either way, and the game must still start.
            let _ = std::fs::copy(&path, dir.join(BAD_PROFILE_FILE));
            Profile::new()
        }
    }
}

/// Writes the profile to `dir`.
///
/// # Errors
/// Any error creating the folder or writing the file.
pub fn save_profile(dir: &Path, profile: &Profile) -> std::io::Result<()> {
    write_atomic(dir, PROFILE_FILE, &profile.to_json()).map(|_| ())
}

/// File names of every quicksave in `dir`: one per mission, plus the old
/// shared file from before version 2.
pub fn quicksave_files(dir: &Path) -> Vec<String> {
    MissionId::ALL
        .iter()
        .map(|&m| quicksave_name(m))
        .chain(std::iter::once(LEGACY_QUICKSAVE.to_string()))
        .filter(|name| dir.join(name).exists())
        .collect()
}

/// File name of the newest quicksave in `dir` (last written), if any.
pub fn newest_quicksave(dir: &Path) -> Option<String> {
    quicksave_files(dir).into_iter().max_by_key(|name| {
        std::fs::metadata(dir.join(name))
            .and_then(|m| m.modified())
            .ok()
    })
}

/// True when `dir` holds a quicksave.
pub fn has_quicksave(dir: &Path) -> bool {
    newest_quicksave(dir).is_some()
}

/// The menu for a profile, with the page of `open` opened (the job
/// board for Missions); `None` keeps the main page.
pub fn menu_for(profile: &Profile, quicksave: bool, open: Option<MenuEntry>) -> MainMenu {
    let mut menu = MainMenu::new(profile, quicksave);
    if let Some(entry) = open {
        while menu.selected_entry() != entry {
            menu.apply(MenuInput::Down);
        }
        menu.apply(MenuInput::Confirm);
    }
    menu
}

/// Sets the mission state, the tutorial state and the starting gear
/// (WISH-056) for the level being built. It runs before the restart
/// snapshot, so a restart gives the gear back; a loaded save is applied
/// after the build, so its inventory wins.
pub fn prepare_run(
    selected: Res<SelectedMission>,
    mut mission: ResMut<Mission>,
    mut tutorial: ResMut<Tutorial>,
    mut inventory: ResMut<PlayerInventory>,
) {
    mission.0 = mission_state_for(selected.0);
    tutorial.0 = tutorial_for(selected.0);
    inventory.0 = starting_inventory(selected.0);
}

/// The request that opens a start screen (`None` for the pause menu and
/// the journal, which show over the level).
pub fn start_request(start: MenuStart, profile: &Profile) -> Option<FlowRequest> {
    match start {
        MenuStart::Main => Some(FlowRequest::OpenMenu { jobs: false }),
        MenuStart::Jobs => Some(FlowRequest::OpenMenu { jobs: true }),
        MenuStart::Controls => Some(FlowRequest::OpenPage(MenuEntry::Controls)),
        MenuStart::Credits => Some(FlowRequest::OpenPage(MenuEntry::Credits)),
        MenuStart::About => Some(FlowRequest::OpenPage(MenuEntry::About)),
        MenuStart::Graphics => Some(FlowRequest::OpenPage(MenuEntry::Graphics)),
        MenuStart::Briefing => Some(FlowRequest::Brief(
            profile.next_mission().unwrap_or(MissionId::Tutorial),
        )),
        MenuStart::Pause | MenuStart::Journal => None,
    }
}

/// Loads the profile when the game starts, uses its graphics preset unless
/// the command line named one (WISH-084), and opens the menu screen the
/// launch asks for (or the pause menu or the journal over the level).
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn open_start_screen(
    dir: Res<SaveDir>,
    start: Res<StartInMenu>,
    from_command_line: Res<QualityFromCommandLine>,
    mut quality: ResMut<GraphicsQuality>,
    mut profile: ResMut<CurrentProfile>,
    mut overlay: ResMut<Overlay>,
    mut requests: MessageWriter<FlowRequest>,
) {
    profile.0 = load_profile(&dir.0);
    if from_command_line.0.is_none() {
        quality.set_if_neq(profile.0.graphics.into());
    }
    let Some(page) = start.0 else {
        return;
    };
    if let Some(request) = start_request(page, &profile.0) {
        requests.write(request);
    } else if page == MenuStart::Journal {
        *overlay = Overlay::Journal;
    } else {
        *overlay = Overlay::Pause;
    }
}

/// Removes the loose things that are not part of a level build: pickups
/// (a quickload puts them back), arrows, meat on the floor or in the air,
/// smoke from a candle just put out and the splinters of a broken arrow,
/// and starts the count of arrows that hit something again at 0
/// (`arrows::ShotCount`, not saved), and the count of arrows at rest with
/// it (`arrows::stay::RestCount`). A mission start and a load both clear
/// them here; a load then puts the saved arrows back.
pub fn clear_loose(world: &mut World) {
    world.insert_resource(crate::arrows::ShotCount::default());
    world.insert_resource(crate::arrows::stay::RestCount::default());
    let loose: Vec<Entity> = world
        .query_filtered::<Entity, Or<(
            With<Pickup>,
            With<Arrow>,
            With<crate::animals::Meat>,
            With<crate::animals::ThrownMeat>,
            With<crate::models::flame::Smoke>,
            With<crate::arrows::splinters::Splinters>,
        )>>()
        .iter(world)
        .collect();
    for e in loose {
        world.despawn(e);
    }
}

/// Clears the old level, resets the run and builds mission `id`.
pub fn start_mission(world: &mut World, id: MissionId) {
    world.insert_resource(SelectedMission(id));
    clear_level(world);
    clear_loose(world);
    world.remove_resource::<Nav>();
    world.remove_resource::<MissionLevel>();
    world.insert_resource(LevelBlueprint::default());
    world.insert_resource(YardState::default());
    world.insert_resource(ExploredMap::default());
    world.insert_resource(crate::map::MapShown::default());
    world.insert_resource(crate::hud::Notice::default());
    world.insert_resource(PlayerInventory::default());
    world.insert_resource(PlayerHealth::default());
    world.insert_resource(IdleRecovery::default());
    world.insert_resource(DeathCause::default());
    world.insert_resource(Hands::default());
    world.insert_resource(crate::equipment::AttackButton::default());
    let button =
        crate::equipment::BlockButton::held_now(world.get_resource::<crate::input::ActionState>());
    world.insert_resource(button);
    world.insert_resource(crate::equipment::SwordGate::default());
    world.insert_resource(crate::viewmodel::step::ViewStep::default());
    world.insert_resource(crate::chests::HeldChest::default());
    world.insert_resource(AttackTokens::default());
    world.insert_resource(crate::vitals::PlayerBlock::default());
    world.insert_resource(AlarmCalls::default());
    world.insert_resource(MoveIntent::default());
    world.insert_resource(LessonTracker::default());
    world.insert_resource(ObjectivesShown::default());
    world.insert_resource(crate::journal::JournalSeen::default());
    world.insert_resource(crate::journal::JournalNote::default());
    world.insert_resource(Subtitles::default());
    world.insert_resource(Debrief::default());
    world.insert_resource(Phase::Playing);
    build_level(world);
}

/// Carries out the screen requests of this frame.
pub fn apply_flow(world: &mut World) {
    let requests: Vec<FlowRequest> = world
        .resource_mut::<Messages<FlowRequest>>()
        .drain()
        .collect();
    for request in requests {
        handle(world, request);
    }
}

fn show(world: &mut World, screen: Screen) {
    world.insert_resource(screen);
    // A menu screen holds the game; the level starts without a card.
    *world.resource_mut::<Overlay>() = if screen.is_game() {
        Overlay::None
    } else {
        Overlay::Pause
    };
}

fn open_menu(world: &mut World, dir: &Path, open: Option<MenuEntry>) {
    let mut menu = menu_for(
        &world.resource::<CurrentProfile>().0,
        has_quicksave(dir),
        open,
    );
    // The preset on screen, which the command line may have chosen.
    menu.use_graphics(world.resource::<GraphicsQuality>().preset());
    world.insert_resource(MenuState(menu));
    show(world, Screen::MainMenu);
}

fn handle(world: &mut World, request: FlowRequest) {
    let dir = world.resource::<SaveDir>().0.clone();
    match request {
        FlowRequest::OpenMenu { jobs } => {
            open_menu(world, &dir, jobs.then_some(MenuEntry::Missions));
        }
        FlowRequest::OpenPage(entry) => open_menu(world, &dir, Some(entry)),
        FlowRequest::Brief(id) => show(world, Screen::Briefing(id)),
        FlowRequest::Start(id) => {
            start_mission(world, id);
            world.insert_resource(MenuNotice::default());
            show(world, Screen::Game);
        }
        FlowRequest::Continue => match newest_quicksave(&dir)
            .ok_or(LoadError::Missing)
            .and_then(|name| read_save(&dir, &name))
        {
            Ok(save) => {
                start_mission(world, save.mission_id);
                apply(world, &save);
                world.insert_resource(MenuNotice::default());
                show(world, Screen::Game);
            }
            Err(LoadError::Missing) => {
                world.insert_resource(MenuNotice(Some("No quicksave yet.".to_string())));
            }
            Err(e) => {
                let reason = refusal_reason(&e);
                world.insert_resource(MenuNotice(Some(format!("{FISHY} ({reason})"))));
            }
        },
        FlowRequest::SetFreeChoice(on) => save_setting(world, |p| p.free_choice = on),
        FlowRequest::SetGraphics(preset) => {
            world.insert_resource(GraphicsQuality::from(preset));
            save_setting(world, |p| p.graphics = preset);
        }
        FlowRequest::NewGame => {
            // A new career keeps the player's settings.
            let old = &world.resource::<CurrentProfile>().0;
            let fresh = Profile {
                free_choice: old.free_choice,
                graphics: old.graphics,
                ..Profile::new()
            };
            // After a fallback the quicksaves to clear are in the new folder.
            let dir = prepared_save_dir(world);
            let failed = save_profile(&dir, &fresh).err();
            let notice = failed.map(|e| format!("Could not save: {e}"));
            world.insert_resource(MenuNotice(notice));
            for name in quicksave_files(&dir) {
                let _ = std::fs::remove_file(dir.join(name));
            }
            world.insert_resource(CurrentProfile(fresh));
            world.insert_resource(crate::animals::Encounters::default());
            show(world, Screen::Briefing(MissionId::Tutorial));
        }
    }
}

/// Changes a setting in the profile and saves it; a profile that cannot be
/// written is reported on the menu card.
fn save_setting(world: &mut World, change: impl FnOnce(&mut Profile)) {
    let dir = prepared_save_dir(world);
    let mut profile = world.resource_mut::<CurrentProfile>();
    change(&mut profile.0);
    let failed = save_profile(&dir, &profile.0).err();
    world.insert_resource(MenuNotice(failed.map(|e| format!("Could not save: {e}"))));
}

/// True when the player stands in the extraction zone with every
/// required objective but the escape itself done.
pub fn may_leave(mission: &MissionState, zone: &Aabb, feet: Vec3) -> bool {
    zone.contains(feet + Vec3::Y * 0.5)
        && mission
            .objectives
            .iter()
            .all(|o| o.optional || o.done || o.id == "escape")
}

/// Ends a mission when the player leaves through the extraction zone.
pub fn leave_mission(
    level: Option<Res<MissionLevel>>,
    state: Res<PlayerState>,
    mut phase: ResMut<Phase>,
    mut mission: ResMut<Mission>,
) {
    let Some(level) = level else {
        return;
    };
    if !phase.is_playing() || !may_leave(&mission.0, &level.scene.extraction, state.position()) {
        return;
    }
    mission.0.complete("escape");
    if mission.0.alarms_raised == 0 {
        mission.0.complete("no_alarm");
    }
    *phase = Phase::Complete;
}

/// Unlocks the doors whose key the player has taken: the leaf swings
/// out of sight and stops blocking, and the arrows stuck in it drop in
/// front of it, on the side they came from.
pub fn unlock_doors(
    mut commands: Commands,
    inventory: Res<PlayerInventory>,
    doors: Query<(Entity, &MissionDoor, &Transform, &Collider)>,
    leaves: Query<(Entity, &DoorLeaf)>,
    mut arrows: Query<(Entity, &Arrow, &mut Transform), (Without<MissionDoor>, Without<HeldBy>)>,
    world: Res<StaticWorld>,
    mut notify: MessageWriter<Notify>,
) {
    for (e, door, t, c) in &doors {
        let DoorAccess::Key(key) = door.access else {
            continue;
        };
        if !inventory.0.has_key(&KeyId(key.to_string())) {
            continue;
        }
        commands.entity(e).remove::<Collider>();
        // Inserted, not changed: Hidden overwrites the Visibility the leaf
        // root was spawned with.
        for (part, _) in leaves.iter().filter(|(_, l)| l.door == door.id) {
            commands.entity(part).insert(Visibility::Hidden);
        }
        // The arrows stuck in the leaf drop in front of it (D10).
        let leaf = Aabb::from_center(t.translation, c.half_extents);
        for (arrow, a, mut at) in &mut arrows {
            if a.stuck && in_leaf(&leaf, at.translation) {
                let lies = off_leaf(&world, &leaf, at.translation, at.rotation * Vec3::NEG_Z);
                drop_off(&mut commands, arrow, &mut at, lies);
            }
        }
        notify.write(Notify("The key turns. The door gives.".to_string()));
    }
}

/// Puts every locked door back as the player's keys say, after a restart
/// or a load: the door blocks and shows its leaves while the player has no
/// key for it, and stands open once the key is taken. Doors
/// that start open and the tutorial yard have nothing to reset.
pub fn reset_key_doors(world: &mut World) {
    let inventory = world.resource::<PlayerInventory>().0.clone();
    let Some(level) = world.get_resource::<MissionLevel>() else {
        return;
    };
    let locks: Vec<(&'static str, Option<Collider>)> = level
        .scene
        .doors
        .iter()
        .filter_map(|d| match d.access {
            DoorAccess::Key(key) => d.blocker.map(|b| {
                let locked = !inventory.has_key(&KeyId(key.to_string()));
                let collider = Collider {
                    half_extents: (b.max - b.min) * 0.5,
                    stuff: Stuff::Wood,
                };
                (d.id, locked.then_some(collider))
            }),
            _ => None,
        })
        .collect();
    let doors: Vec<(Entity, &'static str)> = world
        .query::<(Entity, &MissionDoor)>()
        .iter(world)
        .map(|(e, d)| (e, d.id))
        .collect();
    let leaves: Vec<(Entity, &'static str)> = world
        .query::<(Entity, &DoorLeaf)>()
        .iter(world)
        .map(|(e, l)| (e, l.door))
        .collect();
    for (id, lock) in locks {
        let look = match lock {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        };
        for (e, _) in doors.iter().filter(|(_, d)| *d == id) {
            let mut door = world.entity_mut(*e);
            match lock {
                Some(collider) => door.insert(collider),
                None => door.remove::<Collider>(),
            };
        }
        for (e, _) in leaves.iter().filter(|(_, d)| *d == id) {
            world.entity_mut(*e).insert(look);
        }
    }
}

/// Records a finished mission in the profile once its summary opens and
/// forgets the debrief when play goes on (restart or load). A finished job
/// always counts, whatever the free choice setting is now (WISH-036). A
/// profile that cannot be written is reported on the HUD.
pub fn record_debrief(
    phase: Res<Phase>,
    selected: Res<SelectedMission>,
    mission: Res<Mission>,
    mut root: ResMut<SaveRootState>,
    mut dir: ResMut<SaveDir>,
    mut profile: ResMut<CurrentProfile>,
    mut debrief: ResMut<Debrief>,
    mut notify: MessageWriter<Notify>,
) {
    match (*phase, debrief.0) {
        (Phase::Complete, None) => {
            let id = selected.0;
            let paid = profile.0.finish_mission(id, &mission.0).unwrap_or(0);
            let dir = save_dir_for_write(&mut root, &mut dir);
            if let Err(e) = save_profile(&dir, &profile.0) {
                notify.write(Notify(format!("Could not save: {e}")));
            }
            debrief.0 = Some(DebriefInfo {
                mission: id,
                outcome: outcome(&mission.0),
                paid,
            });
        }
        (Phase::Playing, Some(_)) => debrief.0 = None,
        _ => {}
    }
}

/// The debrief text: the mission title and what the contact says.
pub fn debrief_line(info: &DebriefInfo) -> String {
    let def = mission_def(info.mission);
    let said = def
        .debrief(info.outcome)
        .unwrap_or("You are back, which is something.");
    format!("{}\n{}: \"{}\"", def.title, def.contact, said)
}

/// Screens, profile and mission rules.
#[derive(Debug, Default)]
pub struct FlowPlugin;

impl Plugin for FlowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .init_resource::<StartInMenu>()
            .init_resource::<QualityFromCommandLine>()
            .init_resource::<CurrentProfile>()
            .init_resource::<MenuState>()
            .init_resource::<MenuNotice>()
            .init_resource::<Debrief>()
            .add_message::<FlowRequest>()
            .add_message::<Notify>()
            .add_systems(
                LevelBuild,
                prepare_run.after(select_level).before(SpawnLevel),
            )
            .add_systems(PostStartup, open_start_screen)
            .add_systems(
                FixedUpdate,
                leave_mission.after(crate::tutorial::TutorialUpdate),
            )
            .add_systems(
                Update,
                (
                    // A key opens its door in the frame it is taken, and a
                    // save of that frame holds both.
                    unlock_doors
                        .after(crate::interact::interact)
                        .before(crate::savegame::queue_save_ops),
                    record_debrief,
                ),
            )
            .add_systems(Last, apply_flow);
    }
}

#[cfg(test)]
mod tests;
