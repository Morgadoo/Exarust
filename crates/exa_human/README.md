# exa_human

Portable adult appearance profiles, facial deformation and garment occupancy.
Copy this directory into a Rust 2024 project and use a path dependency. The
crate uses only `std`. It contains no meshes, textures, animation or physics.

```rust
use exa_human::{Body, Profile, Styles, overlaps};

let styles = Styles { hair: 12, beard: 6 };
let person = Profile::seeded(407, Body::Female, styles);
let row = person.to_string();
assert_eq!(row.parse::<Profile>().unwrap(), person);

// Host-defined regions [torso, legs], bits for inner and outer layers.
let shirt = [1, 0];
let coat = [2, 0];
let tunic = [1, 1];
assert!(!overlaps(&shirt, &coat));
assert!(overlaps(&shirt, &tunic));
```

Pass the counts of available haircuts and beard styles, excluding zero
(absent). Style numbers are local to the host. Map them when importing from
another library. Each wardrobe defines its own region order and layer bits.
Use the same order for all garments; missing trailing regions are empty.
The host decides which item wins a conflict, how to fit it to the body and
how to bind it to a rig. Clothing choices never enter the profile generator.

## Profile v1

One whitespace-separated row, with decimal points and no header:

```text
v1 M|F height fullness muscle age skin_u skin_v haircut wavy h s v beard jaw cheeks nose eyes lips chin
```

Controls are in 0…1, except style IDs (`u16`), wavy (0 or 1) and the
three hair picker bytes (0…255). Age spans young adulthood to old age.
The host interprets the skin palette, hair colour and body sliders. Store
the row to retain exact settings across changes to the generator.

To adapt a mesh, apply body morphs first, express the head in metres with
X centred, +Y up, +Z forward and supply the midpoint of the eyes. Call
`person.face.deform(position, eye_midpoint)` on the head and eyes in this
frame. Transform back, rebuild surface normals and tangents, and bind to the
host skeleton. `FaceShape::from_controls` takes signed values (−1…1), rounded
to hundredths. `controls()` returns the **normalized** row values (0.5 neutral).
Adjust the frame and scale for a different head model.

## Hair motion

`HairMotion` is a separate set of simulation controls. A host may use the
same person in still portraits and in different physical environments.
`wind` is extra world acceleration in m/s², `gravity` multiplies gravity,
`damping` controls velocity loss over one second, and `drag` couples the
velocities of a lock. `stiffness` controls recovery toward the rest style.
`passes` limits constraint iterations. The solver and scalp anchors belong
to the host. A change takes effect when the host builds the hairstyle.

```rust
use exa_human::HairMotion;
let motion = HairMotion {
    stiffness: 0.35, damping: 0.8, wind: [4., 0., 0.], passes: 4,
    ..HairMotion::default()
};
assert!(motion.validate().is_ok());
assert!(HairMotion { passes: 0, ..motion }.validate().is_err());
```

Run `cargo test --offline` in a standalone copy. The Exarust adapter and
its sampling tool are described in `docs/DEBUGGING.md` in the main repository.
