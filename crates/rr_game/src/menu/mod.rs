// SPDX-License-Identifier: GPL-3.0-or-later
//! The main menu, the job board and the briefing on screen: "a lord's
//! hall, eaten in a tavern".
//!
//! The backdrop is a dark oak tavern table seen from above, lit by one
//! candle, with an ale mug, dice and coins. The menu itself is a sheet of
//! parchment pinned by a red wax seal, under two heraldic banners. The
//! mission list is the tavern job board with one notice per job. Every
//! picture is painted in code ([`art`]); the words come from
//! [`view`], which turns the `rr_core` menu state into plain rows.
//!
//! Keys: W/S or the arrows choose, Enter or Space take, Esc goes back. The
//! mouse selects a row by hovering and takes it with a click. Each chosen
//! command becomes a [`FlowRequest`]; the pause menu in
//! [`crate::screens`] draws its card with the same code.

pub mod art;
pub mod fonts;
pub mod view;

use crate::about::{LinkFailed, LinkOpener};
use crate::flow::{FlowRequest, MenuNotice, MenuState, Screen};
use crate::input::{InputBindings, ReadInput};
use crate::savegame::{OldSaves, SaveDir, start_folder};
use crate::textures::TextureSettings;
use bevy::app::AppExit;
use bevy::input::ButtonInput;
use bevy::picking::events::PointerMove;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use fonts::{MenuFonts, load_fonts};
use rr_core::campaign::MissionId;
use rr_core::menu::{MenuCommand, MenuInput};
use view::{
    Layout, RowAction, RowView, ScreenView, Stamp, add_saves_notice, briefing_view, menu_keys,
    menu_view, select_row,
};

/// Pictures of the menu, painted at startup.
#[derive(Resource, Debug, Clone, Default)]
pub struct MenuArt {
    /// The tavern table.
    pub table: Handle<Image>,
    /// The menu card.
    pub parchment: Handle<Image>,
    /// A job notice.
    pub notice: Handle<Image>,
    /// The red wax seal.
    pub seal: Handle<Image>,
    /// A heraldic banner.
    pub banner: Handle<Image>,
    /// The coat of arms on the card.
    pub arms: Handle<Image>,
    /// The ale mug.
    pub mug: Handle<Image>,
    /// Three dice.
    pub dice: [Handle<Image>; 3],
    /// A gold coin.
    pub gold: Handle<Image>,
    /// A silver coin.
    pub silver: Handle<Image>,
    /// The candle.
    pub candle: Handle<Image>,
    /// Its glow.
    pub glow: Handle<Image>,
    /// The job board.
    pub board: Handle<Image>,
    /// The selection marker.
    pub dagger: Handle<Image>,
    /// The tick of a finished journal entry.
    pub tick: Handle<Image>,
}

/// Picture size for a nominal size `n`: full size for real textures,
/// tiny for headless runs with small textures.
pub fn art_size(n: u32, max_size: u32) -> u32 {
    if max_size >= 512 {
        n
    } else {
        (n * max_size / 512).max(4)
    }
}

/// Paints every menu picture.
pub fn paint_art(
    mut commands: Commands,
    settings: Res<TextureSettings>,
    mut images: ResMut<Assets<Image>>,
) {
    let s = |n| art_size(n, settings.max_size);
    let mut add = |w: u32, h: u32, px: Vec<u8>| images.add(art::image(w, h, px));
    let (tw, th) = (s(800), s(450));
    let (cw, ch) = (s(512), s(640));
    let (nw, nh) = (s(300), s(380));
    let (bw, bh) = (s(96), s(300));
    let (dw, dh) = (s(64), s(24));
    let (gw, gh) = (s(640), s(400));
    commands.insert_resource(MenuArt {
        table: add(tw, th, art::table(tw, th, Vec2::new(0.88, 0.16))),
        parchment: add(cw, ch, art::parchment(cw, ch, 1)),
        notice: add(nw, nh, art::parchment(nw, nh, 2)),
        seal: add(s(128), s(128), art::wax_seal(s(128))),
        banner: add(bw, bh, art::banner(bw, bh)),
        arms: add(s(96), s(96), art::coat_of_arms(s(96))),
        mug: add(s(192), s(192), art::mug(s(192))),
        dice: [3, 5, 1].map(|f| add(s(64), s(64), art::die(s(64), f))),
        gold: add(s(64), s(64), art::coin(s(64), true)),
        silver: add(s(64), s(64), art::coin(s(64), false)),
        candle: add(s(128), s(128), art::candle(s(128))),
        glow: add(s(256), s(256), art::glow(s(256))),
        board: add(gw, gh, art::board(gw, gh)),
        dagger: add(dw, dh, art::dagger(dw, dh)),
        tick: add(s(48), s(48), art::tick(s(48))),
    });
}

/// The tavern backdrop of the menu.
#[derive(Component, Debug, Clone, Copy)]
pub struct MenuRoot;

/// The version line in the corner of the backdrop (WISH-025).
#[derive(Component, Debug, Clone, Copy)]
pub struct VersionTag;

/// Muted parchment ink of the version line: readable on the dark table,
/// quieter than the menu.
pub const VERSION_INK: Color = Color::srgba(0.86, 0.78, 0.6, 0.55);

/// Where the current menu screen is drawn.
#[derive(Component, Debug, Clone, Copy)]
pub struct MenuSlot;

/// The candle's glow on the table.
#[derive(Component, Debug, Clone, Copy)]
pub struct CandleGlow;

/// Which menu a row belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowOwner {
    /// The main menu, job board or briefing.
    Menu,
    /// The pause menu.
    Pause,
}

/// A row that the mouse can hover and click.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowButton {
    /// Which menu.
    pub owner: RowOwner,
    /// Position in the list.
    pub index: usize,
    /// What a click does.
    pub action: RowAction,
}

/// The ink line under the selected row; it is drawn from left to right
/// starting at `since` (real seconds).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Underline {
    /// When the row was selected.
    pub since: f32,
}

/// Seconds the underline takes to draw.
pub const UNDERLINE_SECONDS: f32 = 0.3;

/// A menu input from the keyboard.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuNav(pub MenuInput);

/// A row was clicked.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowClicked(pub RowButton);

/// The mouse moved onto a row.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowHovered(pub RowButton);

/// A menu sound to play: a knock on the table, a parchment rustle, a coin
/// clink or a soft thud (WISH-016).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuSound {
    /// The highlight moved to another row.
    Move,
    /// A page turned: another page of the menu or a briefing opened.
    Page,
    /// Something was chosen.
    Confirm,
    /// Back one page.
    Back,
}

impl MenuSound {
    /// Every menu sound.
    pub const ALL: [Self; 4] = [Self::Move, Self::Page, Self::Confirm, Self::Back];
}

/// The sound of a menu input; `page_turned` tells that a confirm opened
/// another page instead of choosing something.
pub fn menu_sound(input: MenuInput, page_turned: bool) -> MenuSound {
    match input {
        MenuInput::Up | MenuInput::Down => MenuSound::Move,
        MenuInput::Back => MenuSound::Back,
        MenuInput::Confirm if page_turned => MenuSound::Page,
        MenuInput::Confirm => MenuSound::Confirm,
    }
}

/// How much the candle flares after a choice (`0..=1`, fading).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct CandleFlare(pub f32);

/// Ink colour with an alpha.
pub fn ink(a: f32) -> Color {
    let [r, g, b, _] = art::INK;
    Color::srgba(r, g, b, a)
}

/// Faded red ink of the DONE stamp.
pub const STAMP_RED: Color = Color::srgba(0.55, 0.12, 0.1, 0.85);

/// Underline length in percent, `t` seconds after selection.
pub fn underline_percent(t: f32) -> f32 {
    (t / UNDERLINE_SECONDS).clamp(0.0, 1.0) * 100.0
}

/// Glow strength of the candle at real time `t` with a flare.
pub fn glow_alpha(t: f32, flare: f32) -> f32 {
    (0.72 + 0.12 * (t * 7.3).sin() + 0.08 * (t * 12.9 + 1.0).sin() + 0.35 * flare).clamp(0.0, 1.0)
}

/// Every word the menus can show (for the font check).
pub fn all_menu_text(bindings: &InputBindings) -> Vec<String> {
    let mut out: Vec<String> = vec![
        view::LIST_KEYS,
        view::READ_KEYS,
        view::BRIEF_KEYS,
        view::BACK,
        view::TAKE_JOB,
        view::BRIEF_BY,
        crate::about::ABOUT_KEYS,
        "DONE",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    for (name, keys) in view::control_pairs(bindings) {
        out.push(name);
        out.push(keys);
    }
    for id in MissionId::ALL {
        let v = briefing_view(id, bindings);
        out.extend(v.body);
        out.push(v.title);
    }
    out.extend(crate::screens::all_pause_text(bindings));
    out.extend(crate::journal::all_journal_text(bindings));
    out.push(crate::version::current());
    out.push(crate::about::this_build_line());
    out.extend(view::saves_notice(
        std::path::Path::new("/data/rust_and_robbery/saves"),
        Some(std::path::Path::new("saves")),
        std::path::Path::new("/home/player"),
    ));
    out
}

/// Every title the blackletter font shows.
pub fn all_titles() -> Vec<String> {
    let mut out: Vec<String> = [
        rr_core::menu::text::TITLE,
        rr_core::menu::text::MISSIONS_TITLE,
        rr_core::menu::text::CONTROLS,
        rr_core::menu::text::GRAPHICS,
        rr_core::menu::text::CREDITS_LABEL,
        rr_core::menu::text::ABOUT_LABEL,
        rr_core::menu::text::CONFIRM_TITLE,
        crate::screens::PAUSE_TITLE,
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    out.extend(MissionId::ALL.map(|id| rr_core::campaign::mission_def(id).title.to_string()));
    out
}

/// A picture stretched over its whole node (sheets, boards, the table).
pub fn sheet(image: &Handle<Image>) -> ImageNode {
    ImageNode {
        image_mode: NodeImageMode::Stretch,
        visual_box: VisualBox::BorderBox,
        ..ImageNode::new(image.clone())
    }
}

fn full() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

fn at(left: Val, top: Val, size: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left,
        top,
        width: size,
        height: size,
        ..default()
    }
}

/// Builds the tavern backdrop (hidden while the level is on screen).
pub fn spawn_menu_root(mut commands: Commands, art: Res<MenuArt>, fonts: Res<MenuFonts>) {
    commands
        .spawn((
            Node {
                display: Display::None,
                ..full()
            },
            sheet(&art.table),
            GlobalZIndex(30),
            MenuRoot,
        ))
        .with_children(|t| {
            t.spawn((
                ImageNode::new(art.glow.clone()),
                at(percent(66), percent(-22), px(620)),
                CandleGlow,
            ));
            t.spawn((
                ImageNode::new(art.candle.clone()),
                at(percent(85), percent(9), px(120)),
            ));
            t.spawn((
                ImageNode::new(art.mug.clone()),
                at(percent(4), percent(8), px(200)),
            ));
            for (i, die) in art.dice.iter().enumerate() {
                let x = 7.0 + 4.5 * i as f32;
                t.spawn((
                    ImageNode::new(die.clone()),
                    at(percent(x), percent(76.0 + 3.0 * (i % 2) as f32), px(58)),
                    UiTransform::from_rotation(Rot2::radians(0.4 * i as f32 - 0.3)),
                ));
            }
            for (i, (x, y)) in [(84.0, 74.0), (87.5, 79.0), (82.0, 82.0), (88.0, 70.5)]
                .into_iter()
                .enumerate()
            {
                let coin = if i == 2 { &art.silver } else { &art.gold };
                t.spawn((
                    ImageNode::new(coin.clone()),
                    at(percent(x), percent(y), px(52)),
                ));
            }
            for x in [23.5, 70.5] {
                t.spawn((
                    ImageNode::new(art.banner.clone()),
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent(x),
                        top: px(0),
                        width: px(90),
                        height: px(300),
                        ..default()
                    },
                ));
            }
            t.spawn((
                Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..full()
                },
                MenuSlot,
            ));
            t.spawn((
                Text::new(crate::version::current()),
                fonts.body(15.0),
                TextColor(VERSION_INK),
                Node {
                    position_type: PositionType::Absolute,
                    right: px(18),
                    bottom: px(12),
                    ..default()
                },
                VersionTag,
            ));
        });
}

/// Shows the backdrop while a menu screen is up.
pub fn show_menu_root(screen: Res<Screen>, mut roots: Query<&mut Node, With<MenuRoot>>) {
    let display = if screen.is_game() {
        Display::None
    } else {
        Display::Flex
    };
    for mut node in &mut roots {
        if node.display != display {
            node.display = display;
        }
    }
}

/// What to draw for a menu screen; nothing while the level is up.
/// `saves` is the old-saves notice of the main page (WISH-085).
pub fn screen_view(
    screen: Screen,
    menu: &MenuState,
    notice: &MenuNotice,
    saves: Option<&str>,
    bindings: &InputBindings,
) -> Option<ScreenView> {
    match screen {
        Screen::MainMenu => {
            let mut view = menu_view(&menu.0, bindings, notice.0.as_deref());
            add_saves_notice(&mut view, &menu.0, saves);
            Some(view)
        }
        Screen::Briefing(id) => Some(briefing_view(id, bindings)),
        Screen::Game => None,
    }
}

/// Redraws the menu screen when it changed.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn redraw_menu(
    mut commands: Commands,
    time: Res<Time<Real>>,
    screen: Res<Screen>,
    menu: Res<MenuState>,
    notice: Res<MenuNotice>,
    (dir, old): (Res<SaveDir>, Res<OldSaves>),
    bindings: Res<InputBindings>,
    art: Res<MenuArt>,
    fonts: Res<MenuFonts>,
    slots: Query<Entity, With<MenuSlot>>,
) {
    if !(screen.is_changed() || menu.is_changed() || notice.is_changed() || dir.is_changed()) {
        return;
    }
    let saves = view::saves_notice(&dir.0, old.0.as_deref(), &start_folder());
    let view = screen_view(*screen, &menu, &notice, saves.as_deref(), &bindings);
    let now = time.elapsed_secs();
    for slot in &slots {
        commands.entity(slot).despawn_related::<Children>();
        if let Some(view) = &view {
            let style = Style {
                art: &art,
                fonts: &fonts,
                now,
                owner: RowOwner::Menu,
            };
            commands
                .entity(slot)
                .with_children(|p| spawn_view(p, view, &style));
        }
    }
}

/// What the drawing code needs besides the view.
#[derive(Debug)]
pub struct Style<'a> {
    /// Pictures.
    pub art: &'a MenuArt,
    /// Fonts.
    pub fonts: &'a MenuFonts,
    /// Real time now, for the underline.
    pub now: f32,
    /// Owner of the rows.
    pub owner: RowOwner,
}

/// Draws a screen into `p`.
pub fn spawn_view(p: &mut ChildSpawnerCommands, view: &ScreenView, style: &Style) {
    match view.layout {
        Layout::Card => spawn_card(p, view, style, 600.0, 800.0),
        // The About card is as wide as the briefing, so the project address
        // fits on one line.
        Layout::Briefing | Layout::About => spawn_card(p, view, style, 900.0, 840.0),
        Layout::Board => spawn_board(p, view, style),
    }
}

/// The parchment card: title, lines, two columns, rows and key help,
/// with the coat of arms in a corner and the wax seal at the bottom.
pub fn spawn_card(p: &mut ChildSpawnerCommands, view: &ScreenView, style: &Style, w: f32, h: f32) {
    let fonts = style.fonts;
    let long = view.layout == Layout::Briefing;
    p.spawn((
        sheet(&style.art.parchment),
        Node {
            width: px(w),
            height: px(h),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::axes(px(72), px(56)),
            row_gap: px(6),
            ..default()
        },
    ))
    .with_children(|c| {
        c.spawn((
            ImageNode::new(style.art.arms.clone()),
            at(px(26), px(26), px(64)),
        ));
        c.spawn((
            ImageNode::new(style.art.seal.clone()),
            Node {
                position_type: PositionType::Absolute,
                right: px(-34),
                bottom: px(-30),
                width: px(132),
                height: px(132),
                ..default()
            },
        ));
        let title_size = if view.title.chars().count() > 18 {
            46.0
        } else {
            60.0
        };
        c.spawn((
            Text::new(view.title.clone()),
            fonts.title(title_size),
            TextColor(ink(0.95)),
        ));
        for (i, line) in view.body.iter().enumerate() {
            let size = if long && i == 1 { 17.5 } else { 19.0 };
            c.spawn((
                Text::new(line.clone()),
                fonts.body(size),
                TextColor(ink(0.82)),
                TextLayout::justify(if long { Justify::Left } else { Justify::Center }),
                Node {
                    max_width: percent(100),
                    margin: UiRect::bottom(px(4)),
                    ..default()
                },
            ));
        }
        if !view.pairs.is_empty() {
            c.spawn(Node {
                width: percent(100),
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: px(2),
                ..default()
            })
            .with_children(|grid| {
                for (name, keys) in &view.pairs {
                    grid.spawn(Node {
                        width: percent(47),
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    })
                    .with_children(|r| {
                        r.spawn((
                            Text::new(name.clone()),
                            fonts.body(15.0),
                            TextColor(ink(0.8)),
                        ));
                        r.spawn((
                            Text::new(keys.clone()),
                            fonts.body(15.0),
                            TextColor(ink(0.95)),
                        ));
                    });
                }
            });
        }
        c.spawn(Node {
            flex_direction: FlexDirection::Column,
            margin: UiRect::top(px(12)),
            row_gap: px(4),
            ..default()
        })
        .with_children(|list| {
            for (i, row) in view.rows.iter().enumerate() {
                spawn_row(list, row, i, style, if long { 26.0 } else { 30.0 });
            }
        });
        c.spawn((
            Text::new(view.footer.clone()),
            fonts.body(15.0),
            TextColor(ink(0.6)),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(26),
                ..default()
            },
        ));
    });
}

/// One selectable row: dagger marker, label, ink underline, detail.
pub fn spawn_row(
    p: &mut ChildSpawnerCommands,
    row: &RowView,
    index: usize,
    style: &Style,
    size: f32,
) {
    let fonts = style.fonts;
    let strength = if row.enabled { 0.95 } else { 0.38 };
    let mut button = p.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            padding: UiRect::vertical(px(2)),
            ..default()
        },
        RowButton {
            owner: style.owner,
            index,
            action: row.action,
        },
        bevy::ui_widgets::Button,
    ));
    if !row.enabled {
        // The button widget sends no click for a disabled row.
        button.insert(bevy::ui::InteractionDisabled);
    }
    button.with_children(|r| {
        r.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        })
        .with_children(|line| {
            line.spawn((
                ImageNode::new(style.art.dagger.clone()),
                Node {
                    width: px(44),
                    height: px(17),
                    ..default()
                },
                if row.selected {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            ));
            line.spawn((
                Text::new(row.label.clone()),
                fonts.body(size),
                TextColor(ink(strength)),
            ));
        });
        if row.selected {
            r.spawn((
                Node {
                    height: px(2),
                    width: percent(0),
                    margin: UiRect::left(px(54)),
                    ..default()
                },
                BackgroundColor(ink(0.8)),
                Underline { since: style.now },
            ));
        }
        if let Some(detail) = &row.detail {
            r.spawn((
                Text::new(detail.clone()),
                fonts.body(15.0),
                TextColor(ink(0.55)),
                Node {
                    margin: UiRect::left(px(54)),
                    max_width: px(420),
                    ..default()
                },
            ));
        }
    });
}

/// The job board: a notice per job, nailed to the planks; done jobs are
/// stamped, locked jobs are sealed letters.
pub fn spawn_board(p: &mut ChildSpawnerCommands, view: &ScreenView, style: &Style) {
    let fonts = style.fonts;
    p.spawn((
        sheet(&style.art.board),
        Node {
            width: px(1120),
            height: px(700),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::axes(px(50), px(36)),
            row_gap: px(10),
            ..default()
        },
    ))
    .with_children(|b| {
        b.spawn((
            Text::new(view.title.clone()),
            fonts.title(58.0),
            TextColor(Color::srgb(0.86, 0.78, 0.6)),
        ));
        for line in &view.body {
            b.spawn((
                Text::new(line.clone()),
                fonts.body(19.0),
                TextColor(Color::srgb(0.8, 0.72, 0.56)),
            ));
        }
        b.spawn(Node {
            column_gap: px(36),
            margin: UiRect::top(px(14)),
            ..default()
        })
        .with_children(|row| {
            for (i, job) in view
                .rows
                .iter()
                .enumerate()
                .filter(|(_, r)| r.stamp != Stamp::None)
            {
                spawn_notice(row, job, i, style);
            }
        });
        b.spawn(Node {
            margin: UiRect::top(px(10)),
            column_gap: px(20),
            ..default()
        })
        .with_children(|back| {
            for (i, row) in view
                .rows
                .iter()
                .enumerate()
                .filter(|(_, r)| r.stamp == Stamp::None)
            {
                // A tab with a note gets a fixed width, so its text wraps
                // inside the torn edge of the strip instead of running off it.
                let (width, side) = if row.detail.is_some() {
                    (px(560), px(44))
                } else {
                    (Val::Auto, px(26))
                };
                back.spawn((
                    sheet(&style.art.notice),
                    Node {
                        width,
                        padding: UiRect::axes(side, px(8)),
                        ..default()
                    },
                ))
                .with_children(|tab| spawn_row(tab, row, i, style, 24.0));
            }
        });
        let _ = fonts;
    });
}

/// One notice of the job board.
pub fn spawn_notice(p: &mut ChildSpawnerCommands, job: &RowView, index: usize, style: &Style) {
    let fonts = style.fonts;
    let sealed = job.stamp == Stamp::Sealed;
    let tint = if sealed {
        Color::srgb(0.78, 0.72, 0.62)
    } else {
        Color::WHITE
    };
    let lift = if job.selected { 1.05 } else { 1.0 };
    p.spawn((
        sheet(&style.art.notice).with_color(tint),
        Node {
            width: px(300),
            height: px(400),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::axes(px(30), px(40)),
            row_gap: px(10),
            ..default()
        },
        UiTransform::from_scale(Vec2::splat(lift)),
        RowButton {
            owner: style.owner,
            index,
            action: job.action,
        },
        bevy::ui_widgets::Button,
    ))
    .with_children(|n| {
        n.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                width: px(10),
                height: px(10),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgb(0.12, 0.1, 0.09)),
        ));
        n.spawn((
            ImageNode::new(style.art.dagger.clone()),
            Node {
                width: px(46),
                height: px(17),
                ..default()
            },
            if job.selected {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        ));
        n.spawn((
            Text::new(job.label.clone()),
            fonts.body(25.0),
            TextColor(ink(if sealed { 0.6 } else { 0.95 })),
            TextLayout::justify(Justify::Center),
        ));
        if job.selected {
            n.spawn((
                Node {
                    height: px(2),
                    width: percent(0),
                    ..default()
                },
                BackgroundColor(ink(0.8)),
                Underline { since: style.now },
            ));
        }
        match job.stamp {
            Stamp::Done => {
                n.spawn((
                    Text::new("DONE"),
                    fonts.body(40.0),
                    TextColor(STAMP_RED),
                    Node {
                        border: UiRect::all(px(3)),
                        padding: UiRect::axes(px(10), px(0)),
                        ..default()
                    },
                    BorderColor::all(STAMP_RED),
                    UiTransform::from_rotation(Rot2::radians(-0.22)),
                ));
            }
            Stamp::Sealed => {
                n.spawn((
                    ImageNode::new(style.art.seal.clone()),
                    Node {
                        width: px(88),
                        height: px(88),
                        ..default()
                    },
                ));
            }
            Stamp::Open | Stamp::None => {}
        }
        // Every job has a detail line (its record, reason or state).
        n.spawn((
            Text::new(job.detail.clone().unwrap_or_default()),
            fonts.body(17.0),
            TextColor(ink(0.75)),
            TextLayout::justify(Justify::Center),
        ));
    });
}

/// Draws the underlines from left to right and lets the candle flicker
/// (and flare after a choice). Uses real time: game time stands still in
/// the menus.
pub fn animate_menu(
    time: Res<Time<Real>>,
    mut flare: ResMut<CandleFlare>,
    mut glows: Query<&mut ImageNode, With<CandleGlow>>,
    mut lines: Query<(&Underline, &mut Node)>,
) {
    let now = time.elapsed_secs();
    flare.0 = (flare.0 - time.delta_secs() * 1.5).max(0.0);
    for mut image in &mut glows {
        image.color = Color::srgba(1.0, 1.0, 1.0, glow_alpha(now, flare.0));
    }
    for (line, mut node) in &mut lines {
        let width = percent(underline_percent(now - line.since));
        if node.width != width {
            node.width = width;
        }
    }
}

/// Reads the menu keys while a menu screen is up.
pub fn read_menu_keys(
    screen: Res<Screen>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut nav: MessageWriter<MenuNav>,
) {
    let Some(keys) = keys.filter(|_| !screen.is_game()) else {
        return;
    };
    nav.write_batch(menu_keys(&keys).into_iter().map(MenuNav));
}

/// Turns a click on a row into a message.
pub fn on_row_click(
    activate: On<Activate>,
    rows: Query<&RowButton>,
    mut out: MessageWriter<RowClicked>,
) {
    if let Ok(row) = rows.get(activate.entity) {
        out.write(RowClicked(*row));
    }
}

/// Turns the mouse moving over a row into a message. Only real motion
/// counts: a row drawn anew under a resting mouse gets `PointerOver` again,
/// and that must not take the highlight back from the keys.
pub fn on_row_move(
    moved: On<PointerMove>,
    rows: Query<&RowButton>,
    mut out: MessageWriter<RowHovered>,
) {
    if let Ok(row) = rows.get(moved.entity) {
        out.write(RowHovered(*row));
    }
}

/// The menu inputs of a click: select the row, then take it. A click on a
/// row that cannot be selected gives no input.
pub fn click_inputs(menu: &mut rr_core::menu::MainMenu, action: RowAction) -> Vec<MenuInput> {
    match action {
        // A disabled row keeps the highlight elsewhere: the click is lost
        // rather than taking the highlighted row.
        RowAction::Pick(i) => {
            select_row(menu, i);
            if view::selected_row(menu) == Some(i) {
                vec![MenuInput::Confirm]
            } else {
                Vec::new()
            }
        }
        RowAction::Back => vec![MenuInput::Back],
    }
}

/// The menu input of a click in a briefing. Its one job row takes the job;
/// the main menu behind the briefing keeps its highlight.
pub fn briefing_input(action: RowAction) -> MenuInput {
    match action {
        RowAction::Pick(_) => MenuInput::Confirm,
        RowAction::Back => MenuInput::Back,
    }
}

/// What a briefing does with an input.
pub fn briefing_request(id: MissionId, input: MenuInput) -> Option<FlowRequest> {
    match input {
        MenuInput::Confirm => Some(FlowRequest::Start(id)),
        MenuInput::Back => Some(FlowRequest::OpenMenu { jobs: true }),
        MenuInput::Up | MenuInput::Down => None,
    }
}

/// Applies keys, clicks and hovers to the menu and acts on its commands.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn drive_menu(
    screen: Res<Screen>,
    mut menu: ResMut<MenuState>,
    mut nav: MessageReader<MenuNav>,
    mut clicks: MessageReader<RowClicked>,
    mut hovers: MessageReader<RowHovered>,
    mut flow: MessageWriter<FlowRequest>,
    mut exit: MessageWriter<AppExit>,
    mut sound: MessageWriter<MenuSound>,
    mut flare: ResMut<CandleFlare>,
    opener: Res<LinkOpener>,
    failed: Res<LinkFailed>,
) {
    let mut state = menu.0.clone();
    // A browser program that ended with an error; the menu shows the note
    // only on the About page and clears it when the page is left.
    if failed.take() {
        let url = rr_core::menu::text::PROJECT_URL;
        warn!("the browser program for {url} ended with an error");
        state.note_link_failed();
    }
    let mut inputs: Vec<MenuInput> = nav.read().map(|n| n.0).collect();
    for hover in hovers.read().filter(|h| h.0.owner == RowOwner::Menu) {
        if let (Screen::MainMenu, RowAction::Pick(i)) = (*screen, hover.0.action)
            && select_row(&mut state, i)
        {
            sound.write(MenuSound::Move);
        }
    }
    for click in clicks.read().filter(|c| c.0.owner == RowOwner::Menu) {
        match *screen {
            Screen::Briefing(_) => inputs.push(briefing_input(click.0.action)),
            _ => inputs.extend(click_inputs(&mut state, click.0.action)),
        }
    }
    for input in inputs {
        let page = state.page();
        let (request, stays) = match *screen {
            Screen::MainMenu => {
                let command = state.apply(input);
                let request = match command {
                    MenuCommand::None => None,
                    MenuCommand::Continue => Some(FlowRequest::Continue),
                    MenuCommand::StartMission(id) => Some(FlowRequest::Brief(id)),
                    MenuCommand::NewGame => Some(FlowRequest::NewGame),
                    MenuCommand::SetFreeChoice(on) => Some(FlowRequest::SetFreeChoice(on)),
                    MenuCommand::SetGraphics(preset) => Some(FlowRequest::SetGraphics(preset)),
                    MenuCommand::Quit => {
                        exit.write(AppExit::Success);
                        None
                    }
                    MenuCommand::OpenProjectPage => {
                        let url = rr_core::menu::text::PROJECT_URL;
                        if let Err(err) = opener.open(url, &failed) {
                            warn!("could not open {url}: {err}");
                            state.note_link_failed();
                        }
                        None
                    }
                };
                (request, command.keeps_menu_open())
            }
            Screen::Briefing(id) => {
                let request = briefing_request(id, input);
                (request, request.is_none())
            }
            Screen::Game => break,
        };
        let turned = state.page() != page || matches!(request, Some(FlowRequest::Brief(_)));
        sound.write(menu_sound(input, turned));
        if input == MenuInput::Confirm {
            flare.0 = 1.0;
        }
        if let Some(request) = request {
            flow.write(request);
        }
        if !stays {
            break;
        }
    }
    if state != menu.0 {
        menu.0 = state;
    }
}

/// The menu screens.
#[derive(Debug, Default)]
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CandleFlare>()
            .init_resource::<MenuFonts>()
            .init_resource::<LinkOpener>()
            .init_resource::<LinkFailed>()
            .add_message::<MenuNav>()
            .add_message::<RowClicked>()
            .add_message::<RowHovered>()
            .add_message::<MenuSound>()
            .add_message::<AppExit>()
            .add_observer(on_row_click)
            .add_observer(on_row_move)
            .add_systems(Startup, (load_fonts, paint_art, spawn_menu_root).chain())
            .add_systems(PreUpdate, read_menu_keys.after(ReadInput))
            .add_systems(
                Update,
                (drive_menu, show_menu_root, redraw_menu, animate_menu).chain(),
            );
    }
}

#[cfg(test)]
mod tests;
