//! Optional procedural face controls. Distances are in the local head frame
//! in metres. The eye group anchors the fields after height and body morphs.
//! These are Exarust controls, independent of the saved face words.

use bevy::math::Vec3;
use exa_formats::rfc::{Mesh, NodeBody, Scene};

pub use exa_human::FaceShape;

fn eyes(mesh: &Mesh) -> Option<Vec3> {
    let g = mesh
        .groups
        .iter()
        .find(|g| g.material.eq_ignore_ascii_case("eyehuman"))?;
    let start = g.first_index as usize;
    let indices = mesh
        .indices
        .get(start..start.checked_add(g.index_count as usize)?)?;
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for &i in indices {
        let p = Vec3::from(*mesh.positions.get(i as usize)?);
        min = min.min(p);
        max = max.max(p);
    }
    let centre = (min + max) * 0.5;
    centre.is_finite().then_some(centre)
}

pub(crate) fn apply(shape: FaceShape, scene: &mut Scene) {
    if shape == FaceShape::default() {
        return;
    }
    for node in &mut scene.nodes {
        if !node.name.eq_ignore_ascii_case("10Head") {
            continue;
        }
        let NodeBody::Mesh(mesh) = &mut node.body else {
            continue;
        };
        let Some(eye) = eyes(mesh) else {
            continue;
        };
        for p in &mut mesh.positions {
            *p = shape.deform(*p, eye.to_array());
        }
        mesh.recompute_normals();
        let b = mesh.bounds();
        node.bounds_centre = b.centre;
        node.bounds_half_extents = b.half_extents;
        node.bounds_radius = b.radius;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_repeatable_symmetric_and_preserves_neck_and_scalp() {
        let eye = Vec3::new(0.0, 0.096, 0.11);
        let face = FaceShape::seeded(549);
        assert_eq!(face, FaceShape::seeded(549));
        assert_ne!(face, FaceShape::seeded(550));
        for p in [
            Vec3::ZERO,
            Vec3::new(0.0, 0.2, 0.1),
            Vec3::new(0.03, -0.05, 0.12),
        ] {
            assert_eq!(face.deform(p.to_array(), eye.to_array()), p.to_array());
        }
        let point = Vec3::new(0.045, 0.027, 0.11);
        let mirror = |v: Vec3| Vec3::new(-v.x, v.y, v.z);
        let changed = Vec3::from(face.deform(point.to_array(), eye.to_array()));
        assert_ne!(changed, point);
        assert_eq!(
            mirror(changed).to_array(),
            face.deform(mirror(point).to_array(), eye.to_array())
        );
        assert_eq!(
            FaceShape::default().deform(point.to_array(), eye.to_array()),
            point.to_array()
        );
    }

    #[test]
    fn installed_face_variants_keep_the_bones_and_vertex_indices() {
        let Some(dir) = std::env::var_os("EXANIMA_DIR") else {
            return;
        };
        let game = crate::GameData::open(dir).unwrap();
        let base = Scene::parse(
            game.pack(crate::PackKind::Resource)
                .unwrap()
                .get(crate::model::BODY_MODEL)
                .unwrap(),
        )
        .unwrap();
        for sign in [-1.0, 1.0] {
            let mut scene = base.clone();
            apply(FaceShape::from_controls([sign; 6]), &mut scene);
            let mut changed = Vec::new();
            for (a, b) in base.nodes.iter().zip(&scene.nodes) {
                assert_eq!(a.transform, b.transform);
                if let (NodeBody::Mesh(m), NodeBody::Mesh(n)) = (&a.body, &b.body) {
                    assert_eq!(m.indices, n.indices);
                    assert_eq!(m.uvs, n.uvs);
                    if m.positions != n.positions {
                        changed.push(a.name.as_str());
                    }
                    for (&p, &q) in m.positions.iter().zip(&n.positions) {
                        assert!(Vec3::from(p).distance(Vec3::from(q)) < 0.012);
                    }
                }
            }
            assert_eq!(changed, ["10Head"]);
        }
    }
}
