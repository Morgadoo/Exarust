# Proposal

## Why

Exarust already runs the simulation without a GPU, but comparing two runs requires manual setup and a missing installation can look like a passing test. A single CPU check would catch changes to simulation output while the local GPU is on hold and before scheduling expensive visual checks.

## What Changes

- Add one opt-in command to run two short, fixed-step scenes twice each and optionally compare them against a previously recorded Exarust run.
- Distinguish missing configuration, invalid installation, incomplete output, inconsistent repeats and changes from a baseline. Report the first differing tick, body and column.
- Keep traces, timings, logs and baseline metadata in an ignored directory. Never replace a reference automatically.
- Measure warm and cold run times separately so the project can decide how often to run this check.

## Capabilities

### New Capabilities

- `headless-regression`: repeatable CPU-only simulation checks, evidence of completion and comparison with a prior run.

### Modified Capabilities

None. Existing installation lookup, simulation timing and function replay contracts stay unchanged.

## Impact

Advances [Phase 8, regression tests](../../../docs/PLAN.md#phase-8--polish-and-release), specifically [D4](../../../docs/roadmap/phase-d-release.md#d4-regression-suite). Reuse the `exarust` headless test, the body CSV writer and the Makefile. Evidence: synthetic trace pairs, the local installation inventory from `cargo exa info`, and repeated Exarust traces. No new runtime dependency.

Out of scope: gameplay changes, analysis of the original executable, retail parity claims, GPU jobs, save migration, changes to coverage ratings and automatic baseline acceptance.
