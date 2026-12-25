# Contributing

1. Read [docs/README.md](docs/README.md) first.
2. Install the tools listed in [docs/operations.md](docs/operations.md).
3. Run `pre-commit install`.
4. Run `make lint test` before you commit.
5. Add a file in `docs/changes/` and a line in `CHANGELOG.md` for each change.

## Rules that come from the developer terms of the game

- WingView only reads. Do not call `trigger_game_action`.
- Do not store telemetry and do not send it anywhere but to the screen.
- Do not add artwork, logos or icons from the game, and do not use its names in the program name.
- Keep the program free of charge, without ads and paid features.

## Style

- Code, comments and commit messages in English. Text on screen in German.
- Every public item has a doc comment. No emojis.
- Nothing on the overview may look like a button.
