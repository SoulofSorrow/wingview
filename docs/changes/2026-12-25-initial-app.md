---
date: 2026-12-25
type: feature
scope: whole repository
files: [src/, tests/, examples/mock_game.rs, build.rs, assets/]
breaking: false
---
# First version of WingView

## Context
The Android app WingPad controls the game. A second, separate program for the PC was requested: no buttons, only an overview of ship and player.

## Change
- `src/overview.rs`, `src/panels.rs`: twelve panels on one screen; a larger player view on foot.
- `src/link.rs`: read-only connection with automatic reconnect.
- `src/alerts.rs`: pulsing frame for missile, hit, low shields and arrival.
- `src/settings.rs`: address and passphrase, encrypted with DPAPI.
- `src/demo.rs`, `examples/mock_game.rs`: trying and testing without the game.

## Decisions
- Rust with `egui`: one `.exe` without installer or runtime, and the SDK crates of the game can be used directly.
- Rejected Tauri: needs WebView2 and a second language for the same result.
- Rejected sharing the Kotlin code of WingPad: needs a bundled Java runtime.
- `glow` instead of `wgpu`: smaller program, tested under Wine.
- MIT instead of GPL for the own code: GPL conflicts with the non-commercial terms of the SDK that is compiled in.
- No sound: the game plays its own warnings on the same computer.

## Usage / Verification
```bash
make lint test
make build
make mock
```

## Follow-ups
- Test against the real game.
- Set up the Gitea remote and the login for `make tag`.
- Name a support and privacy contact in both README files before sharing.
