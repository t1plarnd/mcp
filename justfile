set shell := ["bash", "-cu"]

default: build

build:
    cargo build --workspace --all-targets

test:
    cargo test --workspace --all-targets

lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all --check

run-cli *ARGS:
    cargo run -p steam-cli -- {{ARGS}}

run-mcp *ARGS:
    cargo run -p steam-mcp -- {{ARGS}}
