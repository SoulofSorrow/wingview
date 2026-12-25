# Architecture

One Rust crate, a library with a thin binary. GUI: `eframe`/`egui` with OpenGL (`glow`).

| File | Responsibility |
| --- | --- |
| `src/main.rs` | Window options, `--demo [second]` |
| `src/app.rs` | `App`: source of the data, keys, menu, settings window |
| `src/link.rs` | `Link`: connection through `sc-telemetry-client`, own Tokio runtime, `read()` returns `Reading` or `Waiting` |
| `src/demo.rs` | `reading(seconds)`: invented flight of `LENGTH` seconds, also used by tests and `examples/mock_game.rs` |
| `src/alerts.rs` | `AlertWatch`: which `Alert` is on |
| `src/overview.rs` | `draw()`: header, arrangement of the panels, messages, alert frame |
| `src/layout.rs` | `Panel`: names, sizes; `arrange()`: columns and zoom for any selection of panels |
| `src/tablet.rs` | `Tablet`: TCP server for WingPad, see [shared-layout.md](shared-layout.md) |
| `src/panels.rs` | One function per panel |
| `src/hud.rs` | Drawing primitives, colors, font |
| `src/format.rs` | German number formats, handling of values that are not finite |
| `src/settings.rs` | Input checks, storage, DPAPI encryption |
| `build.rs` | Icon and version information of the Windows program |

## Data flow

1. `Link::open` starts the client task. It publishes frames on watch channels and requests a repaint for each frame.
2. `App::ui` calls `Link::read`, which adds the kept contract, `dead` and `stale` (no new `header.sequence` for 5 s).
3. `overview::draw` paints the frame. No state is kept between frames except in `AlertWatch`.

## Layout rules

- Panels draw in logical units. The design is 1920 x 1080, or 1080 x 1920 for upright windows. `Hud::new` picks the larger fit and scales it.
- `layout::arrange` splits the panels into columns so that the zoom is as large as possible. Without a vehicle, or with panels on the tablet, the rest is shown larger.
- Only the settings window, the distribution window and the context menu react to the mouse. Panels never look like buttons.

## Tests

| File | Checks |
| --- | --- |
| `tests/app.rs` | Settings window, menu, keys, rejected passphrase, connection to the mock, with `egui_kittest` and without a real window |
| `tests/panels.rs` | Each panel shows the right value, at the right label and in the right color |
| `tests/overview.rs` | Every state can be drawn in many window sizes |
| `tests/link.rs` | Connection against the SDK mock |
| `tests/tablet.rs` | Protocol against a stand-in for WingPad |
| `tests/common/mod.rs` | `Screen`: reads the texts back from the painted shapes |
| `src/*.rs` | Unit tests of alerts, formats, settings, error texts, arguments |

## Security

- The passphrase is stored with `CryptProtectData` (key of the Windows account). On other systems it is not stored.
- `settings::parse_address` accepts only loopback, private and link-local addresses, because the game does not encrypt the connection.
- `Tablet` listens on TCP port 2943 on all interfaces, only while `Settings::shared` is on. It accepts peers from the own network, at most 4 at a time. Both sides prove the passphrase with HMAC-SHA256; it is never sent. Only panel names are sent, unencrypted.
- `trigger_game_action` is never called. `tests/link.rs` checks that the mock received no action.
