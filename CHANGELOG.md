# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), the versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.3.0] - 2026-12-26

### Added

- Window "Eigene Seiten bearbeiten" for the own deck pages of WingPad. See [docs/changes/2026-12-26-own-pages.md](docs/changes/2026-12-26-own-pages.md).
- Screenshots in the README. See [docs/changes/2026-12-26-readme-screenshots.md](docs/changes/2026-12-26-readme-screenshots.md).
- Hint at a new version, at most once a day. The menu switches it off. See [docs/changes/2026-12-26-update-check.md](docs/changes/2026-12-26-update-check.md).
- Alert sounds. The window "Tonausgabe" switches them on and off and selects the sound device. See [docs/changes/2026-12-26-sound-output.md](docs/changes/2026-12-26-sound-output.md).
- Alerts when the player goes down and when fuel runs low. See [docs/changes/2026-12-26-sound-output.md](docs/changes/2026-12-26-sound-output.md).

### Changed

- GitHub builds and tests each push to `main` and publishes a release for each tag. See [docs/changes/2026-12-26-github-releases.md](docs/changes/2026-12-26-github-releases.md).

### Fixed

- `make build` and `make package` work on Windows with the usual Rust toolchain. See [docs/changes/2026-12-26-build-on-windows.md](docs/changes/2026-12-26-build-on-windows.md).

## [0.2.0] - 2026-12-25

### Added

- WingView and WingPad share one layout: the player decides which panels the PC shows and which the tablet. See [docs/changes/2026-12-25-shared-layout.md](docs/changes/2026-12-25-shared-layout.md).

- Tests for the window, the connection errors and the values in every panel. See [docs/changes/2026-12-25-close-test-gaps.md](docs/changes/2026-12-25-close-test-gaps.md).

### Changed

- The panels that are left fill the window and become larger. Upright windows have two columns. See [docs/changes/2026-12-25-shared-layout.md](docs/changes/2026-12-25-shared-layout.md).

### Fixed

- The two input fields of the settings are linked to their labels for screen readers. See [docs/changes/2026-12-25-close-test-gaps.md](docs/changes/2026-12-25-close-test-gaps.md).

## [0.1.0] - 2026-12-25

### Added

- First version: ship and player on one screen, alerts, demo, encrypted passphrase. See [docs/changes/2026-12-25-initial-app.md](docs/changes/2026-12-25-initial-app.md).
