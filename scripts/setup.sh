#!/bin/sh
# Builds target/release/rutter for bin/rutter when a source file is newer than it.
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd -P)
binary="$root/target/release/rutter"
if [ -x "$binary" ] &&
	[ -z "$(find "$root/src" "$root/skills/rutter" "$root/Cargo.toml" "$root/Cargo.lock" -newer "$binary" | head -n 1)" ]; then
	exit 0
fi
if ! command -v cargo >/dev/null 2>&1; then
	echo "rutter cannot build: cargo is not on PATH. Install a Rust toolchain, for example from https://rustup.rs, then start a new session." >&2
	exit 2
fi
cargo build --release --locked --quiet --manifest-path "$root/Cargo.toml" --target-dir "$root/target"
status=$?
if [ "$status" -ne 0 ]; then
	echo "rutter cannot build: cargo build failed with status $status. Run sh $root/scripts/setup.sh to see its output." >&2
	exit 2
fi
