# Tasks

## 1. Check configuration and isolate each run

- [ ] 1.1 Point the ignored local `.env` at the supplied installation. With `EXANIMA_DIR` set, run `cargo exa info` and confirm all 12 packs mount. Skip this corpus check on machines without a configured installation; record the skip explicitly.
- [ ] 1.2 Add the command and isolated output directories. Test environment precedence, quoted paths with spaces, missing configuration (3), a stale mount (2) and a corrupt project file (2) using synthetic input. Verify the Make alias preserves the selected path.
- [ ] 1.3 Document invocation, skip and failure statuses in `docs/DEBUGGING.md`. Reproduce the unconfigured example in a temporary directory.

## 2. Capture complete samples

- [ ] 2.1 Add opt-in output paths, checked final flush and post-load completion metadata to the headless test. Cover a failed writer and a final tick between flushes with synthetic tests. Check `docs/formats/RSQ.md` against the header and update it if the trace contract changes.
- [ ] 2.2 Build the test binary once and launch each repeat in isolation. Test zero matching tests, child errors, timeouts, missing completion records and stale output with a fake child. Confirm no GPU process or active save directory is used.
- [ ] 2.3 Run both installed scenes twice when configured. Confirm the samples cover exactly 300 consecutive post-load ticks, the arena starts with at least two traced bodies and a repeat never reuses a previous output path. Record sample bounds in the debugging guide.

## 3. Compare output and measure feedback time

- [ ] 3.1 Add strict streaming comparisons and a first-difference report. Test changed values, body IDs, ordering, missing final rows, repeated IDs, malformed headers, skipped ticks and valid empty fields using synthetic CSV pairs.
- [ ] 3.2 Persist local manifests and add read-only baseline comparison. Test incompatible inputs, an unchanged run, a repeatable change and unstable repeats. Confirm the baseline stays byte-identical after all cases.
- [ ] 3.3 Document a two-run comparison in `docs/DEBUGGING.md` and the Phase 8 milestone in `docs/PLAN.md`. Verify both commands against a configured installation and ensure generated data stays ignored by Git.

## 4. Integration checks

- [ ] 4.1 Record first-build time and three warm runs separately in `context/artifacts/`. Report the median warm time, output size and time to locate a seeded synthetic difference. State whether compilation caches were already populated.
- [ ] 4.2 Run `openspec validate --all --strict` and record any pre-existing failures separately from change-specific failures.
- [ ] 4.3 Verify formatting, Clippy with warnings denied and the workspace tests with `make check`.
