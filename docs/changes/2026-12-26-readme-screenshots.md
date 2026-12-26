---
date: 2026-12-26
type: docs
scope: readme
files: [README.md, README.de.md, docs/images/flight.jpg, docs/images/alert.jpg, docs/images/on-foot.jpg, docs/images/own-pages.jpg]
breaking: false
---
# Screenshots in the README

## Context

The pages of the repository on Gitea and GitHub showed only text.

## Change

- Both READMEs show four pictures from `docs/images/`, with demo data only.

## Decisions

- JPEG, 1280 pixels wide, to keep the repository small. The ZIP file of a release holds the README without the pictures.

## Usage / Verification

- `make demo` shows the same flight; the missile comes at second 40, the walk at second 100. The window for own pages also needs a connected WingPad.
