//! Paired orthographic views of adult profiles. Use the actual rest frames
//! and morphed parts so posing and physical settling cannot change the ruler.

use bevy::camera::{Exposure, ScalingMode};
use bevy::{
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use exa_assets::{BodyMorph, Model, ModelLoader, PackKind, model};
use exa_formats::morph::Physique;
use exa_human::Profile;
use exa_render::material::ExaMaterial;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub(crate) struct Sheet {
    people: Vec<Profile>,
    mode: Mode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Body,
    Portrait,
    Base,
}

impl Sheet {
    pub fn load(path: &str, mode: Mode) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let people = text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
            .map(|(i, l)| {
                crate::human::profile_row(l).map_err(|e| format!("{path}:{}: {e}", i + 1))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if !(1..=12).contains(&people.len()) {
            return Err("expected 1..12 profiles".into());
        }
        Ok(Self { people, mode })
    }

    pub fn spawn(
        &self,
        commands: &mut Commands,
        loader: &mut ModelLoader,
        pigment: Option<exa_character::hair::HairPigment>,
    ) -> Result<(), &'static str> {
        let portraits = self.mode == Mode::Portrait;
        let (width, height, centre) = if portraits {
            (1.0, 0.53, 0.119)
        } else {
            (2.0, 2.14, 0.99)
        };
        let total = width * self.people.len() as f32;
        commands.insert_resource(ClearColor(Color::srgb(0.12, 0.145, 0.17)));
        commands.insert_resource(exa_world::environment::ambient_light(Vec3::splat(0.009)));
        commands.spawn((
            Camera3d::default(),
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::Fixed {
                    width: total,
                    height,
                },
                ..OrthographicProjection::default_3d()
            }),
            Exposure { ev100: 6.0 },
            Transform::from_xyz(0.0, centre, 12.0),
        ));
        for (dir, lux) in [
            (Vec3::new(0.70, 0.65, 1.0), 115.0),
            (Vec3::new(-1.0, 0.25, 0.6), 42.0),
            (Vec3::new(0.2, 0.6, -1.0), 32.0),
        ] {
            commands.spawn((
                DirectionalLight {
                    illuminance: lux,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_translation(dir).looking_at(Vec3::ZERO, Vec3::Y),
            ));
        }
        if !portraits {
            return self.spawn_base(commands, loader, width, total);
        }
        let hair: Vec<_> = loader
            .game
            .pack(PackKind::CharExt)
            .ok_or("missing hair library")?
            .entries()
            .iter()
            .filter(|e| e.name.starts_with("hair "))
            .map(|e| e.name.clone())
            .collect();
        let race = loader
            .game
            .pack(PackKind::Resource)
            .and_then(|p| p.get("races.rdb"))
            .and_then(|b| exa_formats::races::parse(b).ok())
            .and_then(|db| exa_formats::races::of_character(&db, 0).cloned())
            .ok_or("missing human race")?;
        loader.cache.textures.set_streaming(false);
        let mut static_meshes = HashMap::new();
        for (index, p) in self.people.iter().enumerate() {
            let record = crate::human::profile_record(p);
            let mut morph = BodyMorph::of_model(model::BODY_MODEL, Physique::of_record(&record));
            morph.face = p.face;
            let body = loader
                .morphed_model(PackKind::Resource, model::BODY_MODEL, Some(&morph))
                .ok_or("missing human body")?;
            let (_, job) = exa_game::scene_bodies::character_skin_at(
                2,
                loader.game,
                model::BODY_MODEL,
                &record,
                race.look,
                &morph.physique,
                1,
            );
            let skin = loader
                .composited_skin(&job.ok_or("missing human texture set")?)
                .ok_or("missing human skin maps")?;
            let frames = frames(&body);
            let head = frames[10];
            let x = width * (index as f32 + 0.5) - total * 0.5;
            let poses = pair(x, width, true, -head.translation);
            // These are static comparisons; strip the joint attributes from
            // a private copy only. Gameplay keeps all skin and cloth bindings.
            let mut draw = |commands: &mut Commands,
                            loader: &mut ModelLoader,
                            mesh: &Handle<Mesh>,
                            mat: &Handle<ExaMaterial>,
                            local: Transform| {
                let mesh = static_meshes.entry(mesh.id()).or_insert_with(|| {
                    let mut copy = loader.meshes.get(mesh).unwrap().clone();
                    copy.remove_attribute(Mesh::ATTRIBUTE_JOINT_INDEX);
                    copy.remove_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT);
                    loader.meshes.add(copy)
                });
                for pose in &poses {
                    commands.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(mat.clone()),
                        *pose * local,
                    ));
                }
            };
            for (mesh, mat) in rest_parts(&body, loader.meshes, &skin)? {
                let mesh = loader.meshes.add(mesh);
                for pose in &poses {
                    commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), *pose));
                }
            }
            if record.hair_style != 0 {
                let style = exa_character::look::hair_entry(record.hair_style, &hair)
                    .ok_or("missing hair entry")?;
                let hair = loader
                    .smoothed_model(PackKind::CharExt, style)
                    .ok_or("missing hair style")?;
                let maps = if p.wavy {
                    Some(
                        exa_character::hair::alternate_maps(loader)
                            .ok_or("missing wavy hair maps")?,
                    )
                } else {
                    None
                };
                let mut transforms = vec![head; hair.nodes.len()];
                let mut kept = vec![false; hair.nodes.len()];
                for (i, node) in hair.nodes.iter().enumerate() {
                    if let Some(parent) = node.parent {
                        transforms[i] = transforms[parent] * node.transform;
                        kept[i] = kept[parent];
                    } else {
                        kept[i] = exa_character::look::hair_root_kept(&node.name, false);
                    }
                    if !kept[i] {
                        continue;
                    }
                    for (mesh, handle) in &node.parts {
                        let mut mat = loader
                            .materials
                            .get(handle)
                            .ok_or("missing hair material")?
                            .clone();
                        exa_character::hair::tint_hair(&mut mat, p.hair_colour, 0.0, p.wavy);
                        if let Some(pigment) = pigment {
                            mat.params.subsurface = pigment.coefficients();
                        }
                        if let Some([d, n, g]) = &maps {
                            mat.diffuse_map = Some(d.clone());
                            mat.normal_map = Some(n.clone());
                            mat.gloss_map = Some(g.clone());
                        }
                        let handle = loader.materials.add(mat);
                        draw(commands, loader, mesh, &handle, transforms[i]);
                    }
                }
            }
        }
        Ok(())
    }

    /// The continuous transfer surface is the reference garments fit to.
    /// Render by position ID so UV islands never split the mannequin normals.
    fn spawn_base(
        &self,
        commands: &mut Commands,
        loader: &mut ModelLoader,
        width: f32,
        total: f32,
    ) -> Result<(), &'static str> {
        use exa_formats::{
            morph,
            rfc::{NodeBody, Scene},
        };
        let scene = loader
            .game
            .pack(PackKind::Resource)
            .and_then(|pack| pack.get("humanmorph.rfc"))
            .and_then(|bytes| Scene::parse(bytes).ok())
            .ok_or("missing human morph surface")?;
        let (node, frame) = scene
            .nodes
            .iter()
            .zip(morph::model_frames(&scene))
            .find(|(node, _)| node.morph.is_some())
            .ok_or("missing morph node")?;
        let NodeBody::Mesh(source) = &node.body else {
            return Err("missing morph geometry");
        };
        let set = node
            .morph
            .as_ref()
            .and_then(|m| m.as_ref().ok())
            .ok_or("invalid morph set")?;
        let indices = source
            .indices
            .iter()
            .map(|&i| {
                source
                    .position_ids
                    .get(i as usize)
                    .copied()
                    .filter(|&j| (j as usize) < set.base.len())
            })
            .collect::<Option<Vec<_>>>()
            .ok_or("invalid morph triangles")?;
        if indices.is_empty() || !indices.len().is_multiple_of(3) {
            return Err("incomplete morph surface");
        }
        for (i, p) in self.people.iter().enumerate() {
            let record = crate::human::profile_record(p);
            let shape = Physique::of_record(&record);
            let colour = if self.mode == Mode::Base {
                Color::srgb(0.28, 0.36, 0.40)
            } else {
                let [r, g, b] = exa_assets::human_skin::tone_colour(record.skin);
                Color::srgb(r * 0.80, g * 0.65, b * 0.57)
            };
            let material = loader.materials.add(ExaMaterial::from(colour));
            let mut positions = set.positions(&shape.weights(set.targets.len()));
            for point in &mut positions {
                *point = morph::place(&frame, *point);
            }
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
                .with_inserted_indices(Indices::U32(indices.clone()));
            // In metres, the angle-weighted builder discards small corners
            // around the eyes, fingers and chest (its cutoff is in m⁴).
            mesh.compute_area_weighted_normals();
            let mesh = loader.meshes.add(mesh);
            for pose in pair(
                width * (i as f32 + 0.5) - total * 0.5,
                width,
                false,
                Vec3::ZERO,
            ) {
                commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), pose));
            }
        }
        Ok(())
    }
}

fn pair(x: f32, width: f32, portraits: bool, offset: Vec3) -> [Transform; 2] {
    let shifts = if portraits {
        [-0.25, 0.25]
    } else {
        [-0.145, 0.32]
    };
    std::array::from_fn(|i| {
        Transform::from_xyz(x + width * shifts[i], 0.0, 0.0).with_rotation(Quat::from_rotation_y(
            i as f32 * std::f32::consts::FRAC_PI_2,
        )) * Transform::from_translation(offset)
    })
}

/// Share gameplay's seam smoothing and use one material for the whole skin.
fn rest_parts(
    body: &Model,
    meshes: &Assets<Mesh>,
    skin: &Handle<ExaMaterial>,
) -> Result<Vec<(Mesh, Handle<ExaMaterial>)>, &'static str> {
    let mut parts = Vec::new();
    for (node, frame) in body
        .nodes
        .iter()
        .zip(exa_character::dress::model_frames(body))
    {
        let Some(bone) = exa_formats::rsq::bone_index(&node.name).filter(|b| (1..=18).contains(b))
        else {
            continue;
        };
        for ((mesh, mat), name) in node.parts.iter().zip(&node.part_materials) {
            parts.push(model::DressedPart {
                mesh: meshes.get(mesh).ok_or("missing body part")?,
                frame,
                bone: bone as u32,
                material: name,
                handle: mat.clone(),
                triangle_flags: None,
                cull: 0,
                tag: 0,
            });
        }
    }
    let body = model::merge_dressed(&parts).ok_or("cannot assemble body mesh")?;
    let mut result = Vec::new();
    for (run, original) in body.merged.subobjects.iter().zip(body.materials) {
        let Some(mut mesh) = model::run_mesh(&body.merged, run) else {
            continue;
        };
        mesh.remove_attribute(Mesh::ATTRIBUTE_JOINT_INDEX);
        mesh.remove_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT);
        if !exa_assets::human_skin::is_race_skin(model::BODY_MODEL, &run.material) {
            result.push((mesh, original));
            continue;
        }
        result.push((mesh, skin.clone()));
    }
    if !result.iter().any(|(_, mat)| mat == skin) {
        return Err("missing skin run");
    }
    Ok(result)
}

fn frames(model: &Model) -> [Transform; 19] {
    let mut frames = [Transform::IDENTITY; 19];
    for (node, frame) in model
        .nodes
        .iter()
        .zip(exa_character::dress::model_frames(model))
    {
        if let Some(bone) =
            exa_formats::rsq::bone_index(&node.name).filter(|b| (1..=18).contains(b))
        {
            frames[bone] = model::transform_from_rows(&frame);
        }
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_skin_keeps_one_material_and_shared_torso_normals() {
        let Some(dir) = std::env::var_os("EXANIMA_DIR") else {
            return;
        };
        let game = exa_assets::GameData::open(dir).unwrap();
        let mut meshes = Assets::default();
        let mut materials = Assets::default();
        let skin = materials.add(ExaMaterial::default());
        let mut loader = ModelLoader {
            game: &game,
            cache: &mut default(),
            meshes: &mut meshes,
            materials: &mut materials,
            images: &mut default(),
            bc_supported: false,
        };
        for female in [false, true] {
            let shape = Physique {
                build: [0.7, 0.2],
                age: 0.8,
                female,
                ..Physique::NEUTRAL
            };
            let morph = BodyMorph::of_model(model::BODY_MODEL, shape);
            let body = loader
                .morphed_model(PackKind::Resource, model::BODY_MODEL, Some(&morph))
                .unwrap();
            let runs = rest_parts(&body, loader.meshes, &skin).unwrap();
            let mut skins = runs.iter().filter(|(_, mat)| *mat == skin);
            let (mesh, _) = skins.next().unwrap();
            assert!(skins.next().is_none());
            let data = |attr| mesh.attribute(attr).unwrap().as_float3().unwrap();
            let positions = data(Mesh::ATTRIBUTE_POSITION);
            let normals = data(Mesh::ATTRIBUTE_NORMAL);
            let f = frames(&body);
            let mut seams = HashMap::new();
            let mut pairs = 0;
            for (p, n) in positions.iter().zip(normals) {
                // Front of the waist and lower ribs, away from armpits and arms.
                if p[1] < f[1].translation.y
                    || p[1] > f[9].translation.y + 0.07
                    || p[0].abs() > 0.1
                    || p[2] <= 0.05
                {
                    continue;
                }
                if let Some(other) = seams.insert(p.map(|x| (x * 10000.).round() as i32), *n) {
                    assert_eq!(*n, other);
                    pairs += 1;
                }
            }
            assert!(pairs >= 6, "found {pairs} shared torso vertices");
            let total: usize = body
                .nodes
                .iter()
                .flat_map(|node| node.parts.iter().zip(&node.part_materials))
                .filter(|(_, name)| exa_assets::human_skin::is_race_skin(model::BODY_MODEL, name))
                .map(|((h, _), _)| loader.meshes.get(h).unwrap().indices().unwrap().len())
                .sum();
            assert_eq!(total, mesh.indices().unwrap().len());
        }
    }
}
