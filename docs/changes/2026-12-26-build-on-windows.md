---
date: 2026-12-26
type: fix
scope: build
files: [Makefile, .cargo/config.toml, README.md, README.de.md, docs/operations.md]
breaking: false
---
# Build on Windows without the GNU target

## Context
`make build` always built for `x86_64-pc-windows-gnu`, because the program was cross-compiled on Linux so far. On Windows with the usual MSVC toolchain it stopped with "can't find crate for `core`".

## Change
- `Makefile`: on Windows, `build` and `package` use the installed toolchain and `target/release/wingview.exe`. Other systems build for the GNU target as before.
- `.cargo/config.toml`: MSVC builds link the C runtime statically, so the program runs without the Visual C++ runtime.

## Decisions
- Rejected `rustup target add x86_64-pc-windows-gnu` on Windows: it also needs MinGW-w64 there.
- `make notices` keeps the GNU target on every system, so that the list does not depend on the computer.

## Usage / Verification
```bash
make build
```

`protoc` is still needed on every system, see [operations.md](../operations.md).
