---
date: 2026-12-26
type: feature
scope: build, release
files: [.github/workflows/build.yml, Makefile, CHANGELOG.md, docs/README.md, docs/operations.md, README.md, README.de.md]
breaking: false
---
# Builds and releases on GitHub

## Context
Releases were built on a computer at home and published on Gitea, which mirrors to GitHub. They should be built on GitHub.

## Change
- `.github/workflows/build.yml`: tests and builds each push to `main`. A tag `v*` also publishes a release with the ZIP for Windows and the section of `CHANGELOG.md`.
- `Makefile`: `make notes` writes that section, for `make tag` and for GitHub. `make tag` only checks and pushes the tag; it no longer builds or publishes on Gitea and no longer needs `tea`. The ZIP contains the pictures of the README.
- READMEs: GitHub Issues as the contact for help and privacy, which the developer terms of the game require.

## Decisions
- Built on Windows, not cross-compiled: the tests then cover the Windows code (DPAPI, sound), and the program is built with the same toolchain as with `make build` on Windows.
- `make lint` does not run on GitHub: `make tag` runs it before, and a newer Clippy there must not stop a release.
- The job is skipped outside of github.com, because Gitea can run workflows from this folder, too.
- Only actions by GitHub itself are used, and the token of the run is given only to the step that publishes.

## Usage / Verification
Push to `main` and look at the tab **Actions** on GitHub. Release: see [../operations.md](../operations.md).

## Follow-ups
- The first tag has yet to show that publishing works.
