---
date: 2026-12-25
type: feature
scope: layout, connection to WingPad
files: [src/layout.rs, src/tablet.rs, src/app.rs, src/overview.rs, src/settings.rs, src/lib.rs, tests/tablet.rs, tests/app.rs, tests/overview.rs, tests/common/mod.rs, docs/shared-layout.md, Cargo.toml, Cargo.lock]
breaking: false
---
# Share the layout with WingPad

## Context
WingView on the PC and WingPad on the tablet show the same panels. The player wants to use both without duplicates and to manage the layout in one place.

## Change
- `src/layout.rs`: `Panel` and `arrange()`. Any selection of panels fills the window; fewer panels are shown larger. This replaces the fixed columns and the separate arrangement on foot in `src/overview.rs`.
- `src/tablet.rs`: `Tablet`, a TCP server on port 2943 that sends the names of the panels on the PC. Protocol: `docs/shared-layout.md`.
- `src/app.rs`: menu entry and window "Anzeigen verteilen"; `App::share()` opens and closes the server.
- `src/settings.rs`: `shared` (off by default) and `on_tablet`, stored as `shared_with_tablet` and `on_tablet`.
- `Cargo.toml`: `hmac`, `sha2`, `getrandom`; tokio features `net` and `io-util`.

## Decisions
- WingView manages the layout: it runs on the PC during play anyway. Rejected a separate server: a third program for two devices.
- Both programs still read the telemetry directly from the game, so each works without the other.
- Text lines over TCP instead of gRPC: five short lines need no generated code on either side.
- WingPad uses the address of the game, so no search in the network is needed.
- HMAC with the passphrase of the game instead of a pairing code: both sides have it already.
- The panel names are not encrypted: they contain no data of the player.
- "Flugassistenz" stays on the PC, because WingPad has no such panel.

## Usage / Verification
```bash
make lint test
```

## Follow-ups
- Test with WingPad, a real tablet and the Windows firewall.
