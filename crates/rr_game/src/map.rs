// SPDX-License-Identifier: GPL-3.0-or-later
//! The parchment map (M): reveals the yard as the player explores it.
//!
//! The yard is split into one-metre cells. Cells within
//! [`REVEAL_RADIUS`] of the player become explored. The map image is
//! painted from the level's solid boxes, but only over explored cells;
//! the rest stays blank parchment. The player is marked; guards never are.

use crate::collision::Aabb;
use crate::hud::{BRASS, PARCHMENT, SOOT};
use crate::level::StaticWorld;
use crate::level::blueprint::LevelLayout;
use crate::player::{GameCommand, PlayerState};
use crate::textures::noise::value_noise;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Side of a map cell in metres.
pub const MAP_CELL: f32 = 1.0;
/// Distance around the player that gets explored, in metres.
pub const REVEAL_RADIUS: f32 = 4.5;
/// Pixels per map cell in the painted image.
pub const PIXELS_PER_CELL: usize = 8;
/// The largest map picture on screen, in pixels.
pub const MAP_AREA: Vec2 = Vec2::new(640.0, 480.0);
/// Width of the brass frame around the map picture, in pixels.
pub const MAP_BORDER: f32 = 3.0;
/// Parchment colour.
pub const PAPER: [u8; 3] = [214, 196, 158];
/// Ink colour for walls and solid things.
pub const INK: [u8; 3] = [72, 52, 34];
/// Brightness of parchment the player has not explored yet (a soot smudge).
pub const UNEXPLORED_SHADE: f32 = 0.6;

/// Explored cells of the yard.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct ExploredMap {
    origin: Vec2,
    width: usize,
    height: usize,
    seen: Vec<bool>,
}

/// Why an encoded map could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapDecodeError {
    /// Wrong number of digits for this map.
    Length,
    /// A character that is not a hex digit.
    Digit,
    /// An explored cell beyond the end of this map.
    Padding,
}

fn to_index(v: f32) -> usize {
    // Callers pass finite, non-negative values; `as` saturates otherwise.
    v.max(0.0) as usize
}

impl ExploredMap {
    /// An unexplored map over the x/z extent of `area`.
    pub fn new(area: Aabb) -> Self {
        let width = to_index(((area.max.x - area.min.x) / MAP_CELL).ceil()).max(1);
        let height = to_index(((area.max.z - area.min.z) / MAP_CELL).ceil()).max(1);
        Self {
            origin: Vec2::new(area.min.x, area.min.z),
            width,
            height,
            seen: vec![false; width * height],
        }
    }

    /// Columns.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Rows.
    pub fn height(&self) -> usize {
        self.height
    }

    /// True when the cell was explored.
    pub fn is_seen(&self, col: usize, row: usize) -> bool {
        col < self.width && row < self.height && self.seen[row * self.width + col]
    }

    /// Number of explored cells.
    pub fn count(&self) -> usize {
        self.seen.iter().filter(|s| **s).count()
    }

    /// Centre of a cell.
    pub fn center_of(&self, col: usize, row: usize) -> Vec2 {
        self.origin + (Vec2::new(col as f32, row as f32) + 0.5) * MAP_CELL
    }

    /// Where `p` lies on the map, from (0, 0) to (1, 1).
    pub fn fraction_of(&self, p: Vec3) -> Vec2 {
        let size = Vec2::new(self.width as f32, self.height as f32) * MAP_CELL;
        ((Vec2::new(p.x, p.z) - self.origin) / size).clamp(Vec2::ZERO, Vec2::ONE)
    }

    /// Explores every cell whose centre lies within `radius` of `p`.
    /// Returns true when something new was explored.
    pub fn reveal(&mut self, p: Vec3, radius: f32) -> bool {
        let here = Vec2::new(p.x, p.z);
        let mut changed = false;
        for row in 0..self.height {
            for col in 0..self.width {
                let i = row * self.width + col;
                if !self.seen[i] && self.center_of(col, row).distance(here) <= radius {
                    self.seen[i] = true;
                    changed = true;
                }
            }
        }
        changed
    }

    /// Explored cells as hex digits, four cells per digit.
    pub fn encode(&self) -> String {
        self.seen
            .chunks(4)
            .map(|c| {
                let v = c
                    .iter()
                    .enumerate()
                    .fold(0u32, |acc, (i, s)| acc | (u32::from(*s) << i));
                char::from_digit(v, 16).unwrap_or('0')
            })
            .collect()
    }

    /// Restores explored cells from [`ExploredMap::encode`].
    ///
    /// # Errors
    /// [`MapDecodeError`] when the text does not fit this map; the map is
    /// left unchanged then.
    pub fn decode(&mut self, text: &str) -> Result<(), MapDecodeError> {
        if text.chars().count() != self.seen.len().div_ceil(4) {
            return Err(MapDecodeError::Length);
        }
        let digits: Vec<u32> = text
            .chars()
            .map(|c| c.to_digit(16).ok_or(MapDecodeError::Digit))
            .collect::<Result<_, _>>()?;
        let bit = |i: usize| digits[i / 4] & (1 << (i % 4)) != 0;
        if (self.seen.len()..digits.len() * 4).any(bit) {
            return Err(MapDecodeError::Padding);
        }
        for (i, s) in self.seen.iter_mut().enumerate() {
            *s = bit(i);
        }
        Ok(())
    }

    /// Makes every cell unexplored again.
    pub fn forget(&mut self) {
        self.seen.fill(false);
    }
}

/// Solid boxes that belong on a map (walls, crates, the rampart).
pub fn map_walls(boxes: &[Aabb]) -> Vec<Aabb> {
    boxes
        .iter()
        .filter(|b| b.max.y > 0.3 && b.min.y < 2.0)
        .copied()
        .collect()
}

/// RGBA pixels of the map image, row by row from the north edge.
pub fn map_pixels(map: &ExploredMap, walls: &[Aabb]) -> Vec<u8> {
    let mut out = vec![0; map.width * map.height * PIXELS_PER_CELL * PIXELS_PER_CELL * 4];
    for row in 0..map.height {
        for col in 0..map.width {
            paint_cell(&mut out, map, walls, col, row);
        }
    }
    out
}

/// Paints the block of cell `col`, `row` into the map image `out` (as
/// made by [`map_pixels`]).
pub fn paint_cell(out: &mut [u8], map: &ExploredMap, walls: &[Aabb], col: usize, row: usize) {
    let w = map.width * PIXELS_PER_CELL;
    let px = MAP_CELL / PIXELS_PER_CELL as f32;
    let seen = map.is_seen(col, row);
    let shade = if seen { 1.0 } else { UNEXPLORED_SHADE };
    // Only the walls over this cell can ink it.
    let lo = map.origin + Vec2::new(col as f32, row as f32) * MAP_CELL;
    let hi = lo + Vec2::splat(MAP_CELL);
    let near: Vec<&Aabb> = walls
        .iter()
        .filter(|b| b.min.x <= hi.x && b.max.x >= lo.x && b.min.z <= hi.y && b.max.z >= lo.y)
        .collect();
    for y in row * PIXELS_PER_CELL..(row + 1) * PIXELS_PER_CELL {
        for x in col * PIXELS_PER_CELL..(col + 1) * PIXELS_PER_CELL {
            let world = map.origin + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * px;
            let grain = value_noise(x as f32 * 0.21, y as f32 * 0.21, 4096, 7);
            let mut rgb = PAPER.map(|c| (f32::from(c) * (0.92 + 0.1 * grain) * shade) as u8);
            let solid = near.iter().any(|b| {
                world.x >= b.min.x && world.x <= b.max.x && world.y >= b.min.z && world.y <= b.max.z
            });
            if seen && solid {
                rgb = INK;
            }
            let i = (y * w + x) * 4;
            out[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
}

/// Brings the map image from `before` (what it shows) up to `map`: the
/// cells explored (or forgotten, after a load) since then are painted.
/// Returns how many cells were painted.
pub fn repaint_changes(
    out: &mut [u8],
    before: &ExploredMap,
    map: &ExploredMap,
    walls: &[Aabb],
) -> usize {
    let mut painted = 0;
    for row in 0..map.height {
        for col in 0..map.width {
            if map.is_seen(col, row) != before.is_seen(col, row) {
                paint_cell(out, map, walls, col, row);
                painted += 1;
            }
        }
    }
    painted
}

/// Size of the map picture for a map of `cols` by `rows` cells: the map's
/// shape, as large as fits in [`MAP_AREA`]. The picture fills its frame, so
/// a mark placed in percent of the frame sits on the drawn map.
#[allow(
    clippy::cast_precision_loss,
    reason = "maps are a few hundred cells across"
)]
pub fn map_picture_size(cols: usize, rows: usize) -> Vec2 {
    let (cols, rows) = (cols.max(1) as f32, rows.max(1) as f32);
    if cols * MAP_AREA.y <= rows * MAP_AREA.x {
        Vec2::new(MAP_AREA.y * cols / rows, MAP_AREA.y)
    } else {
        Vec2::new(MAP_AREA.x, MAP_AREA.x * rows / cols)
    }
}

/// Map shown.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MapShown(pub bool);

/// The map image handle.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct MapImage(pub Handle<Image>);

/// Marks the map overlay.
#[derive(Component, Debug, Clone, Copy)]
pub struct MapOverlay;

/// Marks the player's mark on the map.
#[derive(Component, Debug, Clone, Copy)]
pub struct PlayerMark;

/// Creates the map and its overlay once the level exists.
pub fn setup_map(
    mut commands: Commands,
    layout: Res<LevelLayout>,
    mut images: ResMut<Assets<Image>>,
) {
    let map = ExploredMap::new(layout.interior);
    let image = Image::new_fill(
        Extent3d {
            width: (map.width() * PIXELS_PER_CELL) as u32,
            height: (map.height() * PIXELS_PER_CELL) as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[PAPER[0], PAPER[1], PAPER[2], 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let handle = images.add(image);
    let picture = map_picture_size(map.width(), map.height());
    commands.insert_resource(map);
    commands.insert_resource(MapImage(handle.clone()));
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                display: Display::None,
                ..default()
            },
            BackgroundColor(SOOT),
            MapOverlay,
            GlobalZIndex(5),
        ))
        .with_children(|o| {
            o.spawn((
                Text::new(layout.name.clone()),
                TextFont::from_font_size(24.0),
                TextColor(PARCHMENT),
            ));
            o.spawn((
                ImageNode::new(handle),
                Node {
                    width: px(picture.x + 2.0 * MAP_BORDER),
                    height: px(picture.y + 2.0 * MAP_BORDER),
                    border: UiRect::all(px(MAP_BORDER)),
                    ..default()
                },
                BorderColor::all(BRASS),
            ))
            .with_child((
                Node {
                    position_type: PositionType::Absolute,
                    width: px(10),
                    height: px(10),
                    margin: UiRect::new(px(-5), px(0), px(-5), px(0)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.55, 0.12, 0.08)),
                PlayerMark,
            ));
        });
}

/// Explores around the player.
pub fn explore(state: Res<PlayerState>, map: Option<ResMut<ExploredMap>>) {
    if let Some(mut map) = map {
        let p = state.position();
        // Only write (and so mark changed) when something new was seen.
        if map.bypass_change_detection().reveal(p, REVEAL_RADIUS) {
            map.set_changed();
        }
    }
}

/// Toggles the map and repaints it while it is open.
#[allow(clippy::too_many_arguments)] // UI reads many things.
pub fn show_map(
    mut cmds: MessageReader<GameCommand>,
    mut shown: ResMut<MapShown>,
    map: Option<Res<ExploredMap>>,
    image: Option<Res<MapImage>>,
    world: Res<StaticWorld>,
    state: Res<PlayerState>,
    mut images: ResMut<Assets<Image>>,
    mut overlay: Query<&mut Node, (With<MapOverlay>, Without<PlayerMark>)>,
    mut mark: Query<&mut Node, (With<PlayerMark>, Without<MapOverlay>)>,
    mut painted: Local<ExploredMap>,
    mut painted_walls: Local<Vec<Aabb>>,
) {
    let toggled = cmds
        .read()
        .filter(|c| **c == GameCommand::ToggleMap)
        .count()
        % 2
        == 1;
    if toggled {
        shown.0 = !shown.0;
    }
    let (Some(map), Some(image)) = (map, image) else {
        return;
    };
    let display = if shown.0 {
        Display::Flex
    } else {
        Display::None
    };
    for mut n in &mut overlay {
        if n.display != display {
            n.display = display;
        }
    }
    if !shown.0 {
        return;
    }
    let repaint = toggled || map.is_changed() || image.is_changed();
    if repaint || world.is_changed() {
        let walls = map_walls(&world.collision.boxes);
        let walls_changed = walls != *painted_walls;
        if (repaint || walls_changed)
            && let Some(mut img) = images.get_mut(&image.0)
        {
            // A moved door can change already explored pixels. With the
            // same walls, only the cells explored or forgotten are painted.
            let data = img.data.get_or_insert_default();
            let whole = map.width * map.height * PIXELS_PER_CELL * PIXELS_PER_CELL * 4;
            if toggled || image.is_changed() || walls_changed || data.len() != whole {
                *data = map_pixels(&map, &walls);
            } else {
                repaint_changes(data, &painted, &map, &walls);
            }
            painted.clone_from(&map);
            *painted_walls = walls;
        }
    }
    let f = map.fraction_of(state.position());
    for mut n in &mut mark {
        n.left = percent(f.x * 100.0);
        n.top = percent(f.y * 100.0);
    }
}

/// The map.
#[derive(Debug, Default)]
pub struct MapPlugin;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MapShown>()
            .init_resource::<ExploredMap>()
            .add_systems(
                crate::level::LevelBuild,
                setup_map.after(crate::level::SpawnLevel),
            )
            .add_systems(FixedUpdate, explore.after(crate::player::simulate_player))
            .add_systems(Update, show_map);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{command, game_app, place, run};

    fn area() -> Aabb {
        Aabb {
            min: Vec3::new(-4.0, 0.0, -2.0),
            max: Vec3::new(4.0, 3.0, 2.0),
        }
    }

    #[test]
    fn revealing_marks_cells_near_the_player_once() {
        let mut m = ExploredMap::new(area());
        assert_eq!((m.width(), m.height()), (8, 4));
        assert_eq!(m.count(), 0);
        assert!(m.reveal(Vec3::new(-3.5, 0.0, -1.5), 0.6));
        assert_eq!(m.count(), 1);
        assert!(m.is_seen(0, 0));
        assert!(!m.is_seen(1, 0));
        assert!(!m.is_seen(99, 0));
        assert!(!m.reveal(Vec3::new(-3.5, 0.0, -1.5), 0.6), "nothing new");
        assert!(m.reveal(Vec3::ZERO, 1.0));
        assert_eq!(m.count(), 5);
        assert_eq!(m.center_of(0, 0), Vec2::new(-3.5, -1.5));
        assert_eq!(m.fraction_of(Vec3::new(0.0, 0.0, 0.0)), Vec2::new(0.5, 0.5));
        assert_eq!(
            m.fraction_of(Vec3::new(9.0, 0.0, -9.0)),
            Vec2::new(1.0, 0.0)
        );
    }

    #[test]
    fn cells_past_the_last_row_or_column_are_never_seen() {
        let mut m = ExploredMap::new(area());
        assert!(m.reveal(Vec3::ZERO, 100.0));
        assert_eq!(m.count(), 32);
        assert!(m.is_seen(7, 3));
        assert!(!m.is_seen(0, 4));
        assert!(!m.is_seen(8, 0));
    }

    #[test]
    fn explored_cells_survive_encoding() {
        let mut m = ExploredMap::new(area());
        m.reveal(Vec3::new(1.0, 0.0, 0.5), 1.2);
        let text = m.encode();
        assert_eq!(text.len(), 8);
        let mut back = ExploredMap::new(area());
        back.decode(&text).unwrap();
        assert_eq!(back, m);
        assert_eq!(back.decode("123"), Err(MapDecodeError::Length));
        assert_eq!(back.decode("zzzzzzzz"), Err(MapDecodeError::Digit));
        assert_eq!(back.decode("ääääääää"), Err(MapDecodeError::Digit));
        assert_eq!(back, m, "unchanged after errors");
        let tiny = ExploredMap::new(Aabb {
            min: Vec3::ZERO,
            max: Vec3::ZERO,
        });
        assert_eq!((tiny.width(), tiny.height()), (1, 1));
    }

    #[test]
    fn explored_cells_beyond_the_map_are_refused() {
        // Five cells take two digits; the second has three spare bits.
        let mut m = ExploredMap::new(Aabb {
            min: Vec3::ZERO,
            max: Vec3::new(5.0, 3.0, 1.0),
        });
        assert_eq!((m.width(), m.height()), (5, 1));
        assert_eq!(m.decode("91"), Ok(()));
        assert_eq!(m.count(), 3);
        for text in ["0f", "02", "08"] {
            assert_eq!(m.decode(text), Err(MapDecodeError::Padding), "{text}");
        }
        assert_eq!(m.encode(), "91", "unchanged after errors");
    }

    #[test]
    fn walls_are_inked_only_where_explored() {
        let mut m = ExploredMap::new(area());
        let walls = map_walls(&[
            Aabb {
                min: Vec3::new(-4.0, 0.0, -2.0),
                max: Vec3::new(-3.0, 3.0, 2.0),
            },
            Aabb {
                min: Vec3::new(-9.0, -1.0, -9.0),
                max: Vec3::new(9.0, 0.0, 9.0),
            },
        ]);
        assert_eq!(walls.len(), 1, "the ground slab is not a wall");
        let row_len = m.width() * PIXELS_PER_CELL;
        let px = |pixels: &[u8], x: usize, y: usize| {
            let i = (y * row_len + x) * 4;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        };
        let blank = map_pixels(&m, &walls);
        assert_eq!(blank.len(), 8 * 4 * 64 * 4);
        assert_ne!(px(&blank, 2, 2), INK);
        m.reveal(Vec3::new(-3.5, 0.0, -1.5), 0.6);
        let seen = map_pixels(&m, &walls);
        assert_eq!(px(&seen, 2, 2), INK);
        assert_ne!(px(&seen, 2, 12), INK, "the next row is still unexplored");
        assert_ne!(px(&seen, 12, 2), INK, "open ground stays paper");
    }

    #[test]
    fn explored_ground_is_clean_paper_and_the_rest_is_smudged() {
        let mut m = ExploredMap::new(area());
        let row_len = m.width() * PIXELS_PER_CELL;
        let (col, row) = (5, 2);
        let (x, y) = (col * PIXELS_PER_CELL + 3, row * PIXELS_PER_CELL + 3);
        let px = |pixels: &[u8]| {
            let i = (y * row_len + x) * 4;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };
        let before = px(&map_pixels(&m, &[]));
        let c = m.center_of(col, row);
        assert!(m.reveal(Vec3::new(c.x, 0.0, c.y), 0.6));
        let after = px(&map_pixels(&m, &[]));
        for ch in 0..3 {
            assert!(after[ch] >= before[ch] + 30, "{before:?} -> {after:?}");
        }
        assert_eq!((before[3], after[3]), (255, 255));
    }

    #[test]
    fn the_map_opens_and_follows_the_player() {
        let mut app = game_app();
        place(
            &mut app,
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, -5.0),
        );
        run(&mut app, 2);
        let m = app.world().resource::<ExploredMap>().clone();
        assert!(m.count() > 50 && m.count() < 80, "{}", m.count());
        command(&mut app, GameCommand::ToggleMap);
        run(&mut app, 1);
        assert!(app.world().resource::<MapShown>().0);
        let overlay = app
            .world_mut()
            .query_filtered::<&Node, With<MapOverlay>>()
            .single(app.world())
            .unwrap()
            .display;
        assert_eq!(overlay, Display::Flex);
        let mark = app
            .world_mut()
            .query_filtered::<&Node, With<PlayerMark>>()
            .single(app.world())
            .unwrap()
            .clone();
        assert_eq!(mark.left, percent(50.0));
        assert_eq!(mark.top, percent(50.0));
        let handle = app.world().resource::<MapImage>().0.clone();
        let data = app
            .world()
            .resource::<Assets<Image>>()
            .get(&handle)
            .unwrap()
            .data
            .clone()
            .unwrap();
        assert_eq!(
            data,
            map_pixels(
                &m,
                &map_walls(&app.world().resource::<StaticWorld>().collision.boxes)
            )
        );
        command(&mut app, GameCommand::ToggleMap);
        run(&mut app, 1);
        assert!(!app.world().resource::<MapShown>().0);
    }

    #[test]
    fn newly_explored_cells_are_painted_without_repainting_the_rest() {
        let mut app = game_app();
        place(
            &mut app,
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, -5.0),
        );
        command(&mut app, GameCommand::ToggleMap);
        run(&mut app, 2);
        let handle = app.world().resource::<MapImage>().0.clone();
        let image = |app: &App| {
            app.world()
                .resource::<Assets<Image>>()
                .get(&handle)
                .unwrap()
                .data
                .clone()
                .unwrap()
        };
        // Mark the first pixel, far from the player and never explored.
        let m = app.world().resource::<ExploredMap>().clone();
        assert!(!m.is_seen(0, 0));
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        images.get_mut(&handle).unwrap().data.as_mut().unwrap()[0] = 1;
        // Walk on: new cells are explored and painted while the map is open.
        place(
            &mut app,
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(4.0, 1.0, -5.0),
        );
        run(&mut app, 2);
        let m = app.world().resource::<ExploredMap>().clone();
        let walls = map_walls(&app.world().resource::<StaticWorld>().collision.boxes);
        let mut want = map_pixels(&m, &walls);
        let got = image(&app);
        assert_eq!(got[0], 1, "the untouched block was painted again");
        want[0] = 1;
        assert!(got == want, "the explored cells are painted");
        // Opening the map again paints it whole.
        command(&mut app, GameCommand::ToggleMap);
        run(&mut app, 1);
        command(&mut app, GameCommand::ToggleMap);
        run(&mut app, 1);
        assert!(image(&app) == map_pixels(&m, &walls));
        // So does an image without pixels when something new is explored.
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        images.get_mut(&handle).unwrap().data = None;
        place(
            &mut app,
            Vec3::new(-4.0, 0.0, 0.0),
            Vec3::new(-4.0, 1.0, -5.0),
        );
        run(&mut app, 2);
        let m = app.world().resource::<ExploredMap>().clone();
        assert!(image(&app) == map_pixels(&m, &walls));
    }

    fn overlay_display(app: &mut App) -> Display {
        app.world_mut()
            .query_filtered::<&Node, With<MapOverlay>>()
            .single(app.world())
            .unwrap()
            .display
    }

    fn map_data(app: &App) -> Option<Vec<u8>> {
        let handle = &app.world().resource::<MapImage>().0;
        app.world()
            .resource::<Assets<Image>>()
            .get(handle)
            .and_then(|i| i.data.clone())
    }

    #[test]
    fn without_an_explored_map_nothing_is_explored_or_shown() {
        let mut app = game_app();
        app.world_mut().remove_resource::<ExploredMap>();
        place(&mut app, Vec3::ZERO, Vec3::new(0.0, 1.0, -5.0));
        command(&mut app, GameCommand::ToggleMap);
        run(&mut app, 2);
        assert!(!app.world().contains_resource::<ExploredMap>());
        // The key is taken, but there is no map to open.
        assert!(app.world().resource::<MapShown>().0);
        assert_eq!(overlay_display(&mut app), Display::None);
    }

    #[test]
    fn a_map_whose_picture_is_gone_still_opens_and_marks_the_player() {
        let mut app = game_app();
        let handle = app.world().resource::<MapImage>().0.clone();
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .remove(&handle);
        place(&mut app, Vec3::ZERO, Vec3::new(0.0, 1.0, -5.0));
        command(&mut app, GameCommand::ToggleMap);
        run(&mut app, 2);
        assert_eq!(overlay_display(&mut app), Display::Flex);
        assert_eq!(map_data(&app), None);
        let mark = app
            .world_mut()
            .query_filtered::<&Node, With<PlayerMark>>()
            .single(app.world())
            .unwrap()
            .clone();
        assert_eq!((mark.left, mark.top), (percent(50.0), percent(50.0)));
    }

    #[test]
    fn a_new_map_picture_is_painted_whole() {
        let mut app = game_app();
        place(&mut app, Vec3::ZERO, Vec3::new(0.0, 1.0, -5.0));
        command(&mut app, GameCommand::ToggleMap);
        run(&mut app, 2);
        let handle = app.world().resource::<MapImage>().0.clone();
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        images.get_mut(&handle).unwrap().data.as_mut().unwrap()[0] = 1;
        // The same cells and walls, but the picture is new (a load, say).
        app.world_mut().resource_mut::<MapImage>().set_changed();
        run(&mut app, 1);
        let m = app.world().resource::<ExploredMap>().clone();
        let walls = map_walls(&app.world().resource::<StaticWorld>().collision.boxes);
        let want = map_pixels(&m, &walls);
        let got = map_data(&app).unwrap();
        assert!(got == want, "the new picture was painted whole");
    }

    #[test]
    fn a_load_that_forgets_cells_paints_them_unexplored_again() {
        let mut before = ExploredMap::new(area());
        before.reveal(Vec3::ZERO, 1.0);
        let mut out = map_pixels(&before, &[]);
        let after = ExploredMap::new(area());
        repaint_changes(&mut out, &before, &after, &[]);
        assert!(out == map_pixels(&after, &[]));
    }

    #[test]
    fn exploring_after_a_door_moves_refreshes_its_outline() {
        use crate::interact::Door;
        let mut app = game_app();
        let (door, hinge) = app
            .world_mut()
            .query::<(Entity, &Door)>()
            .iter(app.world())
            .map(|(door, data)| (door, data.spec.hinge))
            .next()
            .unwrap();
        place(&mut app, hinge + Vec3::X, hinge + Vec3::NEG_Z);
        command(&mut app, GameCommand::ToggleMap);
        run(&mut app, 2);
        let wanted = |app: &App| {
            let world = app.world();
            let walls = map_walls(&world.resource::<StaticWorld>().collision.boxes);
            map_pixels(world.resource::<ExploredMap>(), &walls)
        };
        let assert_outline = |app: &App| {
            let world = app.world();
            let handle = &world.resource::<MapImage>().0;
            let shown = world
                .resource::<Assets<Image>>()
                .get(handle)
                .unwrap()
                .data
                .as_deref();
            assert!(
                shown == Some(wanted(app).as_slice()),
                "the open map kept the old door outline"
            );
        };
        let closed = wanted(&app);
        app.world_mut().get_mut::<Door>(door).unwrap().open = true;
        run(&mut app, 4);
        assert!(closed != wanted(&app), "the explored outline changes");
        assert_outline(&app);
        assert!(
            app.world_mut()
                .resource_mut::<ExploredMap>()
                .reveal(-hinge, MAP_CELL)
        );
        run(&mut app, 2);
        assert_outline(&app);
    }

    /// The map's columns and rows, and the drawn picture's size inside its
    /// frame's border.
    fn drawn_map(app: &mut App) -> (Vec2, Vec2) {
        let m = app.world().resource::<ExploredMap>().clone();
        let handle = app.world().resource::<MapImage>().0.clone();
        let frames: Vec<Node> = app
            .world_mut()
            .query::<(&Node, &ImageNode)>()
            .iter(app.world())
            .filter(|(_, i)| i.image == handle)
            .map(|(n, _)| n.clone())
            .collect();
        assert_eq!(frames.len(), 1);
        // A size not in pixels reads as NaN and fails the checks.
        let px = |v: Val| if let Val::Px(p) = v { p } else { f32::NAN };
        let (w, h, b) = (
            px(frames[0].width),
            px(frames[0].height),
            px(frames[0].border.left),
        );
        let cells = Vec2::new(m.width() as f32, m.height() as f32);
        (cells, Vec2::new(w, h) - 2.0 * b)
    }

    #[test]
    fn the_map_picture_fills_the_area_in_one_direction() {
        assert_eq!(map_picture_size(8, 4), Vec2::new(640.0, 320.0));
        assert_eq!(map_picture_size(4, 3), Vec2::new(640.0, 480.0));
        assert_eq!(map_picture_size(40, 40), Vec2::new(480.0, 480.0));
        assert_eq!(map_picture_size(30, 60), Vec2::new(240.0, 480.0));
    }

    #[test]
    fn the_map_frame_has_the_shape_of_the_map() {
        use rr_core::campaign::MissionId;
        let mut app = game_app();
        for mission in [
            MissionId::Mansion,
            MissionId::Warehouse,
            MissionId::Tutorial,
        ] {
            crate::flow::start_mission(app.world_mut(), mission);
            run(&mut app, 1);
            let (cells, drawn) = drawn_map(&mut app);
            // The picture fills the frame: the player's mark, placed in
            // percent of the frame, sits on the drawn map.
            let (want, got) = (cells.x / cells.y, drawn.x / drawn.y);
            assert!((want - got).abs() < 1e-4, "{mission:?}: {cells} in {drawn}");
            assert!(drawn.x <= 640.0 && drawn.y <= 480.0, "{drawn}");
            let fills = (drawn - MAP_AREA).abs().min_element();
            assert!(fills < 1e-3, "{drawn}");
        }
    }

    /// The map painter of 0.5.1: every pixel of the image, each tested
    /// against every wall. Kept as the reference for the picture and the
    /// time.
    fn whole_map_painter_of_0_5_1(map: &ExploredMap, walls: &[Aabb]) -> Vec<u8> {
        let w = map.width * PIXELS_PER_CELL;
        let h = map.height * PIXELS_PER_CELL;
        let mut out = Vec::with_capacity(w * h * 4);
        let px = MAP_CELL / PIXELS_PER_CELL as f32;
        for y in 0..h {
            for x in 0..w {
                let world = map.origin + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * px;
                let grain = value_noise(x as f32 * 0.21, y as f32 * 0.21, 4096, 7);
                let (col, row) = (x / PIXELS_PER_CELL, y / PIXELS_PER_CELL);
                let seen = map.is_seen(col, row);
                let shade = if seen { 1.0 } else { UNEXPLORED_SHADE };
                let mut rgb = PAPER.map(|c| (f32::from(c) * (0.92 + 0.1 * grain) * shade) as u8);
                let solid = walls.iter().any(|b| {
                    world.x >= b.min.x
                        && world.x <= b.max.x
                        && world.y >= b.min.z
                        && world.y <= b.max.z
                });
                if seen && solid {
                    rgb = INK;
                }
                out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
        out
    }

    /// Mean real time of `rounds` runs of `paint`.
    fn mean_time(rounds: u32, mut paint: impl FnMut()) -> std::time::Duration {
        let start = std::time::Instant::now();
        for _ in 0..rounds {
            paint();
        }
        start.elapsed() / rounds
    }

    #[test]
    fn walking_on_with_the_map_open_paints_the_new_cells_only() {
        use crate::player::PlayerState;
        use rr_core::campaign::MissionId;
        let mut app = game_app();
        for mission in MissionId::ALL {
            crate::flow::start_mission(app.world_mut(), mission);
            run(&mut app, 2);
            let before = app.world().resource::<ExploredMap>().clone();
            let walls = map_walls(&app.world().resource::<StaticWorld>().collision.boxes);
            // One metre on: a thin crescent of cells comes into view.
            let feet = app.world().resource::<PlayerState>().position();
            let mut after = before.clone();
            assert!(after.reveal(feet + Vec3::X, REVEAL_RADIUS), "{mission:?}");
            let new = after.count() - before.count();
            let whole = after.width() * after.height();
            let mut image = map_pixels(&before, &walls);
            assert_eq!(repaint_changes(&mut image, &before, &after, &walls), new);
            // The same picture as a whole repaint, and as 0.5.1 painted it.
            let want = whole_map_painter_of_0_5_1(&after, &walls);
            assert!(image == want, "{mission:?}: the repaint differs");
            assert!(
                map_pixels(&after, &walls) == want,
                "{mission:?}: the paint differs"
            );
            let old = mean_time(3, || {
                std::hint::black_box(whole_map_painter_of_0_5_1(&after, &walls));
            });
            let full = mean_time(3, || {
                std::hint::black_box(map_pixels(&after, &walls));
            });
            let repaint = mean_time(3, || {
                std::hint::black_box(repaint_changes(&mut image, &before, &after, &walls));
            });
            eprintln!(
                "C13 {mission:?}: {whole} cells, {new} new; per explored step 0.5.1 \
                 painted {whole} cells in {old:?}, now {new} cells in {repaint:?}; \
                 opening the map paints {whole} cells in {full:?} (was {old:?})"
            );
        }
    }
}
