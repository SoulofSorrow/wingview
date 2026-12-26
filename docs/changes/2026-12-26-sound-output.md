---
date: 2026-12-26
type: feature
scope: alerts, sound
files: [src/sound.rs, src/alerts.rs, src/app.rs, src/link.rs, src/settings.rs, src/main.rs, src/lib.rs, src/demo.rs, tests/app.rs, tests/link.rs, tests/overview.rs, docs/architecture.md, docs/operations.md, README.md, README.de.md, Cargo.toml]
breaking: false
---
# Alert sounds on a selected device

## Context
Only WingPad on the tablet played alert sounds. The player wants the tablet to be silent and to decide where WingView plays them.

## Change
- `src/sound.rs`: the sounds of WingPad, computed in code; `Bell` decides when one starts; `Speakers` plays it with waveOut.
- `src/alerts.rs`: new alerts `Downed` and `FuelLow`, with the limits of WingPad. They also show the frame and a text. Ground vehicles never report low fuel.
- `src/link.rs`: `Reading::downs` counts `ACTOR_DOWNED`, which the client of the SDK does not report.
- `src/app.rs`: menu entry and window "Tonausgabe". Reading and alerts moved to `App::logic`, which also runs while the window is minimized.
- `src/settings.rs`: `sound` (on by default) and `sound_device`, stored as `alert_sound` and `sound_device`.

## Decisions
- waveOut through `windows-sys` instead of a sound crate: no new dependency, and Windows converts the format. Drawback: Windows cuts device names after 31 characters.
- A selected device that is not connected plays nothing. Rejected the default device as a replacement: the player chose the device on purpose.
- No volume control: the volume mixer of Windows has one for each program.
- `App::new` takes the `Output`, so that tests stay silent.

## Usage / Verification
```bash
make lint test
make demo      # right click, Tonausgabe, Probeton
```

## Follow-ups
- Listen to it during a real flight.
