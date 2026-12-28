## ADDED Requirements

### Requirement: Procedural human identity
A seeded human preview SHALL vary facial proportions independently of body measurements and garment selection. Manual facial settings SHALL replace the selected features without changing the skeleton or the other random draws.

#### Scenario: Repeat one face
- **WHEN** a seed is reused with a different outfit
- **THEN** the face controls and the rest pose of the skeleton are unchanged

### Requirement: Inspect an animated human
The viewer SHALL display the live parent-child skeleton on request. The everyday clothing preset SHALL follow the same joints and resolve incompatible layers before fitting.

#### Scenario: Physical reaction
- **WHEN** a dressed preview receives a shove
- **THEN** the joint trace contains the moving physical body and the overlay follows its joint positions
