.PHONY: all build web server run check integration windows

all: build

build: web server

web:
	cd web && npm ci --no-audit --no-fund && npm run build

server:
	cargo build --locked --release

run: build
	cargo run --locked --release -- 127.0.0.1:3000

check:
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked
	cd web && npm run check

integration:
	bash tests/integration.sh

windows: web
	cargo build --locked --release --target x86_64-pc-windows-gnu --features desktop
	python3 desktop/package.py
