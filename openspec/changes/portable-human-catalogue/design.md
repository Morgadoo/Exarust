## Context

Human build parameters use normalized values. [RFC.md](../../../docs/formats/RFC.md) describes the project-specific representation. The new core keeps profiles and face deformation independent of that representation.

## Goals / Non-Goals

Expose seeded profiles and explicit coordinates. Keep clothing in the host. Show all installed hairstyles in close-up, alternating finishes and showing both finishes on a common cut. Sample beard choices, adult ages, skin tones, hair colours and face shapes. Vary one body slider per row and repeat the midpoint as a reference. Do not assign medical measurements to sliders.

## Decisions

Render the same adult twice, rotating the second by a quarter turn. Use a technical mannequin for fitting, a palette study for tones and separate close-ups for faces and hair. Keep the torso geometry intact. Orthographic sheets use consistent scale and a neutral standing pose. Export a manifest linking each pair to the actual profile, and keep images outside Git. No executable research is required.

Calculate eumelanin and pheomelanin absorption in Rust. Approximate the three main light paths on the existing hair meshes. Use the Blender Principled Hair manual and PBRT chapter 9.9 as references. Keep the native appearance record intact and measure visual changes at fixed lighting.

## Risks / Trade-offs

The host supplies meshes, hair, textures and garment definitions. The portable core contains no game data. Full permutations of continuous fields are unbounded; controlled sweeps isolate each change.

Hair motion uses the existing 83 Hz cloth solver and the installed style pins. An optional portable response profile sets drag, retention, gravity, passes, shape recovery and wind. Forward the profile with the cloth at creation; the fixed step owns particle state. Preserve the existing default and scene wind. This is a local extension, verified by installed style tests and fixed-step particle measurements. No new file fields or executable questions.
