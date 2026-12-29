// SPDX-License-Identifier: GPL-3.0-or-later
//! First-person models of the bow, blackjack and sword, and arrow meshes.
//!
//! Each weapon is one model whose origin is the hand ([`shapes`]); its
//! root hangs under the player camera and is posed as a whole ([`pose`]),
//! so a blow swings blade, guard and grip together. Blows follow keyframes
//! ([`swing`]) on the clock of the blow in hand ([`blow`]); a sword cut
//! leaves a short fading trail behind the point and kicks the view a
//! little. The bow's limbs bend with the draw and ring after the shot; the
//! string is two thin bars from the bent limb tips to the nock, so it
//! follows the draw. The bow sways more as fatigue sets in and trembles
//! when held too long. A nocked fire arrow glows ([`fire`]).
//!
//! Everything in hand lives on its own render layer and is drawn by the
//! viewmodel camera ([`camera`]) with a fill lamp that follows the light
//! on the player. For screenshots, [`ViewModelPin`] puts a weapon in hand
//! and holds it in one pose for the whole run (`--equip`, `--pose`).

pub mod block;
pub mod blow;
pub mod camera;
pub mod fire;
pub mod glove;
pub mod hands;
pub mod pose;
pub mod shapes;
pub mod skin;
pub mod step;
pub mod swing;

pub use camera::{
    EXPOSURE_EV100, VIEWMODEL_LAYER, ViewModelCamera, fill_light, viewmodel_camera,
    viewmodel_layers,
};
pub use pose::{
    BLACKJACK_REST, BOW_REST, DRAW_LENGTH, HeldView, SWORD_REST, bar_between, fill_lumens,
    held_pose, limb_ring, nock, nocked_arrow, nocked_vanes, string_nock, sway_offset,
};
pub use shapes::{LIMB_TIP, bent_tip, tip};

use self::blow::{Blow, COSH_RAISE, SLASH_WIND_UP, Shown, Stroke};
use self::swing::TrailEdge;
use crate::cli::{LaunchOptions, Pose};
use crate::equipment::Hands;
use crate::graphics::{FineDetail, GraphicsQuality, PlainDetail, detail_visibility};
use crate::interact::PlayerInventory;
use crate::level::mesh::{MeshData, to_mesh};
use crate::level::with_tangents;
use crate::models::Model;
use crate::player::{PlayerCamera, follow_camera};
use crate::stealth::PlayerExposure;
use crate::textures::{GameMaterials, Mat};
use crate::vitals::PlayerBlock;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use rr_core::inventory::{ArrowKind, Equip, Inventory};

/// Radius of the bow string: a cord 2.5 mm thick.
pub const STRING_RADIUS: f32 = 0.00125;
/// Radius of the serving, the wrapping round the string where the fingers
/// draw and the arrow is nocked.
pub const SERVING_RADIUS: f32 = 0.0016;
/// Share of each string half, from the nock, that the serving covers.
pub const SERVING_SHARE: f32 = 0.07;
/// The limbs are rebuilt when their bend changes by more than this.
pub const BEND_STEP: f32 = 0.002;
/// Colour of the sword trail (its opacity comes from each edge): a dull
/// steel no lighter than the blade's silver, lit by the same lights.
pub const TRAIL_COLOR: Color = Color::srgb(0.62, 0.64, 0.66);

/// One held weapon model: the root that carries the pose.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewModel(pub Equip);

/// One half of the bow string.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BowString {
    /// The upper half (else the lower).
    pub upper: bool,
}

/// The bending limbs of the bow, with the bend their mesh was built for.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct BowLimbs {
    /// Bend of the current mesh.
    pub bend: f32,
}

/// The horn nock on one limb tip, where the string is tied.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BowHorn {
    /// On the upper limb (else the lower).
    pub upper: bool,
}

/// The nocked arrow on the bow.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct NockedArrow;

/// The glow on the nocked arrow, shown for fire arrows only.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct NockedFire;

/// The fading ribbon behind the sword's point during a cut.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwordTrail;

/// A piece of a gloved hand.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glove;

/// The right hand on the bow string, which follows the nock.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawHand;

/// One bar of a sleeved arm: the weapon it shows with, which of its arms
/// (0 holds the weapon, 1 draws the bow) and which bar (0 the forearm, 1
/// the upper arm).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmBar {
    /// The weapon in hand.
    pub equip: Equip,
    /// Which arm.
    pub arm: usize,
    /// Which bar of it.
    pub bar: usize,
}

/// The fletching of the nocked arrow, with the material of every arrow
/// kind (by [`ArrowKind::index`]) so it shows the kind that will fly.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct NockedVanes(pub Vec<Handle<StandardMaterial>>);

/// The holder of the bracer on the bow arm: posed with the forearm but
/// never stretched with its sleeve (see [`hands::bracer_pose`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bracer;

/// The fill lamp that lights what is in hand.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewModelLight;

/// Marks an arrow entity that still needs its mesh.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArrowLook;

/// How far the sword is up in the block, eased in and out
/// ([`block::block_lift`]). Not saved: after a load a raised block rises
/// again.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct BlockLift(pub f32);

/// Weapon and pose fixed from the command line for screenshot runs.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewModelPin {
    /// Put this weapon in hand once at the start.
    pub equip: Option<Equip>,
    /// Hold this pose for the whole run.
    pub pose: Option<Pose>,
    /// The weapon has been handed over.
    pub granted: bool,
}

impl ViewModelPin {
    /// The pin asked for on the command line.
    pub fn from_options(options: &LaunchOptions) -> Self {
        Self {
            equip: options.equip,
            pose: options.pose,
            granted: false,
        }
    }

    /// The blow to show: none at rest, the end of the wind-up, the moment
    /// of contact of a cut, thrust or cosh, else `actual`. The sword winds
    /// up and cuts from the right; any other weapon coshes.
    pub fn blow(&self, actual: Option<Blow>) -> Option<Blow> {
        let Some(pose) = self.pose else {
            return actual;
        };
        let cut = if self.equip == Some(Equip::Sword) {
            Stroke::Slash { from_right: true }
        } else {
            Stroke::Cosh
        };
        let at = |stroke: Stroke, t: f32| Some(Blow::at(stroke, t));
        match pose {
            Pose::Rest | Pose::HalfDraw | Pose::Draw => None,
            Pose::Windup if cut == Stroke::Cosh => at(cut, COSH_RAISE),
            Pose::Windup => at(cut, SLASH_WIND_UP),
            Pose::Swing => at(cut, cut.contact()),
            Pose::Thrust => {
                let thrust = Stroke::Thrust { from_right: true };
                at(thrust, thrust.contact())
            }
            Pose::Cut {
                from_right,
                at: moment,
            } => {
                let cut = Stroke::Slash { from_right };
                at(cut, cut.fast_start() + cut.fast_length() * moment.phase())
            }
        }
    }

    /// The draw power to show: slack, half or fully drawn, else `actual`.
    pub fn power(&self, actual: f32) -> f32 {
        match self.pose {
            None => actual,
            Some(Pose::HalfDraw) => 0.5,
            Some(Pose::Draw) => 1.0,
            Some(Pose::Rest | Pose::Windup | Pose::Swing | Pose::Thrust | Pose::Cut { .. }) => 0.0,
        }
    }

    /// `still` while a pose is pinned (a screenshot shows no tremble or
    /// ringing), else `actual`.
    pub fn steady(&self, actual: f32, still: f32) -> f32 {
        if self.pose.is_some() { still } else { actual }
    }

    /// What the hands are doing, as drawn at `secs`: the blow as
    /// [`Hands::shown`] draws it, eased in from the last one unless a pose
    /// is pinned.
    pub fn view(&self, hands: &Hands, secs: f32) -> HeldView {
        HeldView {
            blow: self.blow(hands.shown.blow),
            from: hands.shown.from.filter(|_| self.pose.is_none()),
            secs,
            sway: hands.bow.sway(),
            power: self.power(hands.bow.draw_power()),
            shake: self.steady(pose::shake(hands.bow.fatigue()), 0.0),
            since_release: self.steady(hands.since_release, -1.0),
            block: block::BlockView::default(),
        }
    }

    /// The block as drawn: the saved `block` with the sword lifted
    /// `lift` far, or none while a pose is pinned.
    pub fn block(&self, lift: BlockLift, block: &PlayerBlock) -> block::BlockView {
        match self.pose {
            None => block::BlockView::from_block(&block.0, lift.0),
            Some(_) => block::BlockView::default(),
        }
    }
}

/// How far the limbs bend: with the draw, plus the ring after a shot.
pub fn bow_bend(view: &HeldView) -> f32 {
    view.power + limb_ring(view.since_release)
}

/// One half of the string as a bar of unit length along +Y, from its limb
/// tip at -0.5 to the nock at 0.5: the thin cord, and the thicker serving
/// along the last [`SERVING_SHARE`].
pub fn string_half_mesh() -> MeshData {
    let start = 0.5 - SERVING_SHARE;
    let path = [-0.5, start - 0.01, start, 0.5].map(|y| Vec3::Y * y);
    let served = SERVING_SHARE / (1.0 + 1e-3);
    crate::models::geom::tube(
        &path,
        move |t| {
            if t >= 1.0 - served {
                SERVING_RADIUS
            } else {
                STRING_RADIUS
            }
        },
        8,
        true,
    )
}

/// One half of the string (the upper or the lower), from its bent limb tip
/// to the nock.
pub fn string_half(upper: bool, view: &HeldView) -> Transform {
    bar_between(
        bent_tip(upper, bow_bend(view)),
        string_nock(view.power, limb_ring(view.since_release)),
    )
}

/// The small turn of the view while a drawn blow lands: none without
/// one. It stands with the drawing in a hit stop, and a blow started while
/// the last one still comes back eases it out.
pub fn kick_rotation(shown: &Shown) -> Quat {
    let at = |b: Option<&Blow>| b.map_or(Vec2::ZERO, |b| swing::kick(b.stroke, b.t));
    let now = at(shown.blow.as_ref());
    let k = shown.from.map_or(now, |(old, age)| {
        at(Some(&old)).lerp(now, swing::ease(age, blow::BLEND))
    });
    Quat::from_euler(EulerRot::YXZ, k.y, k.x, 0.0)
}

/// The sword trail as a ribbon: one quad between each pair of edges, from
/// the point to a point down the blade. The vertex colours carry the
/// opacity: each edge's alpha at the point and none at the hilt side, and
/// the GPU blends them smoothly across each quad. Fewer than two edges
/// give an empty mesh.
pub fn trail_mesh(edges: &[TrailEdge]) -> Mesh {
    let colour = TRAIL_COLOR.to_linear();
    let mut positions = Vec::with_capacity(edges.len() * 2);
    let mut colours = Vec::with_capacity(edges.len() * 2);
    for e in edges {
        positions.push(e.tip.to_array());
        positions.push(e.root.to_array());
        colours.push(colour.with_alpha(e.alpha).to_f32_array());
        colours.push(colour.with_alpha(0.0).to_f32_array());
    }
    let quads = u32::try_from(edges.len().saturating_sub(1)).unwrap_or(0);
    let indices: Vec<u32> = (0..quads)
        .flat_map(|k| {
            let a = 2 * k;
            [a, a + 1, a + 2, a + 1, a + 3, a + 2]
        })
        .collect();
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(indices))
}

/// The see-through material of the sword trail. It is lit by the fill
/// lamp, the night ambient and the exposure like the blade, matt and
/// without a highlight, so it darkens with the blade at night. It is
/// added to the picture (`AlphaMode::Add`: the lit colour times its alpha
/// on top of what is behind), so it can only brighten, never lay a grey
/// shadow over a lit wall. Both faces are drawn, but the normal is not
/// turned for the back face (`double_sided` off): the ribbon's normal
/// always faces the eye, whichever way the cut goes.
pub fn trail_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        metallic: 0.0,
        reflectance: 0.0,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        double_sided: false,
        fog_enabled: false,
        ..default()
    }
}

/// Puts `equip` in hand, carrying it first if need be. The bow also gets
/// one arrow of the selected kind if that quiver slot is empty, so there
/// is something to nock.
pub fn grant(inv: &mut Inventory, equip: Equip) {
    match equip {
        Equip::Bow => inv.bow = true,
        Equip::Blackjack => inv.blackjack = true,
        Equip::Sword => inv.sword = true,
    }
    if equip == Equip::Bow && inv.arrows[inv.arrow_kind.index()] == 0 {
        inv.add_arrows(inv.arrow_kind, 1);
    }
    inv.selected = Some(equip);
}

/// Colour of an arrow's fletching by kind.
pub fn fletching(kind: ArrowKind) -> Color {
    match kind {
        ArrowKind::Broadhead => Color::srgb(0.55, 0.52, 0.46),
        ArrowKind::Water => Color::srgb(0.3, 0.42, 0.55),
        ArrowKind::Fire => Color::srgb(0.6, 0.32, 0.18),
        ArrowKind::Blunt => Color::srgb(0.42, 0.33, 0.24),
        ArrowKind::Poison => Color::srgb(0.36, 0.45, 0.3),
    }
}

/// Engine meshes of a model with the palette material of each piece.
pub fn model_parts(
    model: &Model,
    palette: &GameMaterials,
    meshes: &mut Assets<Mesh>,
) -> Vec<(Handle<Mesh>, Handle<StandardMaterial>)> {
    model
        .pieces
        .iter()
        .map(|(mat, data)| (meshes.add(to_mesh(data.clone())), palette.get(*mat)))
        .collect()
}

/// Shared arrow meshes and fletching materials.
#[derive(Debug, Clone, PartialEq)]
pub struct ArrowParts {
    /// Shaft, head and nock with their materials.
    pub body: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// The three vanes.
    pub vanes: Handle<Mesh>,
    /// Fletching material of every kind, by [`ArrowKind::index`].
    pub fletch: Vec<Handle<StandardMaterial>>,
}

/// Arrow meshes and materials, built once on first use and shared by the
/// nocked arrow and every arrow in flight.
#[derive(Resource, Debug, Clone, Default)]
pub struct ArrowAssets {
    parts: Option<ArrowParts>,
}

impl ArrowAssets {
    /// The shared parts, building them the first time.
    pub fn parts(
        &mut self,
        palette: &GameMaterials,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> ArrowParts {
        self.parts
            .get_or_insert_with(|| ArrowParts {
                body: model_parts(&shapes::arrow_body(), palette, meshes),
                vanes: meshes.add(to_mesh(shapes::arrow_vanes())),
                fletch: ArrowKind::ALL
                    .iter()
                    .map(|kind| {
                        materials.add(StandardMaterial {
                            base_color: fletching(*kind),
                            perceptual_roughness: 0.9,
                            ..default()
                        })
                    })
                    .collect(),
            })
            .clone()
    }
}

/// One mesh part of something in hand: on the viewmodel layer, casting no
/// shadow.
fn held_part(
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    transform: Transform,
    parent: Entity,
) -> impl Bundle {
    (
        Mesh3d(mesh),
        MeshMaterial3d(material),
        transform,
        viewmodel_layers(),
        NotShadowCaster,
        ChildOf(parent),
    )
}

/// Builds the weapon models, the sword trail and the fill lamp under a
/// new player camera.
#[allow(clippy::too_many_lines)] // One bow of many parts, built in order.
pub fn spawn_viewmodels(
    mut commands: Commands,
    cameras: Query<Entity, Added<PlayerCamera>>,
    (palette, quality): (Option<Res<GameMaterials>>, Option<Res<GraphicsQuality>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut arrows: ResMut<ArrowAssets>,
    mut fire: ResMut<fire::FireAssets>,
) {
    let Some(palette) = palette else {
        return;
    };
    let rest = HeldView::default();
    for camera in &cameras {
        let mut roots = Vec::new();
        for (equip, model) in [
            (Equip::Bow, shapes::bow_grip()),
            (Equip::Blackjack, shapes::blackjack()),
            (Equip::Sword, shapes::sword()),
        ] {
            let root = commands
                .spawn((
                    ViewModel(equip),
                    held_pose(equip, &rest),
                    Visibility::Hidden,
                    ChildOf(camera),
                ))
                .id();
            for (mesh, material) in model_parts(&model, &palette, &mut meshes) {
                commands.spawn(held_part(mesh, material, Transform::IDENTITY, root));
            }
            roots.push(root);
        }
        let bow = roots[0];
        commands.spawn((
            held_part(
                meshes.add(to_mesh(shapes::bow_limbs(0.0))),
                palette.get(Mat::Oak),
                Transform::IDENTITY,
                bow,
            ),
            BowLimbs { bend: 0.0 },
            NoFrustumCulling,
        ));
        let horn = meshes.add(with_tangents(to_mesh(shapes::horn())));
        let bar = meshes.add(to_mesh(string_half_mesh()));
        for upper in [true, false] {
            commands.spawn((
                held_part(
                    horn.clone(),
                    palette.get(Mat::OakDark),
                    Transform::from_translation(tip(upper)),
                    bow,
                ),
                BowHorn { upper },
            ));
            commands.spawn((
                held_part(
                    bar.clone(),
                    palette.get(Mat::Linen),
                    bar_between(tip(upper), nock(0.0)),
                    bow,
                ),
                BowString { upper },
            ));
        }
        let parts = arrows.parts(&palette, &mut meshes, &mut materials);
        let nocked = commands
            .spawn((
                NockedArrow,
                nocked_arrow(0.0),
                Visibility::Hidden,
                ChildOf(bow),
            ))
            .id();
        for (mesh, material) in parts.body {
            commands.spawn(held_part(mesh, material, Transform::IDENTITY, nocked));
        }
        commands.spawn((
            held_part(parts.vanes, parts.fletch[0].clone(), nocked_vanes(), nocked),
            NockedVanes(parts.fletch),
        ));
        let glow = fire.parts(&mut meshes, &mut materials);
        let lit = fire::spawn_fire(
            &mut commands,
            &glow,
            nocked,
            &viewmodel_layers(),
            fire::nocked_light_layers(),
        );
        commands
            .entity(lit)
            .insert((NockedFire, Visibility::Hidden));
        let cut = Stroke::Slash { from_right: true };
        commands.spawn((
            held_part(
                meshes.add(trail_mesh(&swing::trail(cut, cut.contact()))),
                materials.add(trail_material()),
                Transform::IDENTITY,
                camera,
            ),
            SwordTrail,
            NoFrustumCulling,
            Visibility::Hidden,
        ));
        commands.spawn((fill_light(), ChildOf(camera)));
        let held = [
            (Equip::Bow, roots[0]),
            (Equip::Blackjack, roots[1]),
            (Equip::Sword, roots[2]),
        ];
        spawn_hands(
            &mut commands,
            &palette,
            (&mut meshes, &mut materials),
            camera,
            (&held, quality.as_deref().copied().unwrap_or_default()),
        );
    }
}

/// The two materials of a glove, its leather and its stitches, and the
/// preset the gloves are spawned at.
struct GloveLook {
    leather: Handle<StandardMaterial>,
    cord: Handle<StandardMaterial>,
    quality: GraphicsQuality,
}

/// Spawns a glove's pieces under `parent`: the fine leather and its
/// stitches, which the low preset hides, and the plain leather, which
/// only the low preset shows. Each piece starts with the visibility of the
/// preset in use, so the two skins never show together, not even before
/// [`crate::graphics::apply_fine_detail`] has seen them.
fn spawn_glove(
    commands: &mut Commands,
    hand: &glove::Hand,
    look: &GloveLook,
    meshes: &mut Assets<Mesh>,
    parent: Entity,
) {
    let fine = [
        (glove::leather_mesh(&hand.fine), &look.leather),
        (to_mesh(hand.stitches.clone()), &look.cord),
    ];
    for (mesh, material) in fine {
        commands.spawn((
            held_part(
                meshes.add(mesh),
                material.clone(),
                Transform::IDENTITY,
                parent,
            ),
            Glove,
            FineDetail,
            detail_visibility(look.quality, false),
        ));
    }
    commands.spawn((
        held_part(
            meshes.add(glove::leather_mesh(&hand.plain)),
            look.leather.clone(),
            Transform::IDENTITY,
            parent,
        ),
        Glove,
        PlainDetail,
        detail_visibility(look.quality, true),
    ));
}

/// Builds a glove on every weapon's grip, the draw hand on the bow string
/// and the sleeved arms under the camera, hidden until posed.
fn spawn_hands(
    commands: &mut Commands,
    palette: &GameMaterials,
    (meshes, materials): (&mut Assets<Mesh>, &mut Assets<StandardMaterial>),
    camera: Entity,
    (roots, quality): (&[(Equip, Entity)], GraphicsQuality),
) {
    let scan = materials
        .get(&palette.get(Mat::Leather))
        .cloned()
        .unwrap_or_default();
    let look = GloveLook {
        leather: materials.add(glove::glove_material(&scan, glove::leather_mean(palette))),
        cord: palette.get(Mat::Cord),
        quality,
    };
    for (equip, root) in roots {
        spawn_glove(commands, glove::held_glove(*equip), &look, meshes, *root);
        if *equip == Equip::Bow {
            let draw = commands
                .spawn((
                    DrawHand,
                    hands::draw_hand(0.0),
                    Visibility::Inherited,
                    ChildOf(*root),
                ))
                .id();
            spawn_glove(commands, &glove::gloves().draw, &look, meshes, draw);
        }
    }
    let (fore, upper) = (hands::FOREARM_RADII, hands::UPPER_RADII);
    let bars = [
        meshes.add(to_mesh(hands::sleeve(fore.0, fore.1, 12))),
        meshes.add(to_mesh(hands::sleeve(upper.0, upper.1, 12))),
    ];
    let wool = palette.get(Mat::Wool);
    for (equip, count) in [(Equip::Bow, 2), (Equip::Blackjack, 1), (Equip::Sword, 1)] {
        for arm in 0..count {
            for (bar, mesh) in bars.iter().enumerate() {
                commands.spawn((
                    held_part(mesh.clone(), wool.clone(), Transform::IDENTITY, camera),
                    ArmBar { equip, arm, bar },
                    Visibility::Hidden,
                ));
            }
        }
    }
    let bracer = commands
        .spawn((
            Bracer,
            Transform::IDENTITY,
            Visibility::Hidden,
            ChildOf(camera),
        ))
        .id();
    for (mesh, material) in model_parts(&bracer_model(), palette, meshes) {
        commands.spawn(held_part(mesh, material, Transform::IDENTITY, bracer));
    }
}

/// The bracer on the bow arm's forearm, in metres: a leather shell laced
/// on the inner side, dark straps and iron buckles.
pub fn bracer_model() -> Model {
    let parts = hands::bracer(
        hands::FOREARM,
        hands::FOREARM_RADII.0,
        hands::FOREARM_RADII.1,
    );
    let mut m = Model::default();
    m.add_fitted(Mat::Leather, &parts.shell);
    m.add(Mat::LeatherDark, &parts.straps);
    m.add(Mat::Iron, &parts.buckles);
    m.add(Mat::Cord, &parts.laces);
    m
}

/// Hands the pinned weapon over once.
pub fn apply_pin(mut pin: ResMut<ViewModelPin>, mut inventory: ResMut<PlayerInventory>) {
    let Some(equip) = pin.equip.filter(|_| !pin.granted) else {
        return;
    };
    grant(&mut inventory.0, equip);
    pin.granted = true;
}

fn set_visible(vis: &mut Mut<Visibility>, shown: bool) {
    let wanted = if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if **vis != wanted {
        **vis = wanted;
    }
}

/// Eases the sword up while the saved block is raised and down while it
/// is not.
pub fn lift_block(time: Res<Time>, block: Res<PlayerBlock>, mut lift: ResMut<BlockLift>) {
    lift.0 = block::block_lift(lift.0, block.0.raised, time.delta_secs());
}

/// Shows the model in hand, swings blows, and seats the nocked arrow of
/// the selected kind, glowing if it is a fire arrow.
#[allow(clippy::type_complexity)] // Four kinds of model parts.
pub fn pose_viewmodels(
    time: Res<Time>,
    inventory: Res<PlayerInventory>,
    hands: Res<Hands>,
    pin: Res<ViewModelPin>,
    (lift, block, fixed): (Res<BlockLift>, Res<PlayerBlock>, Res<Time<Fixed>>),
    mut models: Query<(&ViewModel, &mut Transform, &mut Visibility)>,
    mut arrows: Query<(&mut Transform, &mut Visibility), (With<NockedArrow>, Without<ViewModel>)>,
    mut glow: Query<&mut Visibility, (With<NockedFire>, Without<ViewModel>, Without<NockedArrow>)>,
    mut vanes: Query<(&NockedVanes, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let selected = inventory.0.selected;
    let view = HeldView {
        block: pin
            .block(*lift, &block)
            .later(fixed.overstep().as_secs_f32()),
        ..pin.view(&hands, time.elapsed_secs())
    };
    for (model, mut t, mut vis) in &mut models {
        set_visible(&mut vis, selected == Some(model.0));
        *t = held_pose(model.0, &view);
    }
    let kind = inventory.0.arrow_kind;
    let has_arrow = inventory.0.arrows[kind.index()] > 0;
    for (mut t, mut vis) in &mut arrows {
        *t = nocked_arrow(view.power);
        set_visible(
            &mut vis,
            crate::equipment::arrow_on_string(has_arrow, view.since_release),
        );
    }
    for mut vis in &mut glow {
        set_visible(&mut vis, kind == ArrowKind::Fire);
    }
    for (all, mut material) in &mut vanes {
        let wanted = &all.0[kind.index()];
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

/// Bends the sleeved arms to the hands of the weapon in hand, keeps the
/// draw hand on the nock and the bracer on the bow arm's forearm.
#[allow(clippy::type_complexity)] // Sleeves, the draw hand and the bracer.
pub fn pose_hands(
    time: Res<Time>,
    inventory: Res<PlayerInventory>,
    held: Res<Hands>,
    pin: Res<ViewModelPin>,
    (lift, block, fixed): (Res<BlockLift>, Res<PlayerBlock>, Res<Time<Fixed>>),
    mut bars: Query<(&ArmBar, &mut Transform, &mut Visibility)>,
    mut draw: Query<&mut Transform, (With<DrawHand>, Without<ArmBar>)>,
    mut bracers: Query<
        (&mut Transform, &mut Visibility),
        (With<Bracer>, Without<ArmBar>, Without<DrawHand>),
    >,
) {
    let selected = inventory.0.selected;
    let view = HeldView {
        block: pin
            .block(*lift, &block)
            .later(fixed.overstep().as_secs_f32()),
        ..pin.view(&held, time.elapsed_secs())
    };
    let arms = selected.map(|equip| hands::arms(equip, held_pose(equip, &view), &view));
    let bracer = arms
        .as_ref()
        .filter(|_| selected == Some(Equip::Bow))
        .map(|all| {
            let back = held_pose(Equip::Bow, &view).rotation * Vec3::Z;
            hands::bracer_pose(&all[0].1[0], back)
        });
    for (mut t, mut vis) in &mut bracers {
        set_visible(&mut vis, bracer.is_some());
        if let Some(pose) = bracer {
            *t = pose;
        }
    }
    for (bar, mut t, mut vis) in &mut bars {
        let posed = arms
            .as_ref()
            .filter(|_| selected == Some(bar.equip))
            .and_then(|all| all.get(bar.arm))
            .map(|(_, pair)| pair[bar.bar]);
        set_visible(&mut vis, posed.is_some());
        if let Some(pose) = posed {
            *t = pose;
        }
    }
    for mut t in &mut draw {
        *t = hands::draw_hand(view.power);
    }
}

/// Bends the limbs with the draw and the ring after a shot, and ties the
/// string from the bent tips to the nock.
#[allow(clippy::type_complexity)] // Three kinds of bow parts.
pub fn pose_bow(
    time: Res<Time>,
    hands: Res<Hands>,
    pin: Res<ViewModelPin>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut limbs: Query<(&mut BowLimbs, &Mesh3d)>,
    mut horns: Query<(&BowHorn, &mut Transform), Without<BowString>>,
    mut strings: Query<(&BowString, &mut Transform), Without<BowHorn>>,
) {
    let view = pin.view(&hands, time.elapsed_secs());
    let bend = bow_bend(&view);
    for (mut limb, mesh) in &mut limbs {
        if (bend - limb.bend).abs() > BEND_STEP
            && let Some(mut data) = meshes.get_mut(&mesh.0)
        {
            *data = to_mesh(shapes::bow_limbs(bend));
            limb.bend = bend;
        }
    }
    for (h, mut t) in &mut horns {
        t.translation = bent_tip(h.upper, bend);
    }
    for (s, mut t) in &mut strings {
        *t = string_half(s.upper, &view);
    }
}

/// Lays the fading ribbon behind the sword's point during a cut.
pub fn draw_trail(
    inventory: Res<PlayerInventory>,
    hands: Res<Hands>,
    pin: Res<ViewModelPin>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut trails: Query<(&Mesh3d, &mut Visibility), With<SwordTrail>>,
) {
    let edges = pin
        .blow(hands.shown.blow)
        .filter(|_| inventory.0.selected == Some(Equip::Sword))
        .map_or_else(Vec::new, |b| swing::trail(b.stroke, b.t));
    let shown = edges.len() >= 2;
    for (mesh, mut vis) in &mut trails {
        set_visible(&mut vis, shown);
        if shown && let Some(mut data) = meshes.get_mut(&mesh.0) {
            *data = trail_mesh(&edges);
        }
    }
}

/// Kicks the view a little while a blow lands. It only turns what the
/// camera shows this frame: the aim itself never moves.
pub fn kick_camera(hands: Res<Hands>, mut cameras: Query<&mut Transform, With<PlayerCamera>>) {
    let kick = kick_rotation(&hands.shown);
    for mut t in &mut cameras {
        t.rotation *= kick;
    }
}

/// Dims and brightens the fill lamp with the light on the player.
pub fn light_viewmodels(
    exposure: Res<PlayerExposure>,
    mut lights: Query<&mut PointLight, With<ViewModelLight>>,
) {
    let lumens = fill_lumens(exposure.illumination);
    for mut light in &mut lights {
        light.intensity = lumens;
    }
}

/// Gives new arrows their shaft, head and fletching; fire arrows burn.
pub fn dress_arrows(
    mut commands: Commands,
    arrows: Query<(Entity, &crate::arrows::Arrow), With<ArrowLook>>,
    palette: Option<Res<GameMaterials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut assets: ResMut<ArrowAssets>,
    mut fire: ResMut<fire::FireAssets>,
) {
    let Some(palette) = palette else {
        return;
    };
    for (e, arrow) in &arrows {
        let parts = assets.parts(&palette, &mut meshes, &mut materials);
        let fletch = parts.fletch[arrow.kind.index()].clone();
        commands
            .entity(e)
            .remove::<ArrowLook>()
            .insert(Visibility::default())
            .with_children(|a| {
                for (mesh, material) in parts.body {
                    a.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::IDENTITY));
                }
                a.spawn((
                    Mesh3d(parts.vanes),
                    MeshMaterial3d(fletch),
                    Transform::IDENTITY,
                ));
            });
        if arrow.kind == ArrowKind::Fire {
            let glow = fire.parts(&mut meshes, &mut materials);
            let holder = fire::spawn_fire(
                &mut commands,
                &glow,
                e,
                &RenderLayers::default(),
                RenderLayers::default(),
            );
            commands.entity(holder).insert(fire::ArrowFire);
        }
    }
}

/// First-person models.
#[derive(Debug, Default)]
pub struct ViewModelPlugin;

impl Plugin for ViewModelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ArrowAssets>()
            .init_resource::<fire::FireAssets>()
            .init_resource::<ViewModelPin>()
            .init_resource::<BlockLift>()
            .init_resource::<step::ViewStep>()
            .init_resource::<glove::GloveSource>()
            .add_systems(Startup, glove::build_gloves)
            .add_systems(
                Update,
                (
                    apply_pin,
                    spawn_viewmodels,
                    lift_block,
                    pose_viewmodels,
                    pose_hands,
                    pose_bow,
                    draw_trail,
                    light_viewmodels,
                    dress_arrows,
                    fire::animate_fire,
                    fire::quench_arrow_fires,
                )
                    .chain()
                    // The frame in which a blow lands shows it landing.
                    .after(crate::equipment::melee),
            )
            .add_systems(
                PostUpdate,
                (kick_camera, step::step_view)
                    .chain()
                    .after(follow_camera)
                    .before(TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
mod tests;
