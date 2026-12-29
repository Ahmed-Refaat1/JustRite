.PHONY: all build run check integration windows linux macos-universal
all: build

build:
	cargo build --locked --release

run:
	cargo run --locked

check:
	cargo fmt --all --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace

integration:
	cargo run --locked -- --self-test

windows:
	cargo build --locked --release --target x86_64-pc-windows-gnu
	cargo run --release --locked -p justrite-packager

linux: build
	cargo run --release --locked -p justrite-packager -- linux

macos-universal: export MACOSX_DEPLOYMENT_TARGET = 11.0
macos-universal:
	cargo build --locked --release --target aarch64-apple-darwin --target x86_64-apple-darwin
	cargo run --release --locked -p justrite-packager -- macos-universal
