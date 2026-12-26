---
date: 2026-12-26
type: feature
scope: updates
files: [src/update.rs, src/app.rs, src/overview.rs, src/settings.rs, src/main.rs, src/lib.rs, tests/app.rs, tests/overview.rs, README.md, README.de.md, docs/architecture.md]
breaking: false
---
# Hint at a new version

## Context
Releases appear on GitHub, but the player only learned about them by looking there.

## Change
- `src/update.rs`: asks `https://github.com/SoulofSorrow/wingview/releases/latest`. GitHub answers with a redirect to the newest tag, and the version is read from that address.
- `src/app.rs`: asks at the start, at most once a day. A newer version is named at the bottom right and in the menu, which opens the download page. **Nicht mehr nach Updates suchen** in the menu switches it off.
- `src/settings.rs`: `update_check` (on by default), `update_asked` and `update_found`.

## Decisions
- Only a hint: the program downloads and replaces nothing.
- `curl.exe` of Windows instead of an HTTP crate: no TLS library in the program. Drawback: Windows 10 before version 1803 has no curl, and the hint never appears there.
- The redirect instead of the GitHub API: no JSON, and no limit on requests.
- Without a connection the next start asks again.
- GitHub sees the IP address, as with any visit. Nothing about the game or the player is sent.

## Usage / Verification
```bash
make lint test
```

## Follow-ups
- See the hint with a real release.
