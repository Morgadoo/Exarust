## Purpose

Describe an adult character independently of its clothing library and inspect variations at a shared scale.

## ADDED Requirements

### Requirement: Portable profiles
The module SHALL generate repeatable normalized adult profiles from a seed, without requiring game assets or a rendering engine. It SHALL expose facial deformation with an explicit eye anchor and a portable clothing conflict rule.

#### Scenario: Another game supplies clothing
- **WHEN** a caller changes its clothing catalogue while keeping the same seed
- **THEN** the person's appearance is unchanged

### Requirement: Paired views
The catalogue SHALL show front and side views of the same adult profile. The fitting surface SHALL remain free of overlaid bands. It SHALL cover both body variants and explicitly identify the discrete options and sampled continuous controls including age.

#### Scenario: Compare two heights
- **WHEN** two profiles have different heights on a body sheet
- **THEN** they use the same camera scale and the same floor baseline

### Requirement: Fitting reference and dark hair
The viewer SHALL provide a separate, untextured adult mannequin view of the morph surface without garments. The hair palette SHALL include dark shades reproducible in the portrait and animated viewers.

#### Scenario: Check the base before fitting
- **WHEN** a body profile is loaded into the base sheet
- **THEN** the front and side views use the same body weights without a wardrobe, hair or skin textures

#### Scenario: Compare dark hair
- **WHEN** the user compares the dark shades
- **THEN** the cut, camera, face and lighting stay fixed

### Requirement: Pigmented hair
The character hair material SHALL model pigment absorption separately from surface reflection. The material SHALL use the same pigment parameters in the animated and catalogue views and leave strand coverage independent of colour.

#### Scenario: Light crosses hair
- **WHEN** a light shines through the hair towards the camera
- **THEN** transmitted light depends on fibre absorption, while the surface reflection stays neutral and finite

### Requirement: Adjustable hair motion
The character and play views SHALL support per-character control of marked hair dynamics, preserving the existing simulation without overrides. The user SHALL be able to disable motion, tune settling, gravity and shape recovery, and apply a directional breeze without changing other cloths.

#### Scenario: An animated character turns
- **WHEN** a character with free hair tips moves under a custom motion profile
- **THEN** the roots follow the head and the free tips respond to the configured forces

#### Scenario: Rigid preview
- **WHEN** the user disables hair physics
- **THEN** the style follows the head without spawning simulated particles
