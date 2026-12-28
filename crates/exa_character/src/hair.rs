//! A character's hair on its head: the `CharExt` style its record names,
//! its colour and the covered-head rule for the style's `?` pieces.
//!
//! The body builder adds a hair style under the head part, resets its roots
//! to the head's frame and keeps the `?`-prefixed roots only while the worn
//! set's head coverage has bit 0 (a hood or helmet); bit 1 grows no hair.
//! Exarust builds the style's model once with the asset loader and parents
//! its nodes to the head part, tinting the hair material with the record's
//! colour. The original swaps in its hair material only on parts whose
//! material word (payload offset `0xC`) is over 0.5; every shipped hair
//! material (`harhps1`) holds 1.0 there, so every part is tinted.
//!
//! Long hair hangs as cloth: each style node carrying the cloth marker (the
//! two meshes of `hair hula01…05` and `hair husa02`) becomes a simulated
//! cloth ([`hang_as_cloth`]), its roots with the hair's cloth record. The
//! cloth is pinned by its faces' flags, follows the head part it hangs from
//! and never sleeps below that body's countdown. Preview meshes are
//! subdivided separately so gameplay keeps its original cloth topology.

use bevy::prelude::*;
use exa_assets::{ColorSpace, Game, ModelCache, ModelLoader, PackKind, TextureKey};
use exa_render::material::{ExaMaterial, flags2, linear_rgb};

use crate::look::{hair_entry, hair_root_kept, head_covered};
use exa_anim::BodyPart;
use exa_assets::hair::hair_shading;

/// A character's hair, as its record stores it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Hair {
    /// The record's style: 0 is bald, 1 is the first `CharExt` style.
    pub style: u32,
    /// The record's hue, saturation and value bytes.
    pub colour: [u8; 3],
    /// The record's feral level: it lightens and thins the hair.
    pub feral: f32,
    /// The record's bit `0x10000` leaves the specular level alone.
    pub light_variant: bool,
    /// The worn set's union of coverage words on the head slot.
    pub head_word: u64,
}

/// Marks a body whose hair has been built.
#[derive(Component)]
pub struct HairAttached;

/// Only character previews spend the extra geometry on smoothed hair.
#[derive(Component)]
pub struct PreviewHair;

/// Attach to a character before building its hair. Rebuilds after a hood
/// change use the same settings. Other characters keep the scene default.
#[derive(Component, Clone, Copy, Debug)]
pub struct HairPhysics(pub exa_human::HairMotion);

/// Optional explicit optical controls for a preview. Independent of save data.
#[derive(Component, Clone, Copy, Debug)]
pub struct HairPigment {
    pub melanin: f32,
    pub redness: f32,
    pub white: f32,
}

impl HairPigment {
    pub fn coefficients(self) -> Vec4 {
        absorption(self.melanin, self.redness).extend(self.white.clamp(0.0, 1.0))
    }
}

/// Blender Principled Hair pigment convention, RGB absorption per diameter.
/// Redness partitions the pigment rather than adding a red surface tint.
pub fn absorption(melanin: f32, redness: f32) -> Vec3 {
    let concentration = -(1.0 - melanin.clamp(0.0, 1.0)).max(0.0001).ln();
    Vec3::new(0.506, 0.841, 1.653).lerp(Vec3::new(0.343, 0.733, 1.924), redness.clamp(0.0, 1.0))
        * concentration
}

/// Artistic mapping of the existing picker to pigment. Preserve every byte
/// in the profile. White fibres become significant for bright, grey picks.
pub fn pigments([h, s, v]: [u8; 3], feral: f32) -> Vec4 {
    let brightness = f32::from(s) / 255.0;
    let grey = f32::from(v) / 255.0;
    let red = (1.0 - (f32::from(h) - 170.0).abs() / 85.0).max(0.0);
    let redness = (red * red + 0.09) * (1.0 - grey);
    let amount = 0.963 - 0.92 * brightness.powf(0.60) + 0.032 * grey * (1.0 - brightness);
    let white = grey.powi(3) * (brightness * 2.0).min(1.0);
    let fade = feral.clamp(0.0, 1.0);
    let amount = amount + 0.12 * red * red * (1.0 - amount);
    absorption(amount * (1.0 - 0.6 * fade), redness).extend(white + (1.0 - white) * fade * 0.25)
}

/// Share the same optical parameters and coverage in both views.
pub fn tint_hair(m: &mut ExaMaterial, colour: [u8; 3], feral: f32, wavy: bool) {
    let shading = hair_shading(colour, feral, wavy);
    m.params.diffuse = linear_rgb(shading.diffuse).extend(m.params.diffuse.w * shading.opacity);
    m.params.specular = linear_rgb(shading.specular).extend(shading.gloss);
    m.params.flags2 |= flags2::PIGMENT_HAIR;
    m.params.subsurface = pigments(colour, feral);
}

/// Keep the style's original set together if the alternative is incomplete.
/// Cache hits borrow a handle without acquiring another texture record on
/// every colour edit. Match the source sampler and data flags per slot.
pub fn alternate_maps(loader: &mut ModelLoader) -> Option<[Handle<Image>; 3]> {
    let standard = crate::look::hair_textures(false);
    let alternate = crate::look::hair_textures(true);
    let mut slot = |i: usize, space| {
        let cached = |name| TextureKey::new(name, space);
        if let Some(image) = loader
            .cache
            .textures
            .get(&cached(alternate[i]))
            .and_then(|r| r.image.clone())
        {
            return Some(image);
        }
        let flags = loader
            .cache
            .textures
            .get(&cached(standard[i]))
            .map_or_else(exa_assets::texture::default_flags, |r| r.flags);
        loader
            .texture_with_flags(alternate[i], space, flags)
            .map(|t| t.0)
    };
    Some([
        slot(0, ColorSpace::Srgb)?,
        slot(1, ColorSpace::Linear)?,
        slot(2, ColorSpace::Linear)?,
    ])
}

/// Marks the root a body's hair style hangs from under its head, which a
/// refit removes when the head coverage changes the pieces it shows.
#[derive(Component)]
pub struct HairRoot;

/// The head's bone in the body model.
pub const HEAD: usize = 10;

/// How long one frame spends building hair, so a crowd's styles load over
/// several frames.
const HAIR_BUDGET: std::time::Duration = std::time::Duration::from_millis(2);

/// Builds the hair of every body that has not got it yet.
///
/// A style shows nothing when its entry is missing or the head word has
/// bit 1; under bit 0 only its `?` roots show, otherwise only the others.
/// The roots are re-framed on the head part, and every part's material
/// takes the record's colour, specular level and gloss.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn attach_hair(
    mut commands: Commands,
    game: Option<Res<Game>>,
    cache: Option<ResMut<ModelCache>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<exa_render::material::ExaMaterial>>,
    mut images: ResMut<Assets<Image>>,
    support: Option<Res<bevy::image::CompressedImageFormatSupport>>,
    bodies: Query<
        (
            Entity,
            &Hair,
            Has<PreviewHair>,
            Option<&HairPigment>,
            Option<&HairPhysics>,
        ),
        Without<HairAttached>,
    >,
    children: Query<&Children>,
    parts: Query<&BodyPart>,
    hair_cloth: Option<Res<HairCloth>>,
    at_once: Option<Res<crate::DressAtOnce>>,
) {
    let (Some(game), Some(mut cache)) = (game, cache) else {
        return;
    };
    if bodies.is_empty() {
        return;
    }
    let mut loader = ModelLoader {
        game: &game.0,
        cache: &mut cache,
        meshes: &mut meshes,
        materials: &mut materials,
        images: &mut images,
        bc_supported: exa_assets::model::bc_supported(support.as_deref()),
    };
    let entries: Vec<String> = game
        .0
        .pack(PackKind::CharExt)
        .map(|p| {
            p.entries()
                .iter()
                .filter(|e| e.name.starts_with("hair "))
                .map(|e| e.name.clone())
                .collect()
        })
        .unwrap_or_default();
    let cloth_on = hair_cloth.map_or_else(hair_cloth_on, |h| h.0);
    let started = std::time::Instant::now();
    // In spawn order, as the dress takes its bodies; every body's at once
    // under [`crate::DressAtOnce`].
    let mut bodies: Vec<_> = bodies.iter().collect();
    bodies.sort_unstable_by_key(|b| b.0.index_u32());
    for (body, hair, preview, pigment, settings) in bodies {
        let motion = settings.and_then(|m| m.0.validate().ok());
        let simulate = motion.map_or(cloth_on, |m| m.enabled);
        if at_once.is_none() && started.elapsed() >= HAIR_BUDGET {
            break;
        }
        let Some(head) = children
            .iter_descendants(body)
            .find(|&e| parts.get(e).is_ok_and(|p| p.bone == HEAD))
        else {
            continue;
        };
        let covered = head_covered(hair.head_word);
        let Some(entry) = hair_entry(hair.style, &entries).filter(|_| hair.head_word & 2 == 0)
        else {
            commands.entity(body).insert(HairAttached);
            continue;
        };
        let model = if preview {
            loader.smoothed_model(PackKind::CharExt, entry)
        } else {
            loader.model(PackKind::CharExt, entry)
        };
        let Some(model) = model else {
            commands.entity(body).insert(HairAttached);
            continue;
        };
        let maps = hair
            .light_variant
            .then(|| alternate_maps(&mut loader))
            .flatten();
        let root = commands
            .spawn((
                Transform::IDENTITY,
                Visibility::default(),
                ChildOf(head),
                HairRoot,
            ))
            .id();
        let mut entities = vec![Entity::PLACEHOLDER; model.nodes.len()];
        let mut hidden = vec![false; model.nodes.len()];
        for (i, node) in model.nodes.iter().enumerate() {
            let parent_hidden = node.parent.is_some_and(|p| hidden[p]);
            if parent_hidden || (node.parent.is_none() && !hair_root_kept(&node.name, covered)) {
                hidden[i] = true;
                continue;
            }
            let local = if node.parent.is_some() {
                node.transform
            } else {
                Transform::IDENTITY
            };
            let parent = node.parent.map_or(root, |p| entities[p]);
            let e = commands
                .spawn((
                    Name::new(node.name.clone()),
                    local,
                    Visibility::default(),
                    ChildOf(parent),
                ))
                .id();
            entities[i] = e;
            for (part_index, (mesh, material)) in node.parts.iter().enumerate() {
                // The hair material takes the record's colour; a type-3
                // material is linearised like the loader's own.
                let tinted = match loader.materials.get(material).cloned() {
                    Some(mut m) if exa_assets::hair::hair_material_part(m.params.diffuse.w) => {
                        if let Some([colour, normal, gloss]) = &maps {
                            m.diffuse_map = Some(colour.clone());
                            m.normal_map = Some(normal.clone());
                            m.gloss_map = Some(gloss.clone());
                        }
                        tint_hair(&mut m, hair.colour, hair.feral, hair.light_variant);
                        if let Some(pigment) = pigment {
                            m.params.subsurface = pigment.coefficients();
                        }
                        loader.materials.add(m)
                    }
                    _ => material.clone(),
                };
                let part = commands.spawn((MeshMaterial3d(tinted), ChildOf(e))).id();
                match node.skin_bone {
                    Some(bone) => commands.entity(part).insert(exa_assets::SkinnedPart {
                        bone,
                        mesh: mesh.clone(),
                    }),
                    None => commands.entity(part).insert(Mesh3d(mesh.clone())),
                };
                if node.cloth && simulate {
                    hang_as_cloth(
                        &mut commands,
                        part,
                        node.parent.is_none(),
                        node.cloth_mesh.as_ref(),
                        part_index,
                    );
                    if let Some(m) = motion {
                        let record = exa_physics::cloth_record::ClothRecord {
                            mean_drag: m.drag,
                            retention_per_second: 1.0 - m.damping,
                            gravity_scale: m.gravity,
                            passes: i32::from(m.passes),
                            ..exa_physics::cloth_record::ClothRecord::HAIR
                        };
                        commands.entity(part).insert((
                            exa_world::cloth::ClothParameters(record),
                            exa_physics::cloth::ClothResponse {
                                stiffness: m.stiffness,
                                wind: Vec3::from(m.wind),
                            },
                        ));
                    }
                }
            }
        }
        commands.entity(body).insert(HairAttached);
    }
}

/// Whether long hair hangs as cloth: on unless `EXA_HAIR_CLOTH=0`. A
/// living character's hair never sleeps (a hair cloth stays awake on its
/// head's countdown, as the original's), so its cost is bounded by what
/// the sector offers it: only the body parts linked in the nine 6 m cells
/// around it, as the original's grid sector walks them
/// ([`exa_physics::sector::CellGrid::around`]), not every part of the
/// level (which held exanima01 at 16 FPS before the stage culled them).
/// On by default since the stage's part index re-buckets only the bodies
/// that changed and reads only the cells around its cloths
/// ([`exa_world::cloth_parts::PartCells`]): bucketing exanima01's ~4 800
/// bodies every tick had cost about 1.6 ms a tick and held the level at
/// 54–59 FPS with hair on.
pub fn hair_cloth_on() -> bool {
    std::env::var_os("EXA_HAIR_CLOTH").is_none_or(|v| v != "0")
}

/// The hair cloth switch as a resource, for a host or a test to set; the
/// attach falls back to [`hair_cloth_on`] when it is absent.
#[derive(Resource, Debug, Clone, Copy)]
pub struct HairCloth(pub bool);

/// Gives a cloth-marked part of a hair style its cloth: the level's cloth
/// stage builds it from the node's faces and face flags
/// ([`exa_world::cloth`]). A style's root takes the hair's cloth record
/// ([`ClothRecord::HAIR`]: the particle mode, 0.2 drag, no padding, two
/// passes), as the character build hands each root whose controller is a
/// cloth; a marked node below a root keeps the built-in record its loader
/// gave it. The build also writes 0.1 to a cloth word (1.0 by default)
/// whose reader is not traced [not reproduced].
///
/// [`ClothRecord::HAIR`]: exa_physics::cloth_record::ClothRecord::HAIR
pub fn hang_as_cloth(
    commands: &mut Commands,
    part: Entity,
    root: bool,
    source: Option<&std::sync::Arc<exa_assets::ClothMesh>>,
    part_index: usize,
) {
    use exa_world::cloth::{ClothNode, ClothParameters, ClothSource};
    let mut entity = commands.entity(part);
    entity.insert(ClothNode);
    if let Some(mesh) = source {
        entity.insert(ClothSource {
            mesh: mesh.clone(),
            part: part_index,
        });
    }
    if root {
        entity.insert(ClothParameters(
            exa_physics::cloth_record::ClothRecord::HAIR,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_overrides_drive_only_the_selected_characters_free_tips() {
        use exa_human::HairMotion;
        use exa_world::cloth::ClothInstance;
        let Some(dir) = std::env::var_os("EXANIMA_DIR") else {
            return;
        };
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<ExaMaterial>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<ModelCache>()
            .insert_resource(Game(std::sync::Arc::new(
                exa_assets::GameData::open(dir).unwrap(),
            )))
            .add_plugins(exa_world::cloth::ClothPlugin)
            .insert_resource(HairCloth(false))
            .add_systems(Update, attach_hair);
        let mut heads = Vec::new();
        for (enabled, stiffness) in [(true, 0.0), (true, 0.9), (false, 0.0)] {
            let body = app
                .world_mut()
                .spawn((
                    Hair {
                        style: 2,
                        colour: [40, 80, 40],
                        feral: 0.0,
                        light_variant: false,
                        head_word: 0,
                    },
                    HairPhysics(HairMotion {
                        enabled,
                        stiffness,
                        wind: [6., 0., 0.],
                        gravity: 0.,
                        damping: 0.8,
                        drag: 0.15,
                        passes: 4,
                    }),
                    PreviewHair,
                ))
                .id();
            heads.push(
                app.world_mut()
                    .spawn((
                        BodyPart {
                            bone: HEAD,
                            rest: Transform::IDENTITY,
                        },
                        ChildOf(body),
                    ))
                    .id(),
            );
        }
        for _ in 0..5 {
            app.world_mut().run_schedule(Update);
        }
        let world = app.world_mut();
        let mut children = world.query::<&Children>();
        let mut cloths = world.query::<&ClothInstance>();
        let mut peak = [0.0_f32; 2];
        for (i, head) in heads.into_iter().enumerate() {
            let parts: Vec<_> = children.query(world).iter_descendants(head).collect();
            assert!(!parts.is_empty());
            let instances: Vec<_> = parts
                .iter()
                .filter_map(|&e| cloths.get(world, e).ok())
                .collect();
            if i == 2 {
                assert!(instances.is_empty());
                continue;
            }
            assert!(!instances.is_empty());
            for instance in instances {
                let mut cloth = instance.cloth.clone();
                assert_eq!(cloth.record.passes, 4);
                assert_eq!(cloth.record.mean_drag, 0.15);
                assert_eq!(cloth.record.gravity_scale, 0.);
                assert_eq!(cloth.response.unwrap().wind, Vec3::X * 6.0);
                assert!(cloth.pins.iter().any(|p| p.weight == 1.0));
                assert!(
                    cloth
                        .pins
                        .iter()
                        .any(|p| p.weight < 1.0 && cloth.distances[p.index] > 0.0)
                );
                for tick in 0..83 {
                    if tick == 16 {
                        cloth.response.as_mut().unwrap().wind = Vec3::ZERO;
                    }
                    exa_physics::cloth::step(&mut cloth, exa_physics::cloth::gravity_cm(1.0));
                    for pin in &cloth.pins {
                        if pin.weight == 1.0 {
                            assert_eq!(cloth.particles[pin.index].position, pin.rest);
                        }
                    }
                    for (particle, rest) in cloth.particles.iter().zip(&cloth.rest) {
                        assert!(particle.position.is_finite());
                        peak[i] = peak[i].max(particle.position.distance(*rest));
                    }
                }
            }
        }
        eprintln!(
            "style 2, 16 ticks of wind, peak displacement (cm): loose {}, stiff {}",
            peak[0], peak[1]
        );
        assert!(peak[0] > peak[1] && peak[1] > 0.0);
    }

    #[test]
    fn pigment_absorption_is_finite_and_preserves_coverage() {
        assert_eq!(absorption(0.0, 0.5), Vec3::ZERO);
        assert!(absorption(1.0, 1.0).is_finite());
        let brown = absorption(1.0 - (-1.0_f32).exp(), 0.0);
        assert!(brown.abs_diff_eq(Vec3::new(0.506, 0.841, 1.653), 1e-5));
        let red = absorption(1.0 - (-1.0_f32).exp(), 1.0);
        assert!(red.x < brown.x && red.z > brown.z);
        let mut previous = Vec3::ZERO;
        for value in [0, 4, 8, 12, 16, 24, 31, 32, 90, 160, 255] {
            let mut m = ExaMaterial::default();
            m.params.diffuse.w = 0.75;
            tint_hair(&mut m, [30, value, 100], 0.0, false);
            assert_eq!(m.params.diffuse.w, 0.75);
            assert_ne!(m.params.flags2 & flags2::PIGMENT_HAIR, 0);
            let transmittance = (-m.params.subsurface.truncate()).exp();
            assert!(transmittance.cmpgt(previous).all());
            previous = transmittance;
        }
    }

    #[test]
    fn preview_styles_keep_separate_geometry_and_valid_cloth() {
        let Some(dir) = std::env::var_os("EXANIMA_DIR") else {
            return;
        };
        let game = exa_assets::GameData::open(&dir).unwrap();
        let mut loader = ModelLoader {
            game: &game,
            cache: &mut ModelCache::default(),
            meshes: &mut Assets::default(),
            materials: &mut Assets::default(),
            images: &mut Assets::default(),
            bc_supported: true,
        };
        let styles = game.pack(PackKind::CharExt).unwrap().entries();
        let mut count = 0;
        for entry in styles.iter().filter(|e| e.name.starts_with("hair ")) {
            let name = &entry.name;
            let base = loader.model(PackKind::CharExt, name).unwrap();
            let smooth = loader.smoothed_model(PackKind::CharExt, name).unwrap();
            assert!(!std::sync::Arc::ptr_eq(&base, &smooth));
            assert!(std::sync::Arc::ptr_eq(
                &base,
                &loader.model(PackKind::CharExt, name).unwrap()
            ));
            let triangles = |model: &exa_assets::Model| {
                model
                    .nodes
                    .iter()
                    .flat_map(|n| &n.parts)
                    .map(|(m, _)| loader.meshes.get(m).unwrap().indices().unwrap().len() / 3)
                    .sum::<usize>()
            };
            assert!(triangles(&base) > 0);
            assert_eq!(triangles(&smooth), triangles(&base) * 4, "{name}");
            for (original, node) in base
                .nodes
                .iter()
                .zip(&smooth.nodes)
                .filter(|(_, n)| n.cloth)
            {
                let mesh = node.cloth_mesh.as_ref().unwrap();
                let source = original.cloth_mesh.as_ref().unwrap();
                let original_pins = exa_physics::cloth::face_flag_pins(
                    source.elements,
                    &source.faces,
                    &source.face_flags,
                );
                assert_eq!(mesh.faces.len(), mesh.face_flags.len());
                let pins = exa_physics::cloth::face_flag_pins(
                    mesh.elements,
                    &mesh.faces,
                    &mesh.face_flags,
                );
                // A short cap can be entirely pinned. Subdivision must
                // preserve that distinction as well as a loose strand.
                assert_eq!(pins.is_empty(), original_pins.is_empty(), "{name}");
                assert_eq!(
                    pins.len() == mesh.elements,
                    original_pins.len() == source.elements,
                    "{name}"
                );
                for (i, (handle, _)) in node.parts.iter().enumerate() {
                    assert_eq!(
                        loader.meshes.get(handle).unwrap().count_vertices(),
                        mesh.part_elements[i].len()
                    );
                    assert!(
                        mesh.part_elements[i]
                            .iter()
                            .all(|&p| (p as usize) < mesh.elements)
                    );
                }
            }
            count += 1;
        }
        assert_eq!(count, 12);
        let maps = alternate_maps(&mut loader).expect("wavy hair maps");
        assert_eq!(maps, alternate_maps(&mut loader).unwrap());
        for (i, name) in crate::look::hair_textures(false).iter().enumerate() {
            let space = if i == 0 {
                ColorSpace::Srgb
            } else {
                ColorSpace::Linear
            };
            assert_ne!(maps[i], loader.texture(name, space).unwrap().0);
        }
    }

    /// A style's model hangs under the head part, with the head's bone.
    #[test]
    fn a_style_hangs_under_the_head() {
        use std::sync::Arc;
        let Some(dir) = exa_assets::locate_install(None) else {
            return;
        };
        let game = exa_assets::GameData::open(&dir).unwrap();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<exa_render::material::ExaMaterial>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<ModelCache>()
            .insert_resource(Game(Arc::new(game)))
            .add_systems(Update, attach_hair);
        let body = app
            .world_mut()
            .spawn((
                Hair {
                    style: 1,
                    colour: [40, 80, 40],
                    feral: 0.0,
                    light_variant: false,
                    head_word: 0,
                },
                crate::Outfit::default(),
            ))
            .id();
        let head = app
            .world_mut()
            .spawn((
                BodyPart {
                    bone: HEAD,
                    rest: Transform::IDENTITY,
                },
                ChildOf(body),
            ))
            .id();
        app.update();
        let world = app.world();
        assert!(world.get::<HairAttached>(body).is_some());
        let children = world.get::<Children>(head).unwrap();
        assert!(!children.is_empty(), "the hair style spawned no root");
    }

    /// The first long style (`hair hula01`) hangs as cloth: its root part
    /// takes the hair's record, and its faces' flags pin some of its
    /// vertices (the scalp) and leave the rest free.
    #[test]
    fn a_long_style_hangs_as_pinned_cloth() {
        use exa_world::cloth::{ClothNode, ClothParameters, ClothSource};
        use std::sync::Arc;
        let Some(dir) = exa_assets::locate_install(None) else {
            return;
        };
        let game = exa_assets::GameData::open(&dir).unwrap();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<exa_render::material::ExaMaterial>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<ModelCache>()
            .insert_resource(Game(Arc::new(game)))
            .add_plugins(exa_world::cloth::ClothPlugin)
            .insert_resource(HairCloth(true))
            .add_systems(Update, attach_hair);
        let body = app
            .world_mut()
            .spawn(Hair {
                style: 1,
                colour: [40, 80, 40],
                feral: 0.0,
                light_variant: false,
                head_word: 0,
            })
            .id();
        app.world_mut().spawn((
            BodyPart {
                bone: HEAD,
                rest: Transform::IDENTITY,
            },
            ChildOf(body),
        ));
        app.update();
        app.update();
        let world = app.world_mut();
        // The cloth stage built each cloth, pinned, in the particle mode.
        let mut built = world.query::<&exa_world::cloth::ClothInstance>();
        let instances: Vec<_> = built.iter(world).collect();
        assert!(!instances.is_empty(), "the hair cloth was never built");
        for instance in instances {
            assert!(instance.cloth.record.particle_mode());
            assert!(!instance.cloth.pins.is_empty());
        }
        let mut cloths = world.query::<(&ClothNode, Option<&ClothParameters>, &ClothSource)>();
        let found: Vec<_> = cloths
            .iter(world)
            .map(|(_, p, s)| (p.copied(), s.mesh.clone()))
            .collect();
        assert!(!found.is_empty(), "the long style hung no cloth");
        for (parameters, mesh) in &found {
            assert_eq!(
                parameters.map(|p| p.0),
                Some(exa_physics::cloth_record::ClothRecord::HAIR)
            );
            let pins =
                exa_physics::cloth::face_flag_pins(mesh.elements, &mesh.faces, &mesh.face_flags);
            assert!(!pins.is_empty(), "the hair cloth has no pinned vertex");
            assert!(pins.len() < mesh.elements, "every hair vertex is pinned");
        }
    }
}
