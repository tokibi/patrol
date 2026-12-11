APP_NAME := Patrol
# build: a Debug build (Patrol Dev.app). release / install: a build with the release configuration (Patrol.app)
DEV_APP_PATH := $(CURDIR)/target/debug/bundle/macos/$(APP_NAME) Dev.app
RELEASE_APP_PATH := $(CURDIR)/target/release/bundle/macos/$(APP_NAME).app
# The patterns for pkill -f and pgrep -f. With the first character as [P], the pattern does not match the recipe's own shell, which contains the pattern
DEV_PATTERN := $(CURDIR)/target/debug/bundle/macos/[P]atrol Dev.app/Contents/MacOS/
INSTALLED_PATTERN = $(INSTALL_DIR)/[P]atrol.app/Contents/MacOS/
RELEASE_CONFIG := src-tauri/tauri.release.conf.json
INSTALL_DIR ?= /Applications
VERSION ?=
BUILD_NUMBER ?= 1

.PHONY: help dev build release install package test verify e2e run stop restart clean

help: ## Show this list
	@awk 'BEGIN { FS = ":.*## " } /^[a-zA-Z_-]+:.*## / { printf "  %-8s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

dev: ## Start the app with the Vite dev server (hot reload)
	pnpm tauri dev

build: ## Debug build (Patrol Dev.app)
	pnpm tauri build --debug --bundles app

release: ## Release build (Patrol.app, with the release identifier)
	pnpm tauri build --bundles app --config $(RELEASE_CONFIG)

install: release ## Place the Release build in /Applications (change it with INSTALL_DIR) and launch it
	@$(MAKE) --no-print-directory stop-installed
	rm -rf "$(INSTALL_DIR)/$(APP_NAME).app"
	ditto "$(RELEASE_APP_PATH)" "$(INSTALL_DIR)/$(APP_NAME).app"
	open "$(INSTALL_DIR)/$(APP_NAME).app"

package: ## Zip a Universal Release app (VERSION=1.0.0 BUILD_NUMBER=1)
	./scripts/package-release.sh "$(VERSION)" "$(BUILD_NUMBER)"

test: ## Rust and UI tests
	pnpm test

verify: ## The full pre-commit verification (pnpm verify)
	pnpm verify

e2e: ## Playwright (WebKit) e2e tests
	pnpm e2e

run: ## Launch the Debug build
	@open "$(DEV_APP_PATH)"
	@sleep 1
	@pgrep -f "$(DEV_PATTERN)" > /dev/null && echo "$(APP_NAME) Dev running" || (echo "failed to start"; exit 1)

stop: ## Quit the running Debug build
	@pkill -f "$(DEV_PATTERN)" 2>/dev/null || true
	@while pgrep -f "$(DEV_PATTERN)" > /dev/null; do sleep 0.2; done

restart: stop run ## Quit, then launch (to pick up the result of build)

# Quits the app that install replaces (it also quits the Swift app's Patrol.app if it is in the same place)
.PHONY: stop-installed
stop-installed:
	@pkill -f "$(INSTALLED_PATTERN)" 2>/dev/null || true
	@while pgrep -f "$(INSTALLED_PATTERN)" > /dev/null; do sleep 0.2; done

clean: ## Delete target/ and dist-web/ (dist/, with the release zip, stays)
	rm -rf target dist-web
