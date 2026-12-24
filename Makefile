APP       = SyncBar.app
BUNDLE_ID = de.weimo.syncbar
BINARY    = syncbar

.PHONY: bundle bundle-release run install clean

bundle: target/debug/$(BINARY)
	@$(MAKE) -s _mkbundle BUILD=target/debug

bundle-release: target/release/$(BINARY)
	@$(MAKE) -s _mkbundle BUILD=target/release

target/debug/$(BINARY):
	cargo build

target/release/$(BINARY):
	cargo build --release

run: bundle
	open target/debug/$(APP)

install: bundle-release
	rm -rf /Applications/$(APP)
	cp -r target/release/$(APP) /Applications/$(APP)

clean:
	cargo clean
	rm -rf target/debug/$(APP) target/release/$(APP)

# ── internal ────────────────────────────────────────────────────────────────

_mkbundle:
	@rm -rf $(BUILD)/$(APP)
	@mkdir -p $(BUILD)/$(APP)/Contents/MacOS
	@mkdir -p $(BUILD)/$(APP)/Contents/Resources
	@cp $(BUILD)/$(BINARY)                    $(BUILD)/$(APP)/Contents/MacOS/$(BINARY)
	@cp bundle/Info.plist                     $(BUILD)/$(APP)/Contents/Info.plist
	@cp assets/syncthing-binary/syncthing     $(BUILD)/$(APP)/Contents/Resources/syncthing
	@echo "Built $(BUILD)/$(APP)"
