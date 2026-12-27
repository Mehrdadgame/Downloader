.PHONY: test rust app clean

test:
	cargo test --offline --manifest-path rust-core/Cargo.toml

rust:
	cp rust-core/include/linkharbor_core.h macos-app/CLangBridge/linkharbor_core.h
	MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --offline --release --manifest-path rust-core/Cargo.toml

app:
	bash scripts/build_app.sh

clean:
	rm -rf dist rust-core/target macos-app/.build
