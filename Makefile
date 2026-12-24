APP        = Syncthing.app
BUNDLE_ID  = io.syncthing.native
BINARY     = syncthing-native
SYNCTHING  = assets/syncthing-binary/syncthing

.PHONY: bundle bundle-release run clean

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

clean:
	cargo clean
	rm -rf target/debug/$(APP) target/release/$(APP)

# ── internal ────────────────────────────────────────────────────────────────

_mkbundle:
	@rm -rf $(BUILD)/$(APP)
	@mkdir -p $(BUILD)/$(APP)/Contents/MacOS
	@mkdir -p $(BUILD)/$(APP)/Contents/Resources
	@cp $(BUILD)/$(BINARY) $(BUILD)/$(APP)/Contents/MacOS/$(BINARY)
	@cp $(SYNCTHING)       $(BUILD)/$(APP)/Contents/Resources/syncthing
	@cp bundle/Info.plist $(BUILD)/$(APP)/Contents/Info.plist
	@echo "Built $(BUILD)/$(APP)"
