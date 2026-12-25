# Shared layout protocol, version 1

WingView (PC) tells WingPad (tablet) which panels the PC shows, so that the tablet can leave them out. Nothing else is sent: no telemetry, no actions, never the passphrase.

## Connection

- TCP, WingView listens on port `2943` of the computer that runs the game. WingPad connects to the host it already uses for the game.
- WingView listens only while the player has turned on sharing. A refused connection is normal: no WingView.
- Text lines, ASCII, each ends with `\n`, at most 512 bytes. Fields are separated by one space.
- Both sides close the connection on any line they do not expect, and after 12 s without a line.

## Lines

| Step | From | Line |
| --- | --- | --- |
| 1 | WingView | `WINGVIEW 1 <S>` |
| 2 | WingPad | `WINGPAD 1 <C> <tablet proof>` |
| 3 | WingView | `WELCOME <pc proof>`, or `DENIED` and close |
| 4 | WingView | `PANELS <names>`: at once, on every change, and at least every 5 s |
| 5 | WingPad | `OK` after each `PANELS` line |

- `<S>`, `<C>`: 16 random bytes from a secure generator, as 32 lowercase hex digits, new for each connection.
- Tablet proof: HMAC-SHA256, key = trimmed game passphrase (ASCII bytes), message = `WingView/1 tablet <S> <C>`, as 64 lowercase hex digits.
- PC proof: the same with the message `WingView/1 pc <S> <C>`.
- Compare proofs in constant time. WingPad closes if the PC proof is wrong and does not use anything from that connection.
- `<names>`: panel names separated by commas, or `-` for none. Unknown names are ignored.

Test vector: passphrase `correct horse`, S `000102030405060708090a0b0c0d0e0f`, C `f0e0d0c0b0a090807060504030201000`

- tablet proof `4f55076c699e73187ec8c05ae29514f77794fe6fe1c2c643d1d3363dbde1246c`
- pc proof `60f2185902ca8a1dd7942f3dc6acb819086c374639e9578b12a46343acd489e3`

## Panel names

The names are those of `PanelId` in WingPad: `FLIGHT`, `LAMPS`, `SHIP`, `QUANTUM`, `WEAPONS`, `POWER`, `PILOT`, `VITALS`, `LOCATION`, `CONTRACT`, `COMPUTER`, `CONNECTION`, `SERVER`. WingView shows no counterpart of `VERDICT` and never sends it.

## Behavior

| Situation | WingPad |
| --- | --- |
| `PANELS` received | Leaves out these panels. The own layout of the player stays stored unchanged. |
| Connection lost | Keeps the last list for 10 s, then shows the full own layout again. |
| No WingView, `DENIED`, wrong proof or other version | Full own layout. Tries again every 10 s, after `DENIED` every 30 s. |
| Demo mode, or app not on the screen | No connection. |

| Situation | WingView |
| --- | --- |
| No tablet connected for 10 to 15 s | Shows all panels itself, also those meant for the tablet. |
| WingView has no values from the game (waiting, rejected, demo) | Sends `-`, because the PC then shows none of them. |

Alerts are not part of this: they stay on both devices.
