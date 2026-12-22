# Stellar Guilds — developer tasks
CARGO ?= cargo
CONTRACT_DIR := contracts/guild-vault
WASM := target/wasm32v1-none/release/guild_vault.wasm
DIRECTORY_WASM := target/wasm32v1-none/release/guild_directory.wasm
MAX_WASM_KB := 60

.PHONY: all build test fmt fmt-check lint check wasm size clean

all: check

## Compile both contracts for the Soroban VM (wasm32v1-none).
build:
	stellar contract build

## Run the unit test suite.
test:
	$(CARGO) test

## Format the workspace.
fmt:
	$(CARGO) fmt

## Verify formatting without rewriting files.
fmt-check:
	$(CARGO) fmt --check

## Lint with warnings denied.
lint:
	$(CARGO) clippy --all-targets -- -D warnings

## Everything CI runs.
check: fmt-check lint test

## Fail if either contract exceeds the size budget.
size: build
	@for file in $(WASM) $(DIRECTORY_WASM); do \
		size=$$(wc -c < $$file); \
		echo "$$file: $$size bytes"; \
		if [ $$size -gt $$(( $(MAX_WASM_KB) * 1024 )) ]; then \
			echo "ERROR: $$file exceeds $(MAX_WASM_KB) KiB budget" >&2; exit 1; \
		fi; \
	done

clean:
	$(CARGO) clean
