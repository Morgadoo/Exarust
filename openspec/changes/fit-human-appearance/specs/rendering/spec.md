## ADDED Requirements

### Requirement: Character surface lighting
Human skin SHALL use the same gloss response while a composite loads and after it is ready. The scattered diffuse term SHALL preserve a warm transition across grazing angles while the specular term remains sharp. The strand highlights, rim and coverage of hair SHALL stay finite under backlighting, black tint and degenerate tangents.

#### Scenario: Skin composite finishes
- **WHEN** a surface map containing 0.8 times the source gloss replaces the source map
- **THEN** the shader applies the stored gloss once, without an additional 0.8 multiplier

#### Scenario: Opposed view and light
- **WHEN** a light shines directly through a hair card toward the eye
- **THEN** the card receives a finite rim and keeps its texture's opacity
