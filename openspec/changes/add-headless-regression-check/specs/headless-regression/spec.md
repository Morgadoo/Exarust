# Spec Delta

## Purpose

Let developers detect changes in recorded Exarust simulation output and locate the first difference without a graphics device.

## ADDED Requirements

### Requirement: Explicit installation status
The check SHALL read the installation selected by `EXANIMA_DIR` for the process or, when absent, the working directory's `.env`. It SHALL report an unconfigured check as skipped and a configured but unusable installation as an error. Neither outcome SHALL count as a pass.

#### Scenario: An old mount point
- **WHEN** the configured installation no longer exists
- **THEN** the check identifies the invalid path and exits with an error before running scenes

#### Scenario: Data-free checkout
- **WHEN** neither source defines an installation
- **THEN** the check reports SKIP with a distinct exit status and runs no scenes

### Requirement: Complete repeatable samples
The check SHALL run the first story level and an arena with an opponent twice each without a window or GPU. It SHALL require a completed fixed-step run and a full trace covering 300 consecutive post-load ticks for each sample, with at least one body per tick and at least two in the arena's first sampled tick.

#### Scenario: A truncated repeat
- **WHEN** a repeat matches the first sample through tick 299 and then ends
- **THEN** the check reports incomplete output and fails

#### Scenario: No simulation ran
- **WHEN** the test process exits successfully without recording a completed scene
- **THEN** the check fails even if an earlier run left a valid trace on disk

### Requirement: Strict trace comparison
The check SHALL compare every sampled row in order, including body identities and every recorded field. A changed value, ordering or row count SHALL fail the comparison and identify the scene, first differing tick, body and column or structural difference.

#### Scenario: Entity identity changes
- **WHEN** only the body identifier differs in a pair of rows
- **THEN** the check reports the body column and both identifiers as a difference

#### Scenario: One row removed
- **WHEN** one body disappears from the last tick of one repeat
- **THEN** the check reports a structural difference at that tick

### Requirement: Baseline and evidence handling
The check SHALL distinguish same-build repeatability from agreement with an optional earlier Exarust run. It SHALL refuse incomplete or incompatible baselines, preserve prior results, and record scene inputs, revision, working tree status, timings and verdicts locally. It SHALL leave installation files and user saves untouched.

#### Scenario: Repeatable change
- **WHEN** both new runs agree but differ from a compatible supplied baseline
- **THEN** the report shows repeatability passed and baseline comparison failed, returns failure and preserves the baseline

#### Scenario: No reference supplied
- **WHEN** both pairs match and no baseline was supplied
- **THEN** the report labels the result as repeatability only and records no claim of equivalence to the original game
