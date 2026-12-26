// SPDX-License-Identifier: GPL-3.0-or-later
//! Graphics quality presets and the post-processing and lighting stack.
//!
//! [`GraphicsQuality`] picks a [`GraphicsSettings`] through the pure
//! [`settings`] table. The preset of a run is `--quality`
//! (`low|medium|high|ultra`) if given, else the one saved in the profile
//! from the Graphics page of the main menu, else high (WISH-084). The
//! systems of [`GraphicsPlugin`] put those settings on the cameras and
//! lights and keep them there when a level is rebuilt.
//!
//! Which camera gets what follows from the two-camera setup (see
//! [`crate::viewmodel::camera`]): both cameras share one main texture,
//! and that only works while both use the same MSAA, so both always get
//! the same [`Msaa`].
//! - The world camera ([`PlayerCamera`]) gets the effects that need the
//!   world's depth, normals or motion: screen-space ambient occlusion,
//!   temporal anti-aliasing, contact shadows and the shadow filter. They
//!   finish before the weapon is drawn, so the weapon gets no ambient
//!   occlusion and leaves no temporal smear.
//! - The viewmodel camera ([`ViewModelCamera`]) tonemaps the finished
//!   frame, so it gets what has to see the whole picture: colour grading
//!   (applied by the tonemapping pass), the vignette, FXAA or SMAA after
//!   tonemapping, and sharpening. The HUD is drawn after all of them and
//!   keeps its plain colours.
//!
//! The lamps: the nearest burning torches and braziers cast shadow maps
//! (how many depends on the preset), chosen with a little stickiness so
//! shadows do not blink when two lamps are about as near. The levels spawn
//! every lamp without a shadow map; [`assign_lamp_shadows`] is the only
//! place that decides. The moon is the [`Moonlight`]; other directional
//! lights are left alone.

use crate::level::blueprint::LightKind;
use crate::level::{GameLight, Moonlight, moon_cascades};
use crate::player::PlayerCamera;
use crate::viewmodel::ViewModelCamera;
use bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening;
use bevy::anti_alias::fxaa::Fxaa;
use bevy::anti_alias::smaa::{Smaa, SmaaPreset};
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass};
use bevy::ecs::system::EntityCommands;
use bevy::light::{
    DirectionalLightShadowMap, PointLightShadowMap, ShadowFilteringMethod, VolumetricFog,
};
use bevy::pbr::{
    ContactShadows, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel,
};
use bevy::post_process::effect_stack::Vignette;
use bevy::prelude::*;
use bevy::render::camera::{MipBias, TemporalJitter};
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use rr_core::settings::GraphicsPreset;
use std::str::FromStr;

/// A lamp that casts a shadow map keeps it until another lamp is this
/// many metres nearer.
pub const SHADOW_SWAP_MARGIN: f32 = 1.0;

/// Graphics preset, from cheapest to finest.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GraphicsQuality {
    /// For weak machines: FXAA, simple shadows, no lamp shadows.
    Low,
    /// 4x MSAA and soft moon shadows as in version 0.3.0, but only the
    /// two nearest lamps cast shadow maps (0.3.0 had a fixed 3 or 4 per
    /// level), so it is a little cheaper than 0.3.0.
    Medium,
    /// The default: ambient occlusion and SMAA.
    #[default]
    High,
    /// Everything: temporal anti-aliasing, finer ambient occlusion,
    /// contact shadows and sharper, larger shadow maps.
    Ultra,
}

impl GraphicsQuality {
    /// All presets, cheapest first.
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];

    /// The name on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        }
    }

    /// The preset of the profile and the menu (WISH-084).
    pub fn preset(self) -> GraphicsPreset {
        match self {
            Self::Low => GraphicsPreset::Low,
            Self::Medium => GraphicsPreset::Medium,
            Self::High => GraphicsPreset::High,
            Self::Ultra => GraphicsPreset::Ultra,
        }
    }
}

impl From<GraphicsPreset> for GraphicsQuality {
    fn from(preset: GraphicsPreset) -> Self {
        match preset {
            GraphicsPreset::Low => Self::Low,
            GraphicsPreset::Medium => Self::Medium,
            GraphicsPreset::High => Self::High,
            GraphicsPreset::Ultra => Self::Ultra,
        }
    }
}

impl FromStr for GraphicsQuality {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|q| q.name() == text)
            .ok_or_else(|| {
                format!("unknown quality {text:?} (expected low, medium, high or ultra)")
            })
    }
}

/// What one preset turns on.
// Each flag switches one independent render effect.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphicsSettings {
    /// Multisampling of both cameras.
    pub msaa: Msaa,
    /// FXAA over the tonemapped frame.
    pub fxaa: bool,
    /// SMAA (high preset) over the tonemapped frame.
    pub smaa: bool,
    /// Temporal anti-aliasing of the world.
    pub taa: bool,
    /// Contrast-adaptive sharpening strength; 0 is off.
    pub sharpening: f32,
    /// Screen-space ambient occlusion of the world, if any.
    pub ambient_occlusion: Option<ScreenSpaceAmbientOcclusionQualityLevel>,
    /// How shadow maps are sampled.
    pub shadow_filter: ShadowFilteringMethod,
    /// Edge length of each moon shadow cascade in texels.
    pub sun_shadow_size: usize,
    /// Moon shadow cascades.
    pub sun_cascades: usize,
    /// Edge length of each lamp shadow cube face in texels.
    pub lamp_shadow_size: usize,
    /// How many of the nearest torches and braziers cast shadow maps.
    pub lamp_shadow_casters: usize,
    /// Screen-space contact shadows for the moon and the shadowed lamps.
    pub contact_shadows: bool,
    /// The dark frame around the picture.
    pub vignette: bool,
    /// Jitter of the volumetric mist samples (smoothed by TAA); 0 is off.
    pub fog_jitter: f32,
    /// Small looks-only dressing such as the yard kerbs ([`FineDetail`]).
    /// The low preset leaves it out, so it costs `low` nothing (WISH-083).
    pub fine_detail: bool,
}

impl GraphicsSettings {
    /// The world camera needs a depth prepass.
    pub fn depth_prepass(&self) -> bool {
        self.ambient_occlusion.is_some() || self.taa || self.contact_shadows
    }

    /// The world camera needs a normal prepass.
    pub fn normal_prepass(&self) -> bool {
        self.ambient_occlusion.is_some()
    }

    /// The world camera needs a motion vector prepass.
    pub fn motion_vectors(&self) -> bool {
        self.taa
    }
}

/// The settings of a preset.
pub fn settings(quality: GraphicsQuality) -> GraphicsSettings {
    let base = GraphicsSettings {
        msaa: Msaa::Off,
        fxaa: false,
        smaa: false,
        taa: false,
        sharpening: 0.0,
        ambient_occlusion: None,
        shadow_filter: ShadowFilteringMethod::Gaussian,
        sun_shadow_size: 2048,
        sun_cascades: 3,
        lamp_shadow_size: 1024,
        lamp_shadow_casters: 0,
        contact_shadows: false,
        vignette: true,
        fog_jitter: 0.0,
        fine_detail: true,
    };
    match quality {
        GraphicsQuality::Low => GraphicsSettings {
            fxaa: true,
            shadow_filter: ShadowFilteringMethod::Hardware2x2,
            sun_shadow_size: 1024,
            sun_cascades: 2,
            lamp_shadow_size: 512,
            vignette: false,
            fine_detail: false,
            ..base
        },
        GraphicsQuality::Medium => GraphicsSettings {
            msaa: Msaa::Sample4,
            lamp_shadow_casters: 2,
            ..base
        },
        GraphicsQuality::High => GraphicsSettings {
            smaa: true,
            ambient_occlusion: Some(ScreenSpaceAmbientOcclusionQualityLevel::Medium),
            lamp_shadow_casters: 3,
            ..base
        },
        GraphicsQuality::Ultra => GraphicsSettings {
            smaa: true,
            taa: true,
            sharpening: 0.3,
            ambient_occlusion: Some(ScreenSpaceAmbientOcclusionQualityLevel::High),
            shadow_filter: ShadowFilteringMethod::Temporal,
            sun_shadow_size: 4096,
            sun_cascades: 4,
            lamp_shadow_casters: 6,
            contact_shadows: true,
            fog_jitter: 0.5,
            ..base
        },
    }
}

/// The colour grade of the night: the whole picture a little bluer and
/// greener (moonlit teal), muted shadows, firmer midtones and richer
/// highlights, so the orange torch pools glow against the cool dark.
pub fn night_grading() -> ColorGrading {
    ColorGrading {
        global: ColorGradingGlobal {
            temperature: -0.015,
            tint: -0.008,
            post_saturation: 1.05,
            ..default()
        },
        shadows: ColorGradingSection {
            saturation: 0.9,
            ..default()
        },
        midtones: ColorGradingSection {
            contrast: 1.06,
            ..default()
        },
        highlights: ColorGradingSection {
            saturation: 1.2,
            ..default()
        },
    }
}

/// A soft vignette: about a ninth darker in the corners, nothing in the
/// middle third of the screen.
pub fn night_vignette() -> Vignette {
    Vignette {
        intensity: 0.2,
        radius: 1.2,
        smoothness: 2.0,
        ..default()
    }
}

/// A lamp that may cast a shadow map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowCandidate {
    /// Light id.
    pub id: u32,
    /// Distance from the eye in metres.
    pub distance: f32,
    /// It casts a shadow map now.
    pub casting: bool,
}

/// Ids of the `count` lamps that should cast shadow maps: the nearest,
/// where a lamp that casts already counts `margin` metres nearer. Ties go
/// to the lower id.
pub fn pick_shadow_casters(candidates: &[ShadowCandidate], count: usize, margin: f32) -> Vec<u32> {
    let mut ranked: Vec<(f32, u32)> = candidates
        .iter()
        .map(|c| {
            let bonus = if c.casting { margin } else { 0.0 };
            (c.distance - bonus, c.id)
        })
        .collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    ranked.into_iter().take(count).map(|(_, id)| id).collect()
}

/// Torches and braziers are bright enough to deserve a shadow map;
/// candles are not.
pub fn casts_lamp_shadow(kind: LightKind) -> bool {
    matches!(kind, LightKind::Torch | LightKind::Brazier)
}

/// The preset last put on an entity (a camera, the moon or a piece of
/// [`FineDetail`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedQuality(pub GraphicsQuality);

/// Inserts a default `C` when `on`, removes it otherwise.
fn toggle<C: Component + Default>(entity: &mut EntityCommands, on: bool) {
    if on {
        entity.insert(C::default());
    } else {
        entity.remove::<C>();
    }
}

/// Sets the shadow map sizes of the preset.
pub fn apply_shadow_maps(quality: Res<GraphicsQuality>, mut commands: Commands) {
    let s = settings(*quality);
    commands.insert_resource(DirectionalLightShadowMap {
        size: s.sun_shadow_size,
    });
    commands.insert_resource(PointLightShadowMap {
        size: s.lamp_shadow_size,
    });
}

/// Puts the world effects of the preset on the player camera. The headless
/// stand-in camera has no `Camera3d` and is left alone.
pub fn apply_world_camera(
    quality: Res<GraphicsQuality>,
    mut commands: Commands,
    cameras: Query<(Entity, Option<&AppliedQuality>), (With<PlayerCamera>, With<Camera3d>)>,
) {
    let q = *quality;
    let s = settings(q);
    for (entity, applied) in &cameras {
        if applied == Some(&AppliedQuality(q)) {
            continue;
        }
        let mut e = commands.entity(entity);
        e.insert((s.msaa, s.shadow_filter, AppliedQuality(q)));
        match s.ambient_occlusion {
            Some(level) => e.insert(ScreenSpaceAmbientOcclusion {
                quality_level: level,
                ..default()
            }),
            None => e.remove::<ScreenSpaceAmbientOcclusion>(),
        };
        if s.taa {
            e.insert(TemporalAntiAliasing::default());
        } else {
            e.remove::<(TemporalAntiAliasing, TemporalJitter, MipBias)>();
        }
        toggle::<ContactShadows>(&mut e, s.contact_shadows);
        toggle::<DepthPrepass>(&mut e, s.depth_prepass());
        toggle::<NormalPrepass>(&mut e, s.normal_prepass());
        toggle::<MotionVectorPrepass>(&mut e, s.motion_vectors());
    }
}

/// Puts the whole-frame effects of the preset on the viewmodel camera.
pub fn apply_viewmodel_camera(
    quality: Res<GraphicsQuality>,
    mut commands: Commands,
    cameras: Query<(Entity, Option<&AppliedQuality>), With<ViewModelCamera>>,
) {
    let q = *quality;
    let s = settings(q);
    for (entity, applied) in &cameras {
        if applied == Some(&AppliedQuality(q)) {
            continue;
        }
        let mut e = commands.entity(entity);
        e.insert((s.msaa, night_grading(), AppliedQuality(q)));
        toggle::<Fxaa>(&mut e, s.fxaa);
        if s.smaa {
            e.insert(Smaa {
                preset: SmaaPreset::High,
            });
        } else {
            e.remove::<Smaa>();
        }
        if s.sharpening > 0.0 {
            e.insert(ContrastAdaptiveSharpening {
                enabled: true,
                sharpening_strength: s.sharpening,
                denoise: false,
            });
        } else {
            e.remove::<ContrastAdaptiveSharpening>();
        }
        if s.vignette {
            e.insert(night_vignette());
        } else {
            e.remove::<Vignette>();
        }
    }
}

/// Gives the moonlight the cascades and contact shadows of the preset.
/// Other directional lights keep their own settings.
pub fn apply_moon(
    quality: Res<GraphicsQuality>,
    mut commands: Commands,
    mut lights: Query<(Entity, &mut DirectionalLight, Option<&AppliedQuality>), With<Moonlight>>,
) {
    let q = *quality;
    let s = settings(q);
    for (entity, mut light, applied) in &mut lights {
        if applied == Some(&AppliedQuality(q)) {
            continue;
        }
        light.contact_shadows_enabled = s.contact_shadows;
        commands
            .entity(entity)
            .insert((moon_cascades(s.sun_cascades), AppliedQuality(q)));
    }
}

/// Sets the jitter of the volumetric mist of the preset.
pub fn apply_fog_jitter(
    quality: Res<GraphicsQuality>,
    mut fogs: Query<&mut VolumetricFog, With<PlayerCamera>>,
) {
    let jitter = settings(*quality).fog_jitter;
    for mut fog in &mut fogs {
        if (fog.jitter - jitter).abs() > f32::EPSILON {
            fog.jitter = jitter;
        }
    }
}

/// Marks looks-only dressing that the preset can leave out (see
/// [`GraphicsSettings::fine_detail`]).
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct FineDetail;

/// Marks the plainer stand-in for fine detail, such as the gloves'
/// coarser skin: shown only at a preset without fine detail.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct PlainDetail;

/// The visibility at `quality` of a [`FineDetail`] entity, or with
/// `plain` of a [`PlainDetail`] one: each is shown only at the presets
/// it is made for.
pub fn detail_visibility(quality: GraphicsQuality, plain: bool) -> Visibility {
    if settings(quality).fine_detail == plain {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    }
}

/// Hides each [`FineDetail`] entity at a preset without fine detail and
/// shows it at the others; each [`PlainDetail`] entity the other way
/// round. A hidden entity is not drawn and casts no shadow.
pub fn apply_fine_detail(
    quality: Res<GraphicsQuality>,
    mut commands: Commands,
    items: Query<
        (Entity, Option<&AppliedQuality>, Has<PlainDetail>),
        Or<(With<FineDetail>, With<PlainDetail>)>,
    >,
) {
    let q = *quality;
    for (entity, applied, plain) in &items {
        if applied != Some(&AppliedQuality(q)) {
            let shown = detail_visibility(q, plain);
            commands.entity(entity).insert((shown, AppliedQuality(q)));
        }
    }
}

/// Lets the nearest burning torches and braziers cast shadow maps (and
/// contact shadows where the preset has them) and switches the others off.
/// This is the only place that decides which lamps cast shadow maps; the
/// levels spawn every lamp without one. The rendered light is the child of
/// the steady [`GameLight`] (see [`crate::level::game_light`]); distances
/// are measured from the steady light. Does nothing without a rendering
/// player camera.
pub fn assign_lamp_shadows(
    quality: Res<GraphicsQuality>,
    cameras: Query<&Transform, (With<PlayerCamera>, With<Camera3d>)>,
    lights: Query<(&GameLight, &Transform, &Children)>,
    mut rendered: Query<&mut PointLight>,
) {
    let Some(eye) = cameras.iter().next().map(|t| t.translation) else {
        return;
    };
    let s = settings(*quality);
    let candidates: Vec<ShadowCandidate> = lights
        .iter()
        .filter(|(game, ..)| game.lit && casts_lamp_shadow(game.kind))
        .map(|(game, transform, children)| ShadowCandidate {
            id: game.id,
            distance: transform.translation.distance(eye),
            casting: rendered
                .iter_many(children)
                .matched()
                .any(|light| light.shadow_maps_enabled),
        })
        .collect();
    let chosen = pick_shadow_casters(&candidates, s.lamp_shadow_casters, SHADOW_SWAP_MARGIN);
    for (game, _, children) in &lights {
        let cast = chosen.contains(&game.id);
        let contact = cast && s.contact_shadows;
        let mut lamps = rendered.iter_many_mut(children).matched();
        while let Some(mut light) = lamps.fetch_next() {
            if light.shadow_maps_enabled != cast || light.contact_shadows_enabled != contact {
                light.shadow_maps_enabled = cast;
                light.contact_shadows_enabled = contact;
            }
        }
    }
}

/// Applies the [`GraphicsQuality`] preset to cameras and lights.
#[derive(Debug, Default)]
pub struct GraphicsPlugin;

impl Plugin for GraphicsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GraphicsQuality>().add_systems(
            Update,
            (
                apply_shadow_maps.run_if(resource_changed::<GraphicsQuality>),
                apply_world_camera,
                apply_viewmodel_camera,
                apply_moon,
                apply_fog_jitter,
                apply_fine_detail,
                assign_lamp_shadows,
            ),
        );
    }
}

#[cfg(test)]
mod tests;
