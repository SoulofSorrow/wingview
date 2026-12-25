---
date: 2026-12-25
type: chore
scope: tests
files: [tests/app.rs, tests/panels.rs, tests/common/mod.rs, tests/link.rs, src/app.rs, src/link.rs, src/main.rs, Cargo.toml, Cargo.lock]
breaking: false
---
# Close the test gaps

## Context
`src/app.rs` and `src/main.rs` had no tests, two connection errors were untested, and the drawing tests checked only that nothing crashes, not that the values are right.

## Change
- `tests/app.rs`: settings window, menu, keys, full screen, demo, rejected passphrase and connection to the mock.
- `tests/panels.rs`, `tests/common/mod.rs`: read the texts back from the painted shapes and compare value, label and color.
- `tests/link.rs`, `src/link.rs`: `Waiting::Trouble` and `Waiting::ForPassphrase`.
- `src/main.rs`: `demo_start` and the icon.
- `src/app.rs`: the passphrase and address fields had no accessible name. They are now linked with `labelled_by`.
- `Cargo.toml`: dev-dependencies `egui_kittest` and `tonic`. The program itself gets no new dependency.

## Decisions
- `egui_kittest` without its renderer: the tests need no graphics card.
- Rejected comparing screenshots: they change with every font or layout adjustment.
- `tonic` as dev-dependency: `link::reason` depends on its error texts, so the test uses the real ones.

## Usage / Verification
```bash
make lint test
cargo llvm-cov --locked --summary-only
```

## Follow-ups
- The feature `accesskit` of `eframe` is off in the program, so screen readers do not see the window yet.
- The text the real game sends while it has no passphrase is not known. The test assumes that it contains "passphrase".
- The marks of the CrimeStat and the segments of the gauges are drawn without text and are not compared.
