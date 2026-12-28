//! Tests of the morph sets, the physique weights and the transfer.
//! (Included from morph.rs: `#[path = "morph_test.rs"] mod tests;`)

use super::*;

fn bytes(i: &[i32], f: &[f32]) -> Vec<u8> {
    let mut b: Vec<u8> = i.iter().flat_map(|x| x.to_le_bytes()).collect();
    b.extend(f.iter().flat_map(|x| x.to_le_bytes()));
    b
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

fn close3(a: Vec3, b: Vec3) -> bool {
    (0..3).all(|k| close(a[k], b[k]))
}

/// Two landmarks, three positions, then the target count and two targets.
fn payload() -> Vec<u8> {
    let mut b = bytes(&[2], &[0.0, 0.0, 0.0, -9.07, -8.46, 3.5]);
    b.extend(bytes(&[], &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]));
    b.extend(bytes(&[2], &[]));
    for t in 0..2 {
        let v = t as f32 + 1.0;
        b.extend(bytes(&[], &[v; 6]));
        b.extend(bytes(&[], &[-v; 9]));
    }
    b
}

#[test]
fn a_set_decodes_in_metres() {
    let set = MorphSet::parse(&payload(), 3).unwrap();
    assert_eq!(set.landmarks.len(), 2);
    assert!(close3(set.landmarks[1], [-0.0907, -0.0846, 0.035]));
    assert!(close3(set.base[2], [0.07, 0.08, 0.09]));
    assert_eq!(set.targets.len(), 2);
    assert!(close3(set.targets[1].landmarks[0], [0.02; 3]));
    assert!(close3(set.targets[0].positions[2], [-0.01; 3]));
    // Trailing bytes are left alone.
    let mut longer = payload();
    longer.extend([0u8; 7]);
    assert_eq!(MorphSet::parse(&longer, 3).unwrap(), set);
    // At weights 1 and ½: base − 1 cm − 1 cm.
    let p = set.positions(&[1.0, 0.5]);
    assert!(close3(p[0], [-0.01, 0.0, 0.01]));
}

#[test]
fn malformed_sets_are_errors() {
    let b = payload();
    for cut in [0, 3, 10, b.len() - 1] {
        assert!(MorphSet::parse(&b[..cut], 3).is_err(), "cut at {cut}");
    }
    // More positions than the payload holds.
    assert!(MorphSet::parse(&b, 400).is_err());
    // Negative counts.
    assert!(MorphSet::parse(&bytes(&[-1], &[]), 0).is_err());
    let mut neg = bytes(&[0], &[]);
    neg.extend(bytes(&[-3], &[]));
    assert!(MorphSet::parse(&neg, 0).is_err());
    // A huge target count over a short payload.
    let mut huge = bytes(&[0], &[]);
    huge.extend(bytes(&[i32::MAX], &[]));
    assert!(MorphSet::parse(&huge, 1).is_err());
}

#[test]
fn the_smallest_weight_is_the_originals() {
    assert!((MIN_WEIGHT - 1.192e-7).abs() < 1e-10, "{MIN_WEIGHT}");
    assert!(!morphs(&[0.0, 1e-7, -1e-7]));
    assert!(morphs(&[0.0, 2e-7]));
}

#[test]
fn the_neutral_physique_weighs_nothing() {
    let w = Physique::NEUTRAL.weights(TARGETS);
    assert_eq!(w, vec![0.0; TARGETS]);
    assert!(!morphs(&w));
}

#[test]
fn a_new_record_takes_the_fourth_corner() {
    // Physique (0, 0): x stays 0 (only positive x is adjusted), y′ = 1.
    let w = Physique::of_record(&CharacterRecord::default()).weights(TARGETS);
    let mut want = vec![0.0; TARGETS];
    want[3] = 1.0;
    assert_eq!(w, want);
}

#[test]
fn a_broad_old_feral_woman() {
    // x 0.8 → 0.74 → 0.691 (height ½) → 0.6285 (feral ½); y′ 0.7, u 0.257.
    let p = Physique {
        build: [0.8, 0.3],
        height: 0.5,
        age: 0.5,
        feral: 0.5,
        female: true,
    };
    let w = p.weights(TARGETS);
    let want = [
        0.0, 0.212025, 0.61005, 0.0, 0.526094, 1.0, 0.1875, 0.0, 0.0, 0.0, 0.5,
    ];
    for (i, (a, b)) in w.iter().zip(want).enumerate() {
        assert!((a - b).abs() < 1e-5, "w{i}: {a} vs {b}");
    }
}

#[test]
fn a_slight_tall_young_man() {
    // x 0.2 → 0.25 (height −0.4); y′ 0.4, u ½.
    let p = Physique {
        build: [0.2, 0.6],
        height: -0.4,
        age: 0.0,
        feral: 0.0,
        female: false,
    };
    let w = p.weights(TARGETS);
    let want = [0.3, 0.0, 0.2, 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.4];
    for (i, (a, b)) in w.iter().zip(want).enumerate() {
        assert!((a - b).abs() < 1e-6, "w{i}: {a} vs {b}");
    }
}

#[test]
fn the_feral_level_pulls_past_the_corner() {
    // Physique (0, 1), feral 1: x = −¼, u = −½: w0 = 1.5, and w4 = ½.
    let p = Physique {
        build: [0.0, 1.0],
        height: 0.0,
        age: 0.0,
        feral: 1.0,
        female: false,
    };
    let w = p.weights(TARGETS);
    assert!(close(w[0], 1.5) && close(w[AGE], 0.5), "{w:?}");
    assert!(w[1..AGE].iter().all(|&v| v == 0.0), "{w:?}");
}

#[test]
fn physique_values_are_kept_in_range() {
    let wild = Physique {
        build: [f32::NAN, 7.0],
        ..Physique::NEUTRAL
    };
    // NaN reads as 0, 7 as 1: x 0, y′ 0 → all on the first corner.
    let mut want = vec![0.0; TARGETS];
    want[0] = 1.0;
    assert_eq!(wild.weights(TARGETS), want);
    // A record's height, age and feral level are clamped by the builder.
    let r = CharacterRecord {
        height: 3.0,
        age: -1.0,
        feral: 2.0,
        ..CharacterRecord::default()
    };
    let p = Physique::of_record(&r);
    assert_eq!((p.height, p.age, p.feral), (1.0, 0.0, 1.0));
}

#[test]
fn small_sets_take_only_their_targets() {
    let r = CharacterRecord::default();
    // The picker writes only into a set of more than three targets.
    assert_eq!(Physique::of_record(&r).weights(3), vec![0.0; 3]);
    assert_eq!(Physique::of_record(&r).weights(0), Vec::<f32>::new());
    let tall = Physique {
        height: -1.0,
        ..Physique::NEUTRAL
    };
    assert_eq!(tall.weights(TARGETS)[HEIGHT], -1.0);
    assert_eq!(tall.weights(HEIGHT).len(), HEIGHT);
}

const IDENTITY: Frame = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]];

/// A mesh whose vertices are its position elements.
fn mesh(positions: &[Vec3], triangles: &[[u32; 3]]) -> Mesh {
    Mesh {
        positions: positions.to_vec(),
        normals: vec![[0.0, 1.0, 0.0]; positions.len()],
        position_ids: (0..positions.len() as u32).collect(),
        position_count: positions.len(),
        smoothing: (0..positions.len() as u32).collect(),
        indices: triangles.iter().flatten().copied().collect(),
        ..Mesh::default()
    }
}

/// A flat square body, 1 m a side at y = 0 in its space, placed 1 m up:
/// target 0 lifts every position 2 cm and landmark 0 1 cm; target 1 moves
/// corner 0 10 cm along x.
fn square_body() -> MorphBody {
    let base = vec![
        [-0.5, 0.0, -0.5],
        [0.5, 0.0, -0.5],
        [0.5, 0.0, 0.5],
        [-0.5, 0.0, 0.5],
    ];
    let set = MorphSet {
        landmarks: vec![[0.0; 3], [0.0, 1.0, 0.0]],
        base: base.clone(),
        targets: vec![
            MorphTarget {
                landmarks: vec![[0.0, 0.01, 0.0], [0.0, 0.05, 0.0]],
                positions: vec![[0.0, 0.02, 0.0]; 4],
            },
            MorphTarget {
                landmarks: vec![[0.0; 3]; 2],
                positions: vec![[0.1, 0.0, 0.0], [0.0; 3], [0.0; 3], [0.0; 3]],
            },
        ],
    };
    let mut frame = IDENTITY;
    frame[3] = [0.0, 1.0, 0.0];
    MorphBody::new(set, &mesh(&base, &[[0, 1, 2], [0, 2, 3]]), frame).unwrap()
}

#[test]
fn landmarks_are_found_from_the_bodys_place() {
    let body = square_body();
    // The landmarks sit 1 m up in the model's space.
    assert_eq!(body.nearest_landmark([0.0, 1.1, 0.0]), Some(0));
    assert_eq!(body.nearest_landmark([0.0, 1.6, 0.0]), Some(1));
    // A set without landmarks has none to give.
    let mut empty = square_body();
    empty.set.landmarks.clear();
    assert_eq!(empty.nearest_landmark([0.0; 3]), None);
}

#[test]
fn a_body_must_match_its_mesh() {
    let body = square_body();
    let short = mesh(&body.set.base[..3], &[[0, 1, 2]]);
    assert!(MorphBody::new(body.set.clone(), &short, IDENTITY).is_none());
}

#[test]
fn parts_follow_the_nearest_surface() {
    let body = square_body();
    // In the part's space (placed 1.02 m up): elements 0 and 3 5 cm above
    // the body, element 1 30 cm above (beyond the reach) beside them, and a
    // triangle 50 cm up that no element near the body touches.
    let part = mesh(
        &[
            [0.2, 0.03, 0.1],
            [0.2, 0.28, 0.1],
            [0.0; 3],
            [0.25, 0.03, 0.1],
            [0.0, 0.48, 0.0],
            [0.1, 0.48, 0.0],
            [0.0, 0.48, 0.1],
        ],
        &[[0, 1, 3], [4, 5, 6]],
    );
    let mut frame = IDENTITY;
    frame[3] = [0.0, 1.02, 0.0];
    let m = body.transfer(&part, &frame);
    // The origin moves with landmark 0.
    assert!(close3(m.origin[0], [0.0, 0.01, 0.0]));
    assert!(close3(m.origin[1], [0.0; 3]));
    let lift = |t: usize, e: usize| m.positions[t][e];
    // On the body: its 2 cm less the landmark's 1 cm.
    assert!(close3(lift(0, 0), [0.0, 0.01, 0.0]));
    assert!(close3(lift(0, 3), [0.0, 0.01, 0.0]));
    // Away from it: its only neighbour (the next corner, element 3).
    assert!(close3(lift(0, 1), lift(0, 3)));
    // Element 2 sits at the part's origin, 2 cm above the body: matched.
    assert!(close3(lift(0, 2), [0.0, 0.01, 0.0]));
    // Never reached: it stays put while the origin rises.
    assert!(close3(lift(0, 4), [0.0, -0.01, 0.0]));
    // Target 1: element 0 lies over (0.2, 0.1), 0.3 of corner 0.
    assert!(close3(lift(1, 0), [0.03, 0.0, 0.0]), "{:?}", lift(1, 0));
    // At weights ½ and 1, from the part's own base.
    let base = element_positions(&part);
    let (origin, moved) = m.apply(frame[3], &base, &[0.5, 1.0]);
    assert!(close3(origin, [0.0, 1.025, 0.0]));
    assert!(close3(moved[0], [0.23, 0.035, 0.1]));
    // Weights below the smallest leave everything.
    let (origin, moved) = m.apply(frame[3], &base, &[1e-8, -1e-8]);
    assert_eq!(origin, frame[3]);
    assert_eq!(moved, base);
}

/// The apply adds each target's offsets to the base in target order, as
/// the original does in place, rather than summing the offsets first:
/// `(1 + 2⁻²⁴) + 2⁻²⁴` rounds back to 1 twice, while `1 + (2⁻²⁴ + 2⁻²⁴)`
/// is the next float up. A NaN weight is applied, as there.
#[test]
fn the_apply_adds_each_target_to_the_base_in_turn() {
    let tiny = f32::EPSILON / 2.0;
    let m = PartMorph {
        origin: vec![[tiny, 0.0, 0.0], [tiny, 0.0, 0.0]],
        positions: vec![vec![[tiny, 0.0, 0.0]], vec![[tiny, 0.0, 0.0]]],
        skin: None,
    };
    let (origin, moved) = m.apply([1.0, 0.0, 0.0], &[[1.0, 0.0, 0.0]], &[1.0, 1.0]);
    assert_eq!(origin[0], 1.0);
    assert_eq!(moved[0][0], 1.0);
    assert!(1.0 + (tiny + tiny) > 1.0);
    let (origin, moved) = m.apply([1.0, 0.0, 0.0], &[[1.0, 0.0, 0.0]], &[f32::NAN, 0.0]);
    assert!(origin[0].is_nan() && moved[0][0].is_nan());
}

#[test]
fn offsets_are_taken_into_the_parts_frame() {
    let body = square_body();
    let part = mesh(
        &[[0.0, 0.0, 0.0], [0.1, 0.0, 0.0], [0.0, 0.0, 0.1]],
        &[[0, 1, 2]],
    );
    // Turned a quarter about z: the part's x is the model's y.
    let frame = [
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.05, 0.0],
    ];
    let m = body.transfer(&part, &frame);
    // Element 0 lies 5 cm above the body: the 2 cm lift less the
    // landmark's 1 cm, along the model's y, is along the part's x.
    let d = m.positions[0][0];
    assert!(close3(d, [0.01, 0.0, 0.0]), "{d:?}");
}

#[test]
fn normals_follow_the_new_shape() {
    let mut m = mesh(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]], &[[0, 1, 2]]);
    m.recompute_normals();
    assert!(close3(m.normals[0], [0.0, 1.0, 0.0]));
    // Tipped up along x, the face turns toward −x.
    morph_mesh(&mut m, &[[0.0; 3], [1.0, 1.0, 0.0], [0.0, 0.0, -1.0]]);
    let n = m.normals[0];
    assert!(close3(n, [-0.70710677, 0.70710677, 0.0]), "{n:?}");
    // A mesh with stray indices or keys never panics.
    let mut bad = mesh(&[[0.0; 3]], &[[0, 4, 9]]);
    bad.smoothing.clear();
    bad.position_ids.clear();
    bad.recompute_normals();
    assert_eq!(bad.normals, vec![[0.0, 1.0, 0.0]]);
}

fn node(name: &str, parent: Option<usize>, transform: Frame, body: NodeBody) -> Node {
    Node {
        kind: crate::rfc::NODE_MESH,
        name: name.into(),
        flags: 0,
        flags2: 0,
        parent,
        transform,
        bounds_centre: [0.0; 3],
        bounds_half_extents: [0.0; 3],
        bounds_radius: 0.0,
        rigid_body: None,
        cloth_marker: false,
        key_tracks: Vec::new(),
        morph: None,
        instance: None,
        unknown_sub_chunks: Vec::new(),
        body,
    }
}

fn scene(nodes: Vec<Node>) -> Scene {
    Scene {
        version: 0,
        nodes,
        materials: Vec::new(),
        grid: None,
        props: Vec::new(),
        environment: None,
        characters: None,
        local_items: Vec::new(),
        local_records: Vec::new(),
        local_database: None,
        local_strings: None,
        local_string_error: None,
        placed_objects: Vec::new(),
        unknown_chunks: Vec::new(),
        level_errors: Vec::new(),
    }
}

#[test]
fn frames_compose_down_the_tree() {
    let turned = [
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
    ];
    let mut child = IDENTITY;
    child[3] = [0.1, 0.0, 0.0];
    let s = scene(vec![
        node("root", None, turned, NodeBody::NotMesh),
        node("child", Some(1), child, NodeBody::NotMesh),
        // Its own parent: a loop is cut.
        node("loop", Some(3), IDENTITY, NodeBody::NotMesh),
    ]);
    let f = model_frames(&s);
    // The child's 10 cm along the root's x is 10 cm up.
    assert!(close3(f[1][3], [0.0, 1.1, 0.0]));
    assert!(close3(f[1][0], [0.0, 1.0, 0.0]));
    assert_eq!(f[2], IDENTITY);
    assert!(close3(unplace(&f[1], [0.0, 1.1, 0.0]), [0.0; 3]));
}

#[test]
fn morphed_origins_move_the_joints() {
    let quad = |y: f32| {
        NodeBody::Mesh(Box::new(mesh(
            &[[0.0, y, 0.0], [0.1, y, 0.0], [0.0, y, -0.1]],
            &[[0, 1, 2]],
        )))
    };
    let turned = [
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
    ];
    let mut local = IDENTITY;
    local[3] = [0.2, 0.0, 0.0];
    let mut s = scene(vec![
        node("pelvis", None, turned, quad(0.0)),
        node("thigh", Some(1), local, quad(0.0)),
        node("plain", Some(1), local, NodeBody::NotMesh),
        node("under plain", Some(3), local, quad(0.0)),
    ]);
    let part = |origin: Vec3| PartMorph {
        origin: vec![origin],
        positions: vec![vec![[0.0, 0.05, 0.0], [0.0; 3], [0.0; 3]]],
        skin: None,
    };
    let parts = vec![
        Some(part([0.0, 0.1, 0.0])),
        Some(part([0.03, 0.0, 0.0])),
        None,
        Some(part([0.0, 0.5, 0.0])),
    ];
    morph_scene(&mut s, &parts, &[1.0]);
    // The root's origin rises 10 cm.
    assert!(close3(s.nodes[0].transform[3], [0.0, 1.1, 0.0]));
    // The thigh: model origin (0, 1.2, 0) + (0.03, 0, 0) against the
    // pelvis at (0, 1.1, 0): 0.1 m along the pelvis's x (the model's y),
    // 0.03 m along its −y.
    let t = s.nodes[1].transform[3];
    assert!(close3(t, [0.1, -0.03, 0.0]), "{t:?}");
    // A node that is not morphed ends the walk: the node under it keeps
    // its translation though its mesh is morphed.
    assert_eq!(s.nodes[3].transform[3], local[3]);
    let NodeBody::Mesh(m) = &s.nodes[3].body else {
        panic!()
    };
    assert!(close(m.positions[0][1], 0.05));
    // The moved vertex turned the normals and stretched the box.
    let NodeBody::Mesh(m) = &s.nodes[0].body else {
        panic!()
    };
    assert!(m.normals[0][0] > 0.0, "{:?}", m.normals[0]);
    let n = &s.nodes[0];
    assert!(close3(n.bounds_centre, [0.05, 0.025, -0.05]));
    assert!(close3(n.bounds_half_extents, [0.05, 0.025, 0.05]));
    assert!(close(
        n.bounds_radius,
        (0.05f32 * 0.05 * 2.0 + 0.025 * 0.025).sqrt()
    ));
}

/// The installed game's packs, when `EXANIMA_DIR` (or `.env`) names them.
fn game() -> Option<exa_rpk::GameData> {
    exa_rpk::GameData::open(exa_rpk::locate_install(None)?).ok()
}

/// Every `*morph.rfc` in `Resource.rpk`: its first morphed node, its mesh
/// and its frame.
fn shipped_sets(game: &exa_rpk::GameData) -> Vec<(String, Scene)> {
    let pack = game.pack(exa_rpk::PackKind::Resource).unwrap();
    pack.entries()
        .iter()
        .filter(|e| e.name.to_ascii_lowercase().ends_with("morph.rfc"))
        .map(|e| {
            (
                e.name.clone(),
                Scene::parse(pack.bytes(e)).expect("morph file decodes"),
            )
        })
        .collect()
}

#[test]
fn shipped_morph_sets() {
    let Some(game) = game() else {
        return;
    };
    let sets = shipped_sets(&game);
    let names: Vec<&str> = sets.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    for (name, scene) in &sets {
        let carriers: Vec<&Node> = scene.nodes.iter().filter(|n| n.morph.is_some()).collect();
        assert_eq!(carriers.len(), 1, "{name}");
        // The carrier is the file's first root: the original's race loader
        // takes it directly and never reaches its fallbacks (a child
        // carrying the set, or the numbered target meshes).
        assert!(
            scene.nodes[0].morph.is_some() && scene.nodes[0].parent.is_none(),
            "{name}"
        );
        let node = carriers[0];
        let set = node.morph.as_ref().unwrap().as_ref().expect("decodes");
        let NodeBody::Mesh(mesh) = &node.body else {
            panic!("{name}: not a mesh")
        };
        assert_eq!(
            (set.landmarks.len(), set.base.len(), set.targets.len()),
            (18, 2286, TARGETS),
            "{name}"
        );
        assert_eq!(mesh.position_count, set.base.len(), "{name}");
        // Landmark 1 is the right hip, (−9.07, −8.46, 3.50) cm.
        let hip = set.landmarks[1].map(|v| v * 100.0);
        let want = [-9.07, -8.46, 3.50];
        assert!(
            (0..3).all(|k| (hip[k] - want[k]).abs() < 0.005),
            "{name}: {hip:?}"
        );
        // The height target brings the body down onto its feet: the pelvis
        // 11.2 cm (the standing pelvis drops 11.25 cm per unit of height),
        // the knees 6.2, the head 13.6, the feet (landmarks 3 and 6) not at
        // all, every other joint 10–15 cm.
        let height = &set.targets[HEIGHT];
        let drops: Vec<f32> = height.landmarks.iter().map(|d| d[1] * 100.0).collect();
        assert!((drops[0] + 11.20).abs() < 0.01, "{drops:?}");
        assert!((drops[2] + 6.21).abs() < 0.01 && (drops[9] + 13.59).abs() < 0.01);
        for (i, d) in drops.iter().enumerate() {
            match i {
                3 | 6 => assert!(d.abs() < 0.001, "{i}: {d}"),
                2 | 5 => assert!((d + 6.21).abs() < 0.01, "{i}: {d}"),
                _ => assert!((-15.0..-10.0).contains(d), "{i}: {d}"),
            }
        }
        let body = MorphBody::of_scene(scene).expect("a morph body");
        assert_eq!(body.set.base.len(), 2286);
    }
}

#[test]
fn human_face_normals_survive_small_triangles() {
    let Some(game) = game() else { return };
    let pack = game.pack(exa_rpk::PackKind::Resource).unwrap();
    let base = Scene::parse(pack.get("humanbase.rfc").unwrap()).unwrap();
    let body =
        MorphBody::of_scene(&Scene::parse(pack.get("humanmorph.rfc").unwrap()).unwrap()).unwrap();
    let frames = model_frames(&base);
    let index = base
        .nodes
        .iter()
        .position(|node| node.name == "10Head")
        .unwrap();
    let NodeBody::Mesh(head) = &base.nodes[index].body else {
        panic!("missing head mesh")
    };
    let part = body.transfer(head, &frames[index]);
    let mut broken = 0;
    for female in [false, true] {
        for build in [[0.5, 1.0], [0.3, 0.2], [1.0, 0.0]] {
            let p = Physique {
                female,
                build,
                ..Physique::NEUTRAL
            };
            let mut mesh = head.clone();
            let (_, points) = part.apply(
                frames[index][3],
                &element_positions(head),
                &p.weights(TARGETS),
            );
            morph_mesh(&mut mesh, &points);
            let up = mesh
                .normals
                .iter()
                .filter(|n| **n == [0.0, 1.0, 0.0])
                .count();
            eprintln!(
                "{p:?}: {up} of {} head normals exactly +Y",
                mesh.normals.len()
            );
            broken += up;
        }
    }
    assert_eq!(broken, 0);
}

#[test]
fn shipped_parts_take_the_morphs() {
    let Some(game) = game() else {
        return;
    };
    let sets = shipped_sets(&game);
    let (_, morph) = sets
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case("humanmorph.rfc"))
        .unwrap();
    let body = MorphBody::of_scene(morph).unwrap();
    let pack = game.pack(exa_rpk::PackKind::Resource).unwrap();
    let base = Scene::parse(pack.get("humanbase.rfc").unwrap()).unwrap();
    let frames = model_frames(&base);
    let mut parts = 0;
    for (i, node) in base.nodes.iter().enumerate() {
        let NodeBody::Mesh(mesh) = &node.body else {
            continue;
        };
        parts += 1;
        let bone = crate::rsq::bone_index(&node.name).expect("a body part");
        // Each part's origin is its own landmark.
        assert_eq!(
            body.nearest_landmark(frames[i][3]),
            Some(bone - 1),
            "{}",
            node.name
        );
        // Every element of every part has the body's surface within reach.
        let elements = element_positions(mesh);
        assert!(elements.iter().all(|&p| {
            let q = unplace(&body.frame, place(&frames[i], p));
            body.nearest_surface(q).is_some()
        }));
        let m = body.transfer(mesh, &frames[i]);
        assert_eq!(m.positions.len(), TARGETS);
        assert!(
            m.positions
                .iter()
                .flatten()
                .flatten()
                .all(|v| v.is_finite())
        );
        // The height target takes the parts down with their landmarks: the
        // pelvis 11.20 cm, the right thigh 11.92 cm and 1.50 cm inward.
        let o = m.origin[HEIGHT].map(|v| v * 100.0);
        match node.name.as_str() {
            "01Pelvis" => assert!((o[1] + 11.196).abs() < 0.01, "{o:?}"),
            "02RULeg" => assert!((o[0] - 1.499).abs() < 0.01 && (o[1] + 11.920).abs() < 0.01),
            "04RFoot" => assert!(o[1].abs() < 0.01, "{o:?}"),
            _ => {}
        }
    }
    assert_eq!(parts, 18);
    // The body stands where the base body's pelvis does, unturned.
    assert!((frames[0][3][1] * 100.0 - 102.98).abs() < 0.01);
    assert!(close3(body.frame[3], frames[0][3]) && close3(body.frame[0], [1.0, 0.0, 0.0]));
}

#[test]
fn far_flung_sets_never_panic() {
    // Targets of no landmarks and no positions hold nothing: a huge count
    // of them is an error at once, not two billion empty targets.
    let mut nothing = bytes(&[0], &[]);
    nothing.extend(bytes(&[i32::MAX], &[]));
    assert!(MorphSet::parse(&nothing, 0).is_err());
    let mut one = bytes(&[0], &[]);
    one.extend(bytes(&[1], &[]));
    assert!(MorphSet::parse(&one, 0).is_err());
    // A body spanning the float range builds a grid of at most 64 cells a
    // side; a part near it finds no surface and stays put.
    let base = vec![[-3e38, 0.0, 0.0], [3e38, 0.0, 0.0], [0.0, 3e38, 0.0]];
    let set = MorphSet {
        landmarks: vec![[0.0; 3]],
        base: base.clone(),
        targets: vec![MorphTarget {
            landmarks: vec![[0.0; 3]],
            positions: vec![[0.0; 3]; 3],
        }],
    };
    let body = MorphBody::new(set, &mesh(&base, &[[0, 1, 2]]), IDENTITY).unwrap();
    assert_eq!(body.grid.dims, [64, 64, 1]);
    let part = mesh(&[[0.0; 3], [0.1, 0.0, 0.0], [0.0, 0.1, 0.0]], &[[0, 1, 2]]);
    let m = body.transfer(&part, &IDENTITY);
    assert_eq!(m.positions[0], vec![[0.0; 3]; 3]);
}

/// Every garment of `Characters.rpk` taken through the transfer from each
/// race's morph body, in the frame of the base body part its node names (as
/// the character build does): how many position elements end non-finite.
/// The transfer keeps the original's 1/0 weight for a neighbour at the same
/// place, so a garment with such an edge among its elements off the body
/// would come out NaN there; the shipped garments have none.
#[test]
fn shipped_garments_take_finite_morphs() {
    let Some(game) = game() else {
        return;
    };
    let resource = game.pack(exa_rpk::PackKind::Resource).unwrap();
    let characters = game.pack(exa_rpk::PackKind::Characters).unwrap();
    let mut checked = 0;
    let mut off_body = 0;
    for stem in ["human", "ancient"] {
        let Some(morph) = resource
            .get(&format!("{stem}morph.rfc"))
            .and_then(|b| Scene::parse(b).ok())
        else {
            continue;
        };
        let body = MorphBody::of_scene(&morph).expect("a morph body");
        let base = Scene::parse(resource.get(&format!("{stem}base.rfc")).unwrap()).unwrap();
        let base_frames = model_frames(&base);
        let bone_frame = |bone: usize| {
            base.nodes
                .iter()
                .zip(&base_frames)
                .find(|(n, _)| crate::rsq::bone_index(&n.name) == Some(bone))
                .map(|(_, f)| *f)
        };
        for entry in characters.entries() {
            let Ok(scene) = Scene::parse(characters.bytes(entry)) else {
                continue;
            };
            for node in &scene.nodes {
                let NodeBody::Mesh(mesh) = &node.body else {
                    continue;
                };
                let Some(frame) = crate::rsq::bone_index(&node.name)
                    .filter(|b| (1..=18).contains(b))
                    .and_then(bone_frame)
                else {
                    continue;
                };
                let m = body.transfer(mesh, &frame);
                checked += 1;
                let elements = element_positions(mesh);
                off_body += elements
                    .iter()
                    .filter(|&&p| {
                        body.nearest_surface(unplace(&body.frame, place(&frame, p)))
                            .is_none()
                    })
                    .count();
                let bad = (0..elements.len())
                    .filter(|&e| {
                        m.positions
                            .iter()
                            .any(|t| t[e].iter().any(|v| !v.is_finite()))
                    })
                    .count();
                assert_eq!(bad, 0, "{stem}: {} {}", entry.name, node.name);
            }
        }
    }
    eprintln!("garment pieces transferred: {checked}, elements off the body: {off_body}");
    assert!(checked > 100, "{checked}");
}

/// The transfer's weights are the original's plane solve: a point beyond an
/// edge keeps a negative weight (no clamp), the three sum to one, a point
/// above the plane is projected onto it first, and a degenerate triangle's
/// normal is zero.
#[test]
fn transfer_weights_are_solved_on_the_plane() {
    let (a, b, c) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    // The estimate is good to about 12 bits.
    let n = face_normal(a, b, c);
    assert!(
        (0..3).all(|k| (n[k] - [0.0, 0.0, 1.0][k]).abs() < 1e-3),
        "{n:?}"
    );
    let w = plane_barycentric(n, [a, b, c], [0.75, 0.5, 0.0]);
    assert!(w.iter().any(|&v| v < 0.0), "{w:?}");
    assert!(close(w[0] + w[1] + w[2], 1.0));
    let above = plane_barycentric([0.0, 0.0, 1.0], [a, b, c], [0.25, 0.25, 3.0]);
    assert!(close3(above, [0.5, 0.25, 0.25]), "{above:?}");
    assert_eq!(face_normal(a, b, [2.0, 0.0, 0.0]), [0.0; 3]);
}

fn rec(bones: [u32; 4], weights: [f32; 4]) -> SkinWeights {
    SkinWeights { bones, weights }
}

#[test]
fn skin_records_merge_into_four_slots() {
    let mut r = rec([3, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
    merge_skin(&mut r, &rec([3, 5, 0, 7], [0.5, 0.5, 1.0, 1.0]), 2.0);
    // Joint 3 adds, 5 takes the next slot; the source stops at its first
    // joint below 1, so 7 is never read.
    assert_eq!(r.bones, [3, 5, 0, 0]);
    assert_eq!(r.weights, [2.0, 1.0, 0.0, 0.0]);
    // A scale below the smallest weight merges nothing; NaN merges.
    let before = r;
    merge_skin(&mut r, &rec([9, 0, 0, 0], [1.0; 4]), 1e-8);
    merge_skin(&mut r, &rec([9, 0, 0, 0], [1.0; 4]), -1.0);
    assert_eq!(r, before);
    merge_skin(&mut r, &rec([9, 0, 0, 0], [1.0; 4]), f32::NAN);
    assert_eq!(r.bones, [3, 5, 9, 0]);
    assert!(r.weights[2].is_nan());
    // A full record takes no new joint but still adds to the ones it holds.
    let mut full = rec([1, 2, 3, 4], [1.0; 4]);
    merge_skin(&mut full, &rec([6, 4, 0, 0], [1.0, 1.0, 0.0, 0.0]), 1.0);
    assert_eq!(full.bones, [1, 2, 3, 4]);
    assert_eq!(full.weights, [1.0, 1.0, 1.0, 2.0]);
    // An empty slot below the last used one is not refilled.
    let mut gap = rec([0, 2, 0, 0], [0.0, 1.0, 0.0, 0.0]);
    merge_skin(&mut gap, &rec([5, 0, 0, 0], [1.0; 4]), 1.0);
    assert_eq!(gap.bones, [0, 2, 5, 0]);
}

#[test]
fn skin_records_normalise_through_their_last_slot() {
    let mut r = rec([1, 2, 3, 0], [1.0, -1.0, 3.0, 9.0]);
    normalise_skin(&mut r, true);
    assert_eq!(r.weights, [0.25, 0.0, 0.75, 9.0]);
    let mut r = rec([1, 2, 0, 0], [1.0, -0.5, 0.0, 0.0]);
    normalise_skin(&mut r, false);
    assert_eq!(r.weights, [2.0, -1.0, 0.0, 0.0]);
    // No joint: nothing; all weights zero: 1/0 makes NaN.
    let mut none = rec([0; 4], [2.0; 4]);
    normalise_skin(&mut none, true);
    assert_eq!(none.weights, [2.0; 4]);
    let mut zero = rec([4, 0, 0, 0], [0.0; 4]);
    normalise_skin(&mut zero, true);
    assert!(zero.weights[0].is_nan());
}

/// The sorted search returns what a scan of every position in order
/// returns, ties to the first.
#[test]
fn the_nearest_record_is_the_first_of_the_nearest() {
    let positions: Vec<Vec3> = (0..200)
        .map(|i| {
            let f = i as f32;
            [
                ((f * 0.37).sin() * 0.5).round() * 0.1,
                (f * 0.11).cos(),
                (f * 0.07).sin(),
            ]
        })
        .chain([[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [f32::NAN, 0.0, 0.0]])
        .collect();
    let records: Vec<SkinWeights> = (0..positions.len())
        .map(|i| rec([i as u32 + 1, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]))
        .collect();
    let points: Vec<Vec3> = (0..300)
        .map(|i| {
            let f = i as f32;
            [(f * 0.13).sin() * 0.06, (f * 0.29).cos(), (f * 0.05).cos()]
        })
        .chain([[0.0; 3], [f32::NAN, 0.0, 0.0], [1e30, 0.0, 0.0]])
        .collect();
    let got = nearest_skin_records(&points, &positions, &records);
    for (p, g) in points.iter().zip(&got) {
        let mut best = (FAR, 0);
        for (i, q) in positions.iter().enumerate() {
            let d = dist_sq(*p, *q);
            if d < best.0 {
                best = (d, i);
            }
        }
        assert_eq!(g.bones[0], best.1 as u32 + 1, "{p:?}");
    }
    assert!(nearest_skin_records(&[[0.0; 3]], &[], &[]) == vec![NO_SKIN]);
}

/// The square body with a record per corner: corners 0 and 3 on bone 1,
/// corners 1 and 2 on bone 2.
fn skinned_square() -> MorphBody {
    let a = rec([1, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
    let b = rec([2, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
    square_body().with_skin(vec![a, b, b, a]).unwrap()
}

#[test]
fn a_piece_asking_for_the_body_skin_takes_it_through_the_transfer() {
    let body = skinned_square();
    assert!(square_body().with_skin(vec![NO_SKIN]).is_none());
    // In the part's space (placed 1.02 m up, the body at -0.02): element 0
    // over the middle of the body's edge x = 0, element 1 over corner 2,
    // element 2 30 cm up and away (filled from its neighbours), element 3
    // a metre off and alone (never reached).
    let mut part = mesh(
        &[
            [0.0, -0.01, -0.5],
            [0.5, -0.01, 0.5],
            [0.25, 0.3, 0.0],
            [3.0, 1.0, 3.0],
            [3.1, 1.0, 3.0],
            [3.0, 1.0, 3.1],
        ],
        &[[0, 1, 2], [3, 4, 5]],
    );
    let mut frame = IDENTITY;
    frame[3] = [0.0, 1.02, 0.0];
    assert_eq!(body.transfer(&part, &frame).skin, None);
    part.render_flags = BODY_SKIN;
    part.triangle_flags = Some(vec![0, 0]);
    let m = body.transfer(&part, &frame);
    let skin = m.skin.clone().unwrap();
    assert_eq!(skin.len(), 6);
    // Halfway between corners 0 and 1: half each bone.
    assert_eq!(skin[0].bones, [1, 2, 0, 0]);
    assert!(close(skin[0].weights[0], 0.5) && close(skin[0].weights[1], 0.5));
    // On corner 2: bone 2 takes it all (the other corners weigh nothing).
    let on_two: f32 = (0..4)
        .filter(|&k| skin[1].bones[k] == 2)
        .map(|k| skin[1].weights[k])
        .sum();
    assert!(close(on_two, 1.0), "{:?}", skin[1]);
    // Off the body: its neighbour (element 0, the next corner) at 1/d,
    // normalised: element 0's split.
    assert_eq!(skin[2].bones, [1, 2, 0, 0]);
    assert!(close(skin[2].weights[0], 0.5), "{:?}", skin[2]);
    // Never reached: no joint at all.
    assert_eq!(skin[3], NO_SKIN);
    // The shape's share is the same with or without the skin.
    part.render_flags = 0;
    assert_eq!(body.transfer(&part, &frame).positions, m.positions);
    // A body without records gives no skin.
    part.render_flags = BODY_SKIN;
    assert_eq!(square_body().transfer(&part, &frame).skin, None);
}

#[test]
fn flagged_corners_relax_towards_their_neighbours() {
    let body = skinned_square();
    let mut part = mesh(
        &[[-0.5, -0.01, -0.5], [0.5, -0.01, -0.5], [0.5, -0.01, 0.5]],
        &[[0, 1, 2]],
    );
    part.render_flags = BODY_SKIN;
    let mut frame = IDENTITY;
    frame[3] = [0.0, 1.02, 0.0];
    part.triangle_flags = Some(vec![0]);
    let plain = body.transfer(&part, &frame).skin.unwrap();
    assert_eq!(plain[0].bones, [1, 0, 0, 0]);
    part.triangle_flags = Some(vec![RELAXED_FACES]);
    let relaxed = body.transfer(&part, &frame).skin.unwrap();
    // Corner 0 (bone 1) takes half of itself and half of corner 1 (bone 2,
    // its next corner) at 1/d per pass, normalised, three times; corner 1
    // and 2 likewise, from the records before each pass.
    assert_eq!(relaxed[0].bones, [1, 2, 0, 0]);
    let sum: f32 = relaxed[0].weights.iter().sum();
    assert!(close(sum, 1.0));
    // By hand, each pass reading the records before it.
    let mut r: Vec<SkinWeights> = plain.clone();
    for _ in 0..3 {
        let before = r.clone();
        for (e, nb) in [(0usize, 1usize), (1, 2), (2, 0)] {
            let mut out = before[e];
            for k in 0..4 {
                if out.bones[k] < 1 {
                    break;
                }
                out.weights[k] *= 0.5;
            }
            let d = dist_sq(part.positions[e], part.positions[nb]);
            merge_skin(&mut out, &before[nb], (1.0 / d.sqrt()) * 0.5);
            normalise_skin(&mut out, false);
            r[e] = out;
        }
    }
    assert_eq!(relaxed, r);
}

/// An element's neighbours come in the order the original's transfer
/// walks the load's incidence: its last face first, each giving the
/// element at its next corner.
#[test]
fn neighbours_follow_the_incidence_last_face_first() {
    let part = mesh(&[[0.0; 3]; 7], &[[0, 1, 2], [3, 0, 4], [5, 6, 0]]);
    let n = element_neighbours(&part, 7);
    assert_eq!(n[0], [5, 4, 1]);
    assert_eq!(n[1], [2]);
}

/// The skin fill merges an off-body element's neighbours in that order:
/// the neighbour of its last face takes the first slot.
#[test]
fn the_skin_fill_merges_the_last_faces_neighbour_first() {
    let body = skinned_square();
    // Element 0 30 cm above the body; its next corners are element 1 (over
    // body corner 0, bone 1) in face 0 and element 2 (over corner 1, bone
    // 2) in face 1.
    let mut part = mesh(
        &[
            [0.0, 0.3, 0.0],
            [-0.5, -0.01, -0.5],
            [0.5, -0.01, -0.5],
            [-0.5, -0.01, 0.5],
            [0.5, -0.01, 0.5],
        ],
        &[[0, 1, 3], [0, 2, 4]],
    );
    part.render_flags = BODY_SKIN;
    let mut frame = IDENTITY;
    frame[3] = [0.0, 1.02, 0.0];
    let skin = body.transfer(&part, &frame).skin.unwrap();
    assert_eq!(skin[1].bones[0], 1);
    assert_eq!(skin[2].bones[0], 2);
    assert_eq!(skin[0].bones, [2, 1, 0, 0]);
}

/// The neighbours in triangle order (first face first), as Exarust walked
/// them before it followed the load's incidence.
fn face_order_neighbours(mesh: &Mesh, n: usize) -> Vec<Vec<u32>> {
    let mut out = vec![Vec::new(); n];
    for t in element_triangles(mesh) {
        for k in 0..3 {
            out[t[k] as usize].push(t[NEXT_CORNER[k]]);
        }
    }
    out
}

/// Over the shipped garments on the human body: how much walking the
/// neighbours in the incidence's order instead of triangle order changes
/// the transferred morph offsets (`EXANIMA_DIR`; prints the counts; the
/// skin records are compared in exa_assets' body skin test).
#[test]
fn shipped_garments_walk_the_incidence() {
    let Some(game) = game() else {
        return;
    };
    let resource = game.pack(exa_rpk::PackKind::Resource).unwrap();
    let characters = game.pack(exa_rpk::PackKind::Characters).unwrap();
    let morph = Scene::parse(resource.get("humanmorph.rfc").unwrap()).unwrap();
    let body = MorphBody::of_scene(&morph).expect("a morph body");
    let base = Scene::parse(resource.get("humanbase.rfc").unwrap()).unwrap();
    let base_frames = model_frames(&base);
    let bone_frame = |bone: usize| {
        base.nodes
            .iter()
            .zip(&base_frames)
            .find(|(n, _)| crate::rsq::bone_index(&n.name) == Some(bone))
            .map(|(_, f)| *f)
    };
    let (mut pieces, mut changed_pieces, mut elements) = (0, 0, 0usize);
    let (mut shape_changed, mut max_moved) = (0usize, 0.0f32);
    for entry in characters.entries() {
        let Ok(scene) = Scene::parse(characters.bytes(entry)) else {
            continue;
        };
        for node in &scene.nodes {
            let NodeBody::Mesh(mesh) = &node.body else {
                continue;
            };
            let Some(frame) = crate::rsq::bone_index(&node.name)
                .filter(|b| (1..=18).contains(b))
                .and_then(bone_frame)
            else {
                continue;
            };
            let n = mesh.position_count;
            let new = body.transfer(mesh, &frame);
            let old = body.transfer_with(mesh, &frame, &face_order_neighbours(mesh, n));
            pieces += 1;
            elements += n;
            let mut piece_changed = false;
            for e in 0..n {
                if new
                    .positions
                    .iter()
                    .zip(&old.positions)
                    .any(|(a, b)| a[e] != b[e])
                {
                    let moved = new
                        .positions
                        .iter()
                        .zip(&old.positions)
                        .map(|(a, b)| dist_sq(a[e], b[e]).sqrt())
                        .fold(0.0f32, f32::max);
                    shape_changed += 1;
                    piece_changed = true;
                    max_moved = max_moved.max(moved);
                }
            }
            changed_pieces += piece_changed as usize;
        }
    }
    eprintln!(
        "human body: garment pieces {pieces} ({elements} elements); changed by the incidence walk: \
         {changed_pieces} pieces, morph offsets of {shape_changed} elements (largest {:.3e} m \
         at weight 1)",
        max_moved
    );
    assert!(pieces > 100);
}
