.PHONY: all build run check integration windows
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
