APP_NAME := Patrol
APP_PATH := build/Build/Products/Debug/$(APP_NAME).app
RELEASE_APP_PATH := build/Build/Products/Release/$(APP_NAME).app
INSTALL_DIR ?= /Applications
VERSION ?=
BUILD_NUMBER ?= 1

.PHONY: help gen build install test package run stop restart clean monitor snap

help: ## この一覧を表示
	@awk 'BEGIN { FS = ":.*## " } /^[a-zA-Z_-]+:.*## / { printf "  %-8s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

gen: ## project.yml から Xcode プロジェクトを生成
	xcodegen generate

build: ## Debug ビルド
	xcodebuild -project $(APP_NAME).xcodeproj -scheme $(APP_NAME) \
	  -configuration Debug -derivedDataPath build build

install: gen ## Release ビルドを /Applications(INSTALL_DIR で変更可)へ配置して起動
	xcodebuild -project $(APP_NAME).xcodeproj -scheme $(APP_NAME) \
	  -configuration Release -destination 'platform=macOS,arch=$(shell uname -m)' \
	  ONLY_ACTIVE_ARCH=YES -derivedDataPath build build
	@$(MAKE) --no-print-directory stop
	rm -rf "$(INSTALL_DIR)/$(APP_NAME).app"
	ditto "$(RELEASE_APP_PATH)" "$(INSTALL_DIR)/$(APP_NAME).app"
	open "$(INSTALL_DIR)/$(APP_NAME).app"

test: ## Core モジュールのユニットテスト
	cd Core && swift test

package: ## UniversalなReleaseアプリをzip化
	./scripts/package-release.sh "$(VERSION)" "$(BUILD_NUMBER)"

run: ## アプリを起動
	@open $(APP_PATH)
	@sleep 1
	@pgrep -x $(APP_NAME) > /dev/null && echo "$(APP_NAME) running (pid $$(pgrep -x $(APP_NAME)))" || (echo "failed to start"; exit 1)

stop: ## 起動中のアプリを終了
	@pkill -x $(APP_NAME) 2>/dev/null || true
	@while pgrep -x $(APP_NAME) > /dev/null; do sleep 0.2; done

restart: stop run ## 終了→起動(コード変更の反映)

clean: ## build ディレクトリを削除
	rm -rf build

monitor: ## CPU 張り付きを監視して sample を採取
	./scripts/freeze-monitor.sh

snap: ## パネル内容を build/panel.png に保存(DEBUGビルドのフック経由)
	./scripts/snap.sh
