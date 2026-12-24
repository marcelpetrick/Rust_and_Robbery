// SPDX-License-Identifier: GPL-3.0-or-later
//! The main menu: entries, sub-pages, navigation and what the game should
//! do next (requirement WISH-016, design in `docs/design/menu.md`).
//!
//! The menu is a plain state machine. The game feeds it [`MenuInput`]s
//! (from keyboard or gamepad), draws the state it reports, and acts on the
//! returned [`MenuCommand`]. All fixed strings live in [`text`].

pub mod text;

use crate::campaign::{BestRun, MissionId, Profile, mission_def};
use crate::settings::GraphicsPreset;

/// An entry of the main page, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuEntry {
    /// Resume the newest quicksave.
    Continue,
    /// Start over at the tutorial.
    NewGame,
    /// Open the mission list.
    Missions,
    /// Show the key bindings.
    Controls,
    /// Choose the graphics preset (WISH-084).
    Graphics,
    /// Show the credits.
    Credits,
    /// Show who made the game and with what.
    About,
    /// Leave the game.
    Quit,
}

impl MenuEntry {
    /// Every entry in display order.
    pub const ALL: [Self; 8] = [
        Self::Continue,
        Self::NewGame,
        Self::Missions,
        Self::Controls,
        Self::Graphics,
        Self::Credits,
        Self::About,
        Self::Quit,
    ];

    /// The text on the button.
    pub fn label(self) -> &'static str {
        match self {
            Self::Continue => text::CONTINUE,
            Self::NewGame => text::NEW_GAME,
            Self::Missions => text::MISSIONS,
            Self::Controls => text::CONTROLS,
            Self::Graphics => text::GRAPHICS,
            Self::Credits => text::CREDITS_LABEL,
            Self::About => text::ABOUT_LABEL,
            Self::Quit => text::QUIT,
        }
    }

    /// Position in [`Self::ALL`].
    fn index(self) -> usize {
        self as usize
    }
}

/// A page of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuPage {
    /// The entry list.
    Main,
    /// The mission list.
    Missions,
    /// The read-only key bindings.
    Controls,
    /// The four graphics presets (WISH-084).
    Graphics,
    /// The read-only credits.
    Credits,
    /// Who made the game, with a row that opens the project page.
    About,
    /// "Start over?" before a new game wipes the progress.
    ConfirmNewGame,
}

impl MenuPage {
    /// The page heading.
    pub fn title(self) -> &'static str {
        match self {
            Self::Main => text::TITLE,
            Self::Missions => text::MISSIONS_TITLE,
            Self::Controls => text::CONTROLS,
            Self::Graphics => text::GRAPHICS,
            Self::Credits => text::CREDITS_LABEL,
            Self::About => text::ABOUT_LABEL,
            Self::ConfirmNewGame => text::CONFIRM_TITLE,
        }
    }

    /// The fixed lines under the heading. The game adds the rows: entries,
    /// missions, its key bindings or the two answers.
    pub fn body(self) -> &'static [&'static str] {
        match self {
            Self::Main => &[text::TAGLINE],
            Self::Missions => &[text::MISSIONS_NOTE],
            Self::Controls => &[text::CONTROLS_NOTE],
            Self::Graphics => &[text::GRAPHICS_NOTE],
            Self::Credits => &text::CREDITS,
            Self::About => &text::ABOUT,
            Self::ConfirmNewGame => &[text::CONFIRM_TEXT],
        }
    }
}

/// One menu input, from keyboard or gamepad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuInput {
    /// Previous row (wraps).
    Up,
    /// Next row (wraps).
    Down,
    /// Choose the selected row.
    Confirm,
    /// Go back one page.
    Back,
}

/// What the game should do after an input. The menu stays open or closes
/// as [`MenuCommand::keeps_menu_open`] says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuCommand {
    /// Nothing; redraw the menu.
    None,
    /// Load the newest quicksave of the profile.
    Continue,
    /// Start this mission from its beginning, keeping the profile.
    StartMission(MissionId),
    /// Reset the profile and start the tutorial.
    NewGame,
    /// Free choice of jobs was switched; store it in the profile.
    SetFreeChoice(bool),
    /// A graphics preset was chosen: use it now and store it in the
    /// profile (WISH-084).
    SetGraphics(GraphicsPreset),
    /// Leave the game.
    Quit,
    /// Open the project page ([`text::PROJECT_URL`]) in the browser and stay
    /// on the About page. When that fails the game calls
    /// [`MainMenu::note_link_failed`].
    OpenProjectPage,
}

impl MenuCommand {
    /// True when the menu stays open after this command: nothing happened,
    /// the project page opens beside it, or the job board or the Graphics
    /// page shows the new setting. After any other command the game leaves
    /// the menu.
    pub fn keeps_menu_open(self) -> bool {
        matches!(
            self,
            Self::None | Self::OpenProjectPage | Self::SetFreeChoice(_) | Self::SetGraphics(_)
        )
    }
}

/// The answer selected on the new-game confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfirmChoice {
    /// Wipe the progress and start over.
    Yes,
    /// Keep the progress.
    No,
}

impl ConfirmChoice {
    /// The text of the answer.
    pub fn label(self) -> &'static str {
        match self {
            Self::Yes => text::CONFIRM_YES,
            Self::No => text::CONFIRM_NO,
        }
    }

    fn other(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
        }
    }
}

/// Whether a mission can be started from the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissionStatus {
    /// Completed before; may be replayed. Carries the best run when one is
    /// recorded (profiles from before best runs have none).
    Completed(Option<BestRun>),
    /// The next mission after the last completed one.
    Playable,
    /// The previous mission is not completed yet.
    Locked,
}

/// One row of the mission list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissionRow {
    /// Which mission.
    pub id: MissionId,
    /// Its title, from the campaign data.
    pub title: &'static str,
    /// Completed, playable or locked.
    pub status: MissionStatus,
}

impl MissionRow {
    /// True when Confirm starts the mission.
    pub fn is_playable(&self) -> bool {
        self.status != MissionStatus::Locked
    }

    /// The second line of the row: best run, an open job, or why it is
    /// locked.
    pub fn detail(&self) -> String {
        match self.status {
            MissionStatus::Completed(Some(best)) => format!(
                "{} {} {} {}.",
                text::BEST_LOOT,
                best.loot,
                text::BEST_CROWNS,
                clock(best.seconds)
            ),
            MissionStatus::Completed(None) => text::MISSION_DONE_NO_RECORD.to_owned(),
            MissionStatus::Playable => text::MISSION_OPEN.to_owned(),
            MissionStatus::Locked => locked_reason(self.id).to_owned(),
        }
    }
}

/// Why a mission is locked. The tutorial never is; its line exists so
/// every mission has one.
pub fn locked_reason(id: MissionId) -> &'static str {
    match id {
        MissionId::Tutorial => text::LOCKED_TUTORIAL,
        MissionId::Mansion => text::LOCKED_MANSION,
        MissionId::Warehouse => text::LOCKED_WAREHOUSE,
    }
}

/// The mission list in campaign order. A mission is playable when the
/// profile unlocks it: always with free choice of jobs, otherwise when it
/// was completed before or is the next one after the last completed one.
pub fn mission_rows(profile: &Profile) -> Vec<MissionRow> {
    MissionId::ALL
        .into_iter()
        .map(|id| {
            let status = if profile.is_completed(id) {
                MissionStatus::Completed(profile.best(id))
            } else if profile.unlocked(id) {
                MissionStatus::Playable
            } else {
                MissionStatus::Locked
            };
            MissionRow {
                id,
                title: mission_def(id).title,
                status,
            }
        })
        .collect()
}

/// The job board's rows again after free choice was switched. They are
/// rebuilt from a profile that holds only what the rows show (the
/// completed jobs and their best runs), so the lock rule stays in one
/// place, [`Profile::unlocked`].
fn rows_with_free_choice(rows: &[MissionRow], free_choice: bool) -> Vec<MissionRow> {
    let mut profile = Profile {
        free_choice,
        ..Profile::new()
    };
    for row in rows {
        if let MissionStatus::Completed(best) = row.status {
            profile.completed.push(row.id);
            profile.best.extend(best);
        }
    }
    mission_rows(&profile)
}

/// The position of a preset in [`GraphicsPreset::ALL`].
fn preset_index(preset: GraphicsPreset) -> usize {
    preset as usize
}

/// The row label of a preset on the Graphics page.
pub fn preset_name(preset: GraphicsPreset) -> &'static str {
    match preset {
        GraphicsPreset::Low => text::GRAPHICS_LOW,
        GraphicsPreset::Medium => text::GRAPHICS_MEDIUM,
        GraphicsPreset::High => text::GRAPHICS_HIGH,
        GraphicsPreset::Ultra => text::GRAPHICS_ULTRA,
    }
}

/// The second line of a preset's row: what it does.
pub fn preset_note(preset: GraphicsPreset) -> &'static str {
    match preset {
        GraphicsPreset::Low => text::GRAPHICS_LOW_NOTE,
        GraphicsPreset::Medium => text::GRAPHICS_MEDIUM_NOTE,
        GraphicsPreset::High => text::GRAPHICS_HIGH_NOTE,
        GraphicsPreset::Ultra => text::GRAPHICS_ULTRA_NOTE,
    }
}

/// Whole seconds as minutes and seconds, for example `725` as `"12:05"`.
/// Minutes are not wrapped into hours.
pub fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The main menu state.
// Four independent yes-or-no facts (continue, progress, link failure, free
// choice), not the states of one machine, so an enum would not fit.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainMenu {
    page: MenuPage,
    entry: MenuEntry,
    /// Highlighted row of the job board: a mission, or the free choice
    /// row after the last mission.
    mission: usize,
    choice: ConfirmChoice,
    /// Highlighted row of the Graphics page, an index of
    /// [`GraphicsPreset::ALL`].
    preset: usize,
    /// The preset on screen now (WISH-084).
    graphics: GraphicsPreset,
    /// The preset in the profile; differs from `graphics` only while the
    /// command line chose another one for this run.
    graphics_saved: GraphicsPreset,
    missions: Vec<MissionRow>,
    /// Free choice of jobs (WISH-036). The menu keeps only this setting;
    /// the flow stores it in the profile on [`MenuCommand::SetFreeChoice`].
    free_choice: bool,
    can_continue: bool,
    has_progress: bool,
    link_failed: bool,
}

impl MainMenu {
    /// The menu for a profile. `has_quicksave` tells whether the profile has
    /// a quicksave to continue. The main page starts on Continue when it is
    /// enabled, otherwise on New game; the mission list starts on the next
    /// mission (the last one when the campaign is done).
    pub fn new(profile: &Profile, has_quicksave: bool) -> Self {
        let missions = mission_rows(profile);
        let mission = MissionId::ALL
            .iter()
            .position(|&m| Some(m) == profile.next_mission())
            .unwrap_or(MissionId::ALL.len() - 1);
        Self {
            page: MenuPage::Main,
            entry: if has_quicksave {
                MenuEntry::Continue
            } else {
                MenuEntry::NewGame
            },
            mission,
            choice: ConfirmChoice::No,
            preset: preset_index(profile.graphics),
            graphics: profile.graphics,
            graphics_saved: profile.graphics,
            missions,
            free_choice: profile.free_choice,
            can_continue: has_quicksave,
            has_progress: has_quicksave || !profile.completed.is_empty(),
            link_failed: false,
        }
    }

    /// The page on screen.
    pub fn page(&self) -> MenuPage {
        self.page
    }

    /// The highlighted entry of the main page.
    pub fn selected_entry(&self) -> MenuEntry {
        self.entry
    }

    /// False only for Continue without a quicksave. Navigation skips
    /// disabled entries.
    pub fn is_enabled(&self, entry: MenuEntry) -> bool {
        entry != MenuEntry::Continue || self.can_continue
    }

    /// A short note shown beside a disabled entry.
    pub fn entry_note(&self, entry: MenuEntry) -> Option<&'static str> {
        (!self.is_enabled(entry)).then_some(text::CONTINUE_DISABLED)
    }

    /// True when a new game would throw progress away: a completed mission
    /// or a quicksave exists. Then New game asks first.
    pub fn has_progress(&self) -> bool {
        self.has_progress
    }

    /// The rows of the mission list.
    pub fn missions(&self) -> &[MissionRow] {
        &self.missions
    }

    /// The highlighted mission of the mission list; `None` while the free
    /// choice row is highlighted.
    pub fn selected_mission(&self) -> Option<MissionId> {
        self.missions.get(self.mission).map(|row| row.id)
    }

    /// True when every job can be started (WISH-036).
    pub fn free_choice(&self) -> bool {
        self.free_choice
    }

    /// True while the free choice row of the job board is highlighted.
    pub fn free_choice_selected(&self) -> bool {
        self.mission == self.missions.len()
    }

    /// The text of the free choice row.
    pub fn free_choice_label(&self) -> &'static str {
        if self.free_choice() {
            text::FREE_CHOICE_ON
        } else {
            text::FREE_CHOICE_OFF
        }
    }

    /// The second line of the free choice row: what the setting does.
    pub fn free_choice_note(&self) -> &'static str {
        if self.free_choice() {
            text::FREE_CHOICE_ON_NOTE
        } else {
            text::FREE_CHOICE_OFF_NOTE
        }
    }

    /// The preset on screen now.
    pub fn graphics_in_use(&self) -> GraphicsPreset {
        self.graphics
    }

    /// The preset kept in the profile.
    pub fn graphics_saved(&self) -> GraphicsPreset {
        self.graphics_saved
    }

    /// Records the preset this run uses when the command line chose it
    /// (`--quality`); the saved one stays.
    pub fn use_graphics(&mut self, preset: GraphicsPreset) {
        self.graphics = preset;
        self.preset = preset_index(preset);
    }

    /// The highlighted preset of the Graphics page.
    pub fn selected_preset(&self) -> GraphicsPreset {
        GraphicsPreset::ALL[self.preset]
    }

    /// The text of a preset's row, with a mark on the preset in use and,
    /// while the command line chose another one, on the saved preset.
    pub fn preset_label(&self, preset: GraphicsPreset) -> String {
        let name = preset_name(preset);
        if preset == self.graphics {
            format!("{name} {}", text::GRAPHICS_IN_USE)
        } else if preset == self.graphics_saved {
            format!("{name} {}", text::GRAPHICS_SAVED)
        } else {
            name.to_owned()
        }
    }

    /// The note of the Graphics page while the command line chose another
    /// preset than the saved one.
    pub fn graphics_override_note(&self) -> Option<&'static str> {
        (self.graphics != self.graphics_saved).then_some(text::GRAPHICS_OVERRIDE)
    }

    /// The highlighted answer of the new-game confirmation.
    pub fn confirm_choice(&self) -> ConfirmChoice {
        self.choice
    }

    /// Records that the browser could not be started, so the About page
    /// shows [`text::OPEN_FAILED`] until the player leaves it.
    pub fn note_link_failed(&mut self) {
        self.link_failed = true;
    }

    /// The note under the About page: why the project page did not open.
    /// `None` on every other page.
    pub fn about_note(&self) -> Option<&'static str> {
        (self.page == MenuPage::About && self.link_failed).then_some(text::OPEN_FAILED)
    }

    /// Applies one input and says what the game should do (see
    /// [`MenuCommand`] for which commands keep the menu open).
    pub fn apply(&mut self, input: MenuInput) -> MenuCommand {
        match self.page {
            MenuPage::Main => self.on_main(input),
            MenuPage::Missions => self.on_missions(input),
            MenuPage::Controls | MenuPage::Credits => self.on_read_only(input),
            MenuPage::Graphics => self.on_graphics(input),
            MenuPage::About => self.on_about(input),
            MenuPage::ConfirmNewGame => self.on_confirm(input),
        }
    }

    fn on_main(&mut self, input: MenuInput) -> MenuCommand {
        match input {
            MenuInput::Up => self.entry = self.step(false),
            MenuInput::Down => self.entry = self.step(true),
            MenuInput::Back => self.entry = MenuEntry::Quit,
            MenuInput::Confirm => return self.choose(),
        }
        MenuCommand::None
    }

    /// The next enabled entry up or down, wrapping around.
    fn step(&self, down: bool) -> MenuEntry {
        let n = MenuEntry::ALL.len();
        let at = self.entry.index();
        (1..=n)
            .map(|k| if down { (at + k) % n } else { (at + n - k) % n })
            .map(|i| MenuEntry::ALL[i])
            .find(|&e| self.is_enabled(e))
            .unwrap_or(self.entry)
    }

    fn choose(&mut self) -> MenuCommand {
        match self.entry {
            MenuEntry::Continue => MenuCommand::Continue,
            MenuEntry::NewGame if self.has_progress => {
                self.choice = ConfirmChoice::No;
                self.open(MenuPage::ConfirmNewGame)
            }
            MenuEntry::NewGame => MenuCommand::NewGame,
            MenuEntry::Missions => self.open(MenuPage::Missions),
            MenuEntry::Controls => self.open(MenuPage::Controls),
            MenuEntry::Graphics => {
                self.preset = preset_index(self.graphics);
                self.open(MenuPage::Graphics)
            }
            MenuEntry::Credits => self.open(MenuPage::Credits),
            MenuEntry::About => self.open(MenuPage::About),
            MenuEntry::Quit => MenuCommand::Quit,
        }
    }

    fn open(&mut self, page: MenuPage) -> MenuCommand {
        self.page = page;
        self.link_failed = false;
        MenuCommand::None
    }

    fn on_about(&mut self, input: MenuInput) -> MenuCommand {
        match input {
            MenuInput::Confirm => return MenuCommand::OpenProjectPage,
            MenuInput::Back => {
                self.open(MenuPage::Main);
            }
            MenuInput::Up | MenuInput::Down => {}
        }
        MenuCommand::None
    }

    fn on_missions(&mut self, input: MenuInput) -> MenuCommand {
        // The jobs, then the free choice row.
        let n = self.missions.len() + 1;
        match input {
            MenuInput::Up => self.mission = (self.mission + n - 1) % n,
            MenuInput::Down => self.mission = (self.mission + 1) % n,
            MenuInput::Back => self.page = MenuPage::Main,
            MenuInput::Confirm => match self.missions.get(self.mission) {
                Some(row) if row.is_playable() => return MenuCommand::StartMission(row.id),
                Some(_) => {}
                None => {
                    self.free_choice = !self.free_choice;
                    self.missions = rows_with_free_choice(&self.missions, self.free_choice);
                    return MenuCommand::SetFreeChoice(self.free_choice);
                }
            },
        }
        MenuCommand::None
    }

    fn on_graphics(&mut self, input: MenuInput) -> MenuCommand {
        let n = GraphicsPreset::ALL.len();
        match input {
            MenuInput::Up => self.preset = (self.preset + n - 1) % n,
            MenuInput::Down => self.preset = (self.preset + 1) % n,
            MenuInput::Back => self.page = MenuPage::Main,
            MenuInput::Confirm => {
                let chosen = self.selected_preset();
                self.graphics = chosen;
                self.graphics_saved = chosen;
                return MenuCommand::SetGraphics(chosen);
            }
        }
        MenuCommand::None
    }

    fn on_read_only(&mut self, input: MenuInput) -> MenuCommand {
        if matches!(input, MenuInput::Confirm | MenuInput::Back) {
            self.page = MenuPage::Main;
        }
        MenuCommand::None
    }

    fn on_confirm(&mut self, input: MenuInput) -> MenuCommand {
        match (input, self.choice) {
            (MenuInput::Up | MenuInput::Down, _) => self.choice = self.choice.other(),
            (MenuInput::Confirm, ConfirmChoice::Yes) => return MenuCommand::NewGame,
            (MenuInput::Confirm, ConfirmChoice::No) | (MenuInput::Back, _) => {
                self.page = MenuPage::Main;
            }
        }
        MenuCommand::None
    }
}

/// Every fixed string the menu can show, sorted and without duplicates:
/// the [`text`] table plus the mission titles from the campaign.
pub fn static_text() -> Vec<&'static str> {
    let mut all = vec![
        text::TITLE,
        text::TAGLINE,
        text::CONTINUE_DISABLED,
        text::MISSIONS_TITLE,
        text::MISSIONS_NOTE,
        text::CONTROLS,
        text::CONTROLS_NOTE,
        text::CREDITS_LABEL,
        text::CONFIRM_TITLE,
        text::CONFIRM_TEXT,
        text::OPEN_PROJECT_PAGE,
        text::OPEN_FAILED,
        text::MISSION_OPEN,
        text::MISSION_DONE_NO_RECORD,
        text::BEST_LOOT,
        text::BEST_CROWNS,
        text::FREE_CHOICE_ON,
        text::FREE_CHOICE_OFF,
        text::FREE_CHOICE_ON_NOTE,
        text::FREE_CHOICE_OFF_NOTE,
        text::GRAPHICS_NOTE,
        text::GRAPHICS_IN_USE,
        text::GRAPHICS_SAVED,
        text::GRAPHICS_OVERRIDE,
    ];
    all.extend(GraphicsPreset::ALL.map(preset_name));
    all.extend(GraphicsPreset::ALL.map(preset_note));
    all.extend(MenuEntry::ALL.map(MenuEntry::label));
    all.extend([ConfirmChoice::Yes, ConfirmChoice::No].map(ConfirmChoice::label));
    all.extend(text::CREDITS);
    all.extend(text::ABOUT);
    all.extend(MissionId::ALL.map(locked_reason));
    all.extend(MissionId::ALL.map(|id| mission_def(id).title));
    all.sort_unstable();
    all.dedup();
    all
}

/// The distinct characters (Unicode scalar values) of some texts, sorted.
/// A font needs one glyph per character; combining marks and emoji
/// sequences are listed per code point, as the font maps them.
pub fn glyphs_of<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<char> {
    let mut glyphs: Vec<char> = texts.into_iter().flat_map(str::chars).collect();
    glyphs.sort_unstable();
    glyphs.dedup();
    glyphs
}

/// Every character the menu can show: [`static_text`] plus the digits and
/// separator of numbers ([`text::NUMBER_GLYPHS`]).
pub fn required_glyphs() -> Vec<char> {
    let mut texts = static_text();
    texts.push(text::NUMBER_GLYPHS);
    glyphs_of(texts)
}

/// The characters of [`required_glyphs`] that a font lacks, given a test
/// for whether the font has a glyph.
pub fn missing_glyphs(has_glyph: impl Fn(char) -> bool) -> Vec<char> {
    required_glyphs()
        .into_iter()
        .filter(|&c| !has_glyph(c))
        .collect()
}

#[cfg(test)]
mod tests;
