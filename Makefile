SHELL := /bin/bash
.SHELLFLAGS := -eu -o pipefail -c
.DEFAULT_GOAL := help

VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
TAG := v$(VERSION)
TARGET := x86_64-pc-windows-gnu
# Windows builds with its own toolchain, any other system cross-compiles.
ifeq ($(OS),Windows_NT)
BUILD_FLAGS :=
EXE := target/release/wingview.exe
else
BUILD_FLAGS := --target $(TARGET)
EXE := target/$(TARGET)/release/wingview.exe
endif

.PHONY: help build test lint format demo mock notices package notes tag clean

help: ## Show the targets
	@grep -E '^[a-z]+:.*##' $(MAKEFILE_LIST) | sed 's/:.*## /\t/'

build: ## Build the Windows program
	cargo build --release --locked $(BUILD_FLAGS)

test: ## Run all tests
	cargo test --locked

lint: ## Check format and lints
	cargo fmt --check
	cargo clippy --all-targets --locked -- -D warnings

format: ## Format the code
	cargo fmt

demo: ## Show the demo on this computer
	cargo run --locked -- --demo

mock: ## Start a fake game that plays the demo flight
	cargo run --locked --example mock_game

notices: ## Write the licenses of all bundled crates (needs cargo-about)
	cargo about generate --locked --target $(TARGET) about.hbs -o third_party/CRATES.txt

package: build ## Pack the program and its licenses into dist/
	rm -rf dist
	mkdir -p dist/wingview-$(VERSION)
	cp $(EXE) LICENSE README.md README.de.md dist/wingview-$(VERSION)/
	cp -r third_party dist/wingview-$(VERSION)/
	cd dist && python3 -m zipfile -c wingview-$(VERSION)-windows.zip wingview-$(VERSION)

notes: ## Write the changelog section of the version to dist/notes.md
	@mkdir -p dist
	@awk -v v="$(VERSION)" 'index($$0, "## [" v "]") == 1 {on=1; next} /^## \[/ {on=0} on' CHANGELOG.md > dist/notes.md
	@grep -q '[^[:space:]]' dist/notes.md || { echo "CHANGELOG.md has no section for $(VERSION)"; exit 1; }

tag: ## Check, tag and publish the version from Cargo.toml on Gitea (needs tea)
	@test -n "$(VERSION)" || { echo "version not found"; exit 1; }
	@test -z "$$(git status --porcelain)" || { echo "Working tree is not clean"; exit 1; }
	@! git rev-parse -q --verify "refs/tags/$(TAG)" >/dev/null || { echo "Tag $(TAG) exists already"; exit 1; }
	@git ls-remote origin >/dev/null || { echo "origin cannot be reached"; exit 1; }
	@test -z "$$(git ls-remote --tags origin "$(TAG)")" || { echo "Tag $(TAG) exists on origin"; exit 1; }
	@tea releases list --limit 1 >/dev/null || { echo "tea cannot reach the repository, run: tea login add"; exit 1; }
	$(MAKE) lint test package notes
	git tag -a "$(TAG)" -m "$(TAG)"
	git push origin "$(TAG)" || { git tag -d "$(TAG)"; exit 1; }
	tea releases create --tag "$(TAG)" --title "$(TAG)" --note-file dist/notes.md \
		--asset dist/wingview-$(VERSION)-windows.zip \
		|| { tea releases delete --confirm "$(TAG)" || true; \
			git push origin ":refs/tags/$(TAG)"; git tag -d "$(TAG)"; exit 1; }

clean: ## Remove build output
	cargo clean
	rm -rf dist
