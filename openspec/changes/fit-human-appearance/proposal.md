## Why

Phase 3 (M3, standing man): the default human viewer skips the human race lookup, the editor drops worn items, and a new player's height can differ between the mesh and the physical body. The hair variant's three alternate maps are present in the installed texture inventory.

## What Changes

Use the existing character record for consistent skin, body, hair and fitted clothing. Add normalized human controls to the viewer. Use the existing smooth mesh path for preview hair and select the hair maps per character. Check with synthetic records, local pack inventory and clothed captures. No save format, new game assets or changes to the body solver.

## Capabilities

### Modified Capabilities

- `character-generator`: appearance in the viewer, creator and player spawn.
- `rendering`: skin lighting and hair highlights on a single dressed figure.

## Impact

`exa_formats`, `exa_assets`, `exa_character`, `exa_game`, `exa_render`, `exarust`; screenshots remain local outside Git.
