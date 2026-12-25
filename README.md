# WingView

An info display for Star Citizen on a second screen of your PC: ship and player at a glance, without any controls. German: [README.de.md](README.de.md)

This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.

## What it shows

- **Flight:** heading, speed, altitude, climb, G-force, atmosphere, boost, landing gear, VTOL, lights, master mode.
- **Ship:** shields per face, hull, hydrogen and quantum fuel, doors, warning lamps, power of nine systems, flight assists.
- **Quantum drive and weapons:** target, arrival, distance, spool and calibration; each weapon with its state, decoys and noise.
- **Player:** health, oxygen, food, water, pulse, temperatures, air, radiation, location, jurisdiction, armistice zone, money, CrimeStat, tracked contract.
- **Computer:** frame rate, ping, packet loss, server load, video memory, shard.
- **Alerts:** a pulsing frame for missiles, hits, low shields and the end of a quantum jump.

On foot, the player data fills the screen. The layout scales to every window size, lying or upright. The text on screen is German.

## Requirements

- Windows 10 or later with OpenGL 2.1 or later.
- A Star Citizen version with the telemetry service (built against SDK release `sc-5.0.4`).

## Set up

1. In the game, open **Options > Comms, FOIP, VR & Head Tracking** and scroll to the end.
2. Set **Game Telemetry** to **Yes**. For frame rate and ping, also set **Game Telemetry Debug Info** to **Yes**.
3. Click **Game Telemetry Passphrase** to copy the passphrase.
4. Start `wingview.exe`, paste the passphrase and press **Speichern und verbinden**.

**Game Telemetry Actions** and **Local Services Access** can stay as they are. The program is not signed, so Windows may warn at the first start.

| Input | Effect |
| --- | --- |
| Right click | Menu |
| F11 or double click | Full screen |
| F2 | Settings |

`wingview.exe --demo` shows an invented flight without the game.

## Limits and data

- WingView only reads. It never sends an action to the game.
- Telemetry is shown and never stored or passed on. There is no account, server or tracking.
- Windows encrypts the passphrase with your user account. It is stored in `%APPDATA%\wingview`. Delete that folder to remove all data.
- The game does not encrypt the connection. WingView refuses public addresses.
- Version 0.1.0 has been tested against a mock of the game and under Wine, not against the game itself.
- Before you share the program with others, name a support and privacy contact here. The developer terms of the game require it.

## Build

See [docs/operations.md](docs/operations.md).

```bash
make test
make build     # target/x86_64-pc-windows-gnu/release/wingview.exe
make demo
```

## License

Own code: [MIT](LICENSE). The Star Citizen SDK, which is compiled into the program, is under the [Star Citizen Developer Terms and Licence](third_party/star-citizen/LICENSE), which allows free, non-commercial Star Citizen projects only. The typeface Saira is under the [SIL Open Font License](third_party/saira/OFL.txt). Licenses of the bundled crates: [third_party/CRATES.txt](third_party/CRATES.txt).
