## ADDED Requirements

### Requirement: Human preview controls
The character viewer SHALL accept normalized fullness, muscle, stature and age, a male or female body, skin tone and a hair selection. The effective physique SHALL drive the body and its clothes, with the human skin set selected by default.

#### Scenario: Tall female body
- **WHEN** a female human at maximum stature wears a tunic
- **THEN** the body and tunic use the same height and build and the viewer selects the female skin

### Requirement: Fitted appearance across views
The creation preview SHALL resolve worn garments on a full rebuild and keep them during a hair or skin edit. Player spawn SHALL derive physical height from the effective body record.

#### Scenario: Change hair while dressed
- **WHEN** the creator changes the hair style on a dressed figure
- **THEN** the figure keeps its outfit and pose

### Requirement: Preview hair and character-specific maps
The viewer and creator SHALL smooth preview hair separately from gameplay geometry. Hair variants SHALL select their own available colour, normal and gloss maps without modifying another character's material.

#### Scenario: Alternate hair variant
- **WHEN** two figures select the same style and only one asks for wavy hair
- **THEN** only that figure receives the alternate texture set

### Requirement: One visible body and compatible apparel
An assembled human SHALL draw only the selected skin and exclude the replaced body parts from shadow draws. When a list of clothes is requested in order, a later item SHALL replace overlapping items unless a conflicting item is locked. Items occupying separate layers SHALL remain together.

#### Scenario: An incompatible second pair of trousers
- **WHEN** a shirt and two pairs of trousers with the same occupancy are requested
- **THEN** the shirt and only the last pair remain

#### Scenario: Replaced body pieces
- **WHEN** a human body is assembled with its clothes
- **THEN** the source head and arm parts contribute neither a second visible surface nor a second shadow

### Requirement: Reproducible human variants
The character viewer SHALL support a seed for generating a human with fitted apparel. An explicit appearance control SHALL override its field without changing the other random draws. The creator's equipment page SHALL offer toggles for available basic garments when the selected mode offers apparel choices.

#### Scenario: Repeat one generated character
- **WHEN** two previews use the same seed and the second specifies a new height
- **THEN** they have the same build coordinates and hair colour, and the second uses the requested height

#### Scenario: Keep clothing during edits
- **WHEN** a user equips a shirt and trousers and returns to the previous page to change hair
- **THEN** both compatible garments remain in the committed record
