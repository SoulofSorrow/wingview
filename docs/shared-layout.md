# Shared layout protocol, version 1

WingView (PC) tells WingPad (tablet) which panels the PC shows, so that the tablet can leave them out. The player can also edit the own deck pages of the tablet on the PC. Nothing else is sent: no telemetry, no presses, never the passphrase.

## Connection

- TCP, WingView listens on port `2943` of the computer that runs the game. WingPad connects to the host it already uses for the game.
- WingView listens only while the player has turned on sharing. A refused connection is normal: no WingView.
- Text lines, ASCII, each ends with `\n`, at most 512 bytes; `READ`, `WRITE` and `PAGES` lines at most 1 MiB. Fields are separated by one space.
- Both sides close the connection on any line they do not expect, and after 12 s without a line.

## Lines

| Step | From | Line |
| --- | --- | --- |
| 1 | WingView | `WINGVIEW 1 <S>` |
| 2 | WingPad | `WINGPAD 1 <C> <tablet proof>` |
| 3 | WingView | `WELCOME <pc proof>`, or `DENIED` and close |
| 4 | WingView | `PANELS <names>`: at once, on every change, and at least every 5 s |
| 5 | WingPad | `OK` after each `PANELS` line, `OK PAGES` if the line offers `PAGES` and WingPad supports it |

- `<S>`, `<C>`: 16 random bytes from a secure generator, as 32 lowercase hex digits, new for each connection.
- Tablet proof: HMAC-SHA256, key = trimmed game passphrase (ASCII bytes), message = `WingView/1 tablet <S> <C>`, as 64 lowercase hex digits.
- PC proof: the same with the message `WingView/1 pc <S> <C>`.
- Compare proofs in constant time. WingPad closes if the PC proof is wrong and does not use anything from that connection.
- `<names>`: panel names separated by commas, or `-` for none. Unknown names are ignored. The name `PAGES` is no panel: it says that WingView can edit pages.

Test vector: passphrase `correct horse`, S `000102030405060708090a0b0c0d0e0f`, C `f0e0d0c0b0a090807060504030201000`

- tablet proof `4f55076c699e73187ec8c05ae29514f77794fe6fe1c2c643d1d3363dbde1246c`
- pc proof `60f2185902ca8a1dd7942f3dc6acb819086c374639e9578b12a46343acd489e3`

## Own pages

The tablet stores the pages. WingView keeps no copy: it reads them, and it sends back the whole list with one change. These lines are allowed only after `OK PAGES`. WingView asks, WingPad answers each line with one `PAGES` line.

| From | Line |
| --- | --- |
| WingView | `READ <mac>`: at least every second while the player edits pages |
| WingView | `WRITE <before> <after> <mac>`: replace the pages `<before>` with `<after>` |
| WingPad | `PAGES <state> <pages> <mac>`: the pages as they are now |

- `<state>`: `free`, or `busy` while the player edits on the tablet.
- WingPad carries out `WRITE` only if it is `free` and its pages equal `<before>`. Otherwise nothing changes; WingView sees this in the answer.
- `<pages>`: pages separated by `;`, or `-` for none. A page is `<id>:<name>:<actions>`.
  - `<id>`: 1 to 16 characters from `a-z0-9`, unique, never changes.
  - `<name>`: UTF-8 as lowercase hex, at most 24 code points, no control characters, no space at the ends. Empty: the page keeps the standard name ("Eigene" or "Own").
  - `<actions>`: technical names separated by commas, no duplicates within a page; each 1 to 64 printable ASCII characters except space, comma, colon and semicolon. May be empty.
- `<mac>`: HMAC-SHA256 as 64 lowercase hex digits, key = trimmed passphrase, message = `WingView/1 pages <side> <S> <C> <n> <line>`. `<side>` is the sender, `pc` or `tablet`. `<n>` counts the signed lines of this sender in this connection from 1. `<line>` is everything before the last space.
- Close the connection on a wrong `<mac>` or on pages that break these rules. Compare in constant time.
- Only one tablet at a time is edited: the first one that answers `OK PAGES` while the player edits.

The signature protects against changes and replays. The content is not encrypted: others in the same network can read names of pages and actions.

Test vectors, with passphrase, S and C from above:

- `READ 1de12aca007e46dfa6a69ae3b8491edcfde83d15df2a40c0f488b7282d0c30ae`
- `PAGES free own::v_lights,v_eject;a1:4dc3bc6c6c: 0dcaf6cb1d6438397cd3eb4214379276342117dce93249dfef725d9084ca8fca`

### Versions

| WingView | WingPad | Result |
| --- | --- | --- |
| offers `PAGES` | answers `OK` (0.8.0) | Panels are shared. WingView asks for a newer WingPad when the player wants to edit pages. |
| does not offer `PAGES` (0.2.0) | supports it | Answers `OK`. Panels are shared. |

## Panel names

The names are those of `PanelId` in WingPad: `FLIGHT`, `LAMPS`, `SHIP`, `QUANTUM`, `WEAPONS`, `POWER`, `PILOT`, `VITALS`, `LOCATION`, `CONTRACT`, `COMPUTER`, `CONNECTION`, `SERVER`. WingView shows no counterpart of `VERDICT` and never sends it.

## Behavior

| Situation | WingPad |
| --- | --- |
| `PANELS` received | Leaves out these panels. The own layout of the player stays stored unchanged. |
| Connection lost | Keeps the last list for 10 s, then shows the full own layout again. |
| No WingView, `DENIED`, wrong proof or other version | Full own layout. Tries again every 10 s, after `DENIED` every 30 s. |
| Demo mode, or app not on the screen | No connection. |
| `WRITE` changes the pages | Shows them at once. Presses within the next 400 ms are dropped, because the buttons may have moved under the finger. |

| Situation | WingView |
| --- | --- |
| No tablet connected for 10 to 15 s | Shows all panels itself, also those meant for the tablet. |
| WingView has no values from the game (waiting, rejected, demo) | Sends `-`, because the PC then shows none of them. |

Alerts are not part of this: they stay on both devices.
