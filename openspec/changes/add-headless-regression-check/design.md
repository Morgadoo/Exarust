# Design

## Context

The ignored test in `crates/exarust/src/headless_trace_test.rs` already runs the application without a graphics device. It returns successfully if either environment variable is missing. `app_skips_test.rs` already exercises two suitable scenes for 300 ticks, checking system execution. The body writer buffers output and flushes every 83 ticks. The existing GPU grid permits a shared prefix or ignored body IDs in some comparisons. The new command needs stricter results for fixed-length samples.

## Goals / Non-Goals

**Goals:** Make the cost of checking a change measurable. Keep a reproducible record from a single build, use fresh processes to isolate process-wide state and locate the first change in output.

**Non-goals:** No change to scheduling, trace precision, data formats, rendering or the default workspace test duration. The check covers the recorded fields in [RSQ.md](../../../docs/formats/RSQ.md); [RPK.md](../../../docs/formats/RPK.md) describes the installation read by the test. No new format interpretation or reverse-engineering question arises here.

## Decisions

1. **One entry point.** A tracked Python 3 standard-library command `tools/headless_regression.py [--baseline RUN]` with an optional Make alias. Resolve the environment before `.env` without executing shell text. Follow `locate_install` for quotes and spaces. Ensure Make's `.env` include cannot override a process export for this target. Return 0 for pass, 1 for differences, 2 for invalid inputs or execution errors and 3 for missing configuration from the direct command. Make may collapse nonzero codes; preserve the printed verdict. The developer's local mount belongs in ignored `.env` only.
2. **Compile once.** Use Cargo's test artifact output to select the `exarust` binary test executable, then invoke only the exact ignored trace test in fresh processes. Avoid four builds and avoid relying on a pre-existing binary by filename. Validate the selected installation through the existing game data reader before either scene. Keep legacy manual trace use working. Pass the trace destination as a separate path value because the existing debug command splits on spaces. Set fixed frames, no settings, all bodies and a private scratch save directory. Never launch Steam or a GPU worker.
3. **Prove completion.** Mirror the first-level and arena-with-opponent cases in `app_skips_test.rs`. At the first update without the loading status record the body clock as `start`. Require output for `start+1` through `start+300` inclusive. Test the clock boundary against the writer. Explicitly flush and propagate any previous write error before issuing a structured completion record. Bound each child by both the existing update budget and a wall-clock timeout. A zero-test result, panic, missing record or missing file is an error.
4. **Compare strictly.** Validate schema, row width, increasing tick groups, unique body IDs per tick and complete sample windows before comparison. Stream in recorded order. Keep absolute ticks, identity and all value strings; retain empty optional fields. Report the first changed column and values or a missing/extra row. Do not silently sort, drop IDs, round floats or compare only common rows. Equal CSV output establishes equality at the writer's precision.
5. **Keep a local record.** Allocate a unique directory below `context/artifacts/` per run. Record revision, dirty state, toolchain, command, scene parameters, sample bounds, project and pack inventory (names and sizes), schema, elapsed build and individual scene times, logs, traces and verdicts. Compare the repeats first. Read only a complete, repeatable baseline with matching input inventory, scene definitions, sample length and schema. Allow different source revisions. No reference is updated in place. Pack sizes alone cannot establish byte identity; rerun the baseline after game updates.

## Risks / Trade-offs

- Cached builds may hide compilation costs → record the first build and three warm runs separately; report wall time to the first useful difference. Do not clean shared caches to benchmark.
- Large traces may fill local storage → stream comparisons, print the output location and size, keep retention manual and never delete another run.
- Independent processes may expose real nondeterminism → keep both traces and distinguish repeat failures from baseline failures. A stable result says nothing about unrecorded state or visual fidelity.
- Local GPU hold and obsolete mount paths in private scripts → run this check without those dependencies. Preserve the hold and check remote mounts independently before reusing existing GPU jobs.

## Migration Plan

Start as opt-in. Time an unchanged build and deliberately perturb a synthetic trace to exercise failure reporting. Use an earlier successful local run as the reference for a later build. Keep the existing visual checks and system-skip tests independent. Rollback removes the optional command, Make target and opt-in test hooks; previous reports remain readable.
