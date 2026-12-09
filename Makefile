APP_NAME := Patrol
# build: Debugビルド(Patrol Dev.app)。release / install: リリース用の設定のビルド(Patrol.app)
DEV_APP_PATH := $(CURDIR)/target/debug/bundle/macos/$(APP_NAME) Dev.app
RELEASE_APP_PATH := $(CURDIR)/target/release/bundle/macos/$(APP_NAME).app
# pkill -f と pgrep -f のパターン。先頭の文字を [P] にしておくと、パターンを含む recipe 自身のシェルには一致しない
DEV_PATTERN := $(CURDIR)/target/debug/bundle/macos/[P]atrol Dev.app/Contents/MacOS/
INSTALLED_PATTERN = $(INSTALL_DIR)/[P]atrol.app/Contents/MacOS/
RELEASE_CONFIG := src-tauri/tauri.release.conf.json
INSTALL_DIR ?= /Applications
VERSION ?=
BUILD_NUMBER ?= 1

.PHONY: help dev build release install package test verify e2e run stop restart clean

help: ## この一覧を表示
	@awk 'BEGIN { FS = ":.*## " } /^[a-zA-Z_-]+:.*## / { printf "  %-8s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

dev: ## Vite の開発サーバーでアプリを起動(ホットリロード)
	pnpm tauri dev

build: ## Debug ビルド(Patrol Dev.app)
	pnpm tauri build --debug --bundles app

release: ## Release ビルド(Patrol.app、リリース用の識別子)
	pnpm tauri build --bundles app --config $(RELEASE_CONFIG)

install: release ## Release ビルドを /Applications(INSTALL_DIR で変更可)へ配置して起動
	@$(MAKE) --no-print-directory stop-installed
	rm -rf "$(INSTALL_DIR)/$(APP_NAME).app"
	ditto "$(RELEASE_APP_PATH)" "$(INSTALL_DIR)/$(APP_NAME).app"
	open "$(INSTALL_DIR)/$(APP_NAME).app"

package: ## UniversalなReleaseアプリをzip化(VERSION=1.0.0 BUILD_NUMBER=1)
	./scripts/package-release.sh "$(VERSION)" "$(BUILD_NUMBER)"

test: ## Rust と UI のテスト
	pnpm test

verify: ## コミット前の検証一式(pnpm verify)
	pnpm verify

e2e: ## Playwright(WebKit)の e2e テスト
	pnpm e2e

run: ## Debug ビルドを起動
	@open "$(DEV_APP_PATH)"
	@sleep 1
	@pgrep -f "$(DEV_PATTERN)" > /dev/null && echo "$(APP_NAME) Dev running" || (echo "failed to start"; exit 1)

stop: ## 起動中の Debug ビルドを終了
	@pkill -f "$(DEV_PATTERN)" 2>/dev/null || true
	@while pgrep -f "$(DEV_PATTERN)" > /dev/null; do sleep 0.2; done

restart: stop run ## 終了→起動(build の結果の反映)

# install が置き換える先のアプリを終了する(Swift 版の Patrol.app も同じ場所にあれば終了する)
.PHONY: stop-installed
stop-installed:
	@pkill -f "$(INSTALLED_PATTERN)" 2>/dev/null || true
	@while pgrep -f "$(INSTALLED_PATTERN)" > /dev/null; do sleep 0.2; done

clean: ## target/ と dist-web/ を削除(Swift 版の build/ と dist/ は触らない)
	rm -rf target dist-web
