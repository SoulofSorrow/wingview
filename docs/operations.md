# Operations

## Tools

| Tool | Purpose |
| --- | --- |
| Rust 1.95 or later | Everything |
| Visual Studio with the C++ workload | Only on Windows: linker and resource compiler |
| `rustup target add x86_64-pc-windows-gnu` | Only on Linux: Windows target |
| MinGW-w64 (`gcc-mingw-w64-x86-64` on Debian and Ubuntu) | Only on Linux: linker and resource compiler for Windows |
| `protoc` (`protobuf-compiler` on Debian and Ubuntu, `winget install Google.Protobuf` on Windows) | Build script of `sc-telemetry-proto` |
| `cargo-about` | `make notices` |
| `tea`, logged in to the Gitea server | `make tag` |

`make build` uses the installed Rust toolchain on Windows and cross-compiles on other systems.

The first build downloads the Star Citizen SDK from GitHub at the tag given in `Cargo.toml`.

## Test without the game

```bash
make test
make demo
make mock      # prints address and passphrase; enter both with F2
```

`make test` needs TCP port 2943. Close WingView first if it shares its layout, otherwise `the_player_distributes_the_panels_and_opens_the_door` fails.

Test coverage (needs `cargo install cargo-llvm-cov` and `rustup component add llvm-tools-preview`):

```bash
cargo llvm-cov --locked --summary-only
```

The DPAPI code in `src/settings.rs` is compiled only on Windows, so a measurement on Linux leaves it out.

## Update to a new game version

1. Set the new SDK tag for all `sc-*` entries in `Cargo.toml`, and the dev-dependency `tonic` to the version the SDK uses.
2. Run `cargo update` for these crates, then `make lint test`.
3. Copy `LICENSE` and `NOTICE` of the SDK to `third_party/star-citizen/` if they changed.

## Release on Gitea

1. Set `version` in `Cargo.toml`, run `cargo check`, and add the section to `CHANGELOG.md`.
2. Run `make notices` if dependencies changed. Commit.
3. Run `make tag`. It stops on any error and removes the tag again if the release fails.

`make tag` needs the remote `origin` and a login (`tea login add`).

## Release on GitHub

Gitea mirrors the repository to GitHub, including tags. `.github/workflows/build.yml` runs there: each push to `main` is tested and packed on Windows, and each tag `v*` also becomes a release with the ZIP. So `make tag` publishes on both.

- Push only to Gitea. The mirror overwrites changes made on GitHub.
- If the token of the mirror is a classic token, it needs the scope `workflow`, otherwise GitHub refuses pushes that change the workflow.
- The tag must match the version in `Cargo.toml`.
- If `make tag` fails after the push, it removes the tag on Gitea. Look on GitHub whether a release was published by then, and delete it there.
