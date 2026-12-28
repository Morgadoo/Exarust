## Context

The [existing morph and record formats](../../../docs/formats/RFC.md) already carry two build coordinates, signed height, sex, age, skin and hair. The body and clothes share a morph. Character view without a specified race currently uses a zero look word. Creation only resolves clothes for the loadout preview.

## Goals / Non-Goals

Keep the raw physique control. Expose visual fullness and muscle as normalized artistic axes, without medical units or a claim that the original labels the axes this way. Preserve other races and existing saves.

## Decisions

Use a single record for the shape, skin and physical measurements. Use the same item lookup as the inventory preview. Apply worn head coverage on initial dress too. Keep smoothed models in the existing separate preview cache. Change texture handles on a cloned material so other figures retain their look. Check all styles from the installation and compare clothed screenshots under the same camera. No executable analysis is required; the exact relationship between physique and anatomical measurements remains unverified.

## Risks / Trade-offs

Long hair needs its matching cloth topology. Check the meshes and cloth indices, and keep gameplay on the regular geometry. Local CPU rendering can verify presentation but cannot measure hardware frame rates.

## Visual follow-up

One visible skin run was present on the dressed figure. Tests with textures disabled and a comparison without shadows isolated the main facial defect to the normal calculation. Restoring centimetres for the corner cutoff removed 200–222 fallback normals per head. The merge now uses the forward rigid rotation on normals; coincident skin borders share compatible normal directions. The original source parts stay hidden from skinned cube shadow draws. The [lighting notes](../../../docs/RENDERING.md#skin) distinguish the project's reference formulas from the extra close-up filters. Wearable previews use the character record's existing lock and occupancy checks, with a limited selection on the equipment page.
