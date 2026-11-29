#!/bin/sh
# Tests for scripts/setup.sh and bin/rutter. Run: sh tests/package_test.sh
set -u

repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

assert_eq() {
	if [ "$2" = "$3" ]; then
		printf 'ok   %s\n' "$1"
	else
		failures=$((failures + 1))
		printf 'FAIL %s\n  expected:\n%s\n  actual:\n%s\n' "$1" "$2" "$3"
	fi
}

# A package root with copies of the two scripts and stand-in sources.
package() {
	pkg="$work/$1"
	mkdir -p "$pkg/scripts" "$pkg/bin" "$pkg/src" "$pkg/skills/rutter/references"
	cp "$repo/scripts/setup.sh" "$pkg/scripts/setup.sh"
	cp "$repo/bin/rutter" "$pkg/bin/rutter"
	: >"$pkg/src/main.rs"
	: >"$pkg/Cargo.toml"
	: >"$pkg/Cargo.lock"
	: >"$pkg/skills/rutter/SKILL.md"
	: >"$pkg/skills/rutter/references/pi.md"
}

# A binary in the package that prints its arguments, one per line.
built() {
	mkdir -p "$pkg/target/release"
	cat >"$pkg/target/release/rutter" <<-'EOF'
		#!/bin/sh
		for arg in "$@"; do printf 'arg:%s\n' "$arg"; done
	EOF
	chmod +x "$pkg/target/release/rutter"
}

# A directory of stand-in commands for PATH.
tools() {
	tools="$work/$1-tools"
	mkdir -p "$tools"
	for tool in dirname find head tr wc; do
		ln -s "$(command -v "$tool")" "$tools/$tool"
	done
}

test_wrapper_runs_the_built_binary_with_its_arguments() {
	package wrapper-runs
	built
	tools wrapper-runs
	assert_eq "wrapper runs the built binary with its arguments" \
		"arg:search
arg:--keyword
arg:harbor" \
		"$(PATH="$tools" /bin/sh "$pkg/bin/rutter" search --keyword harbor 2>&1)"
}

test_wrapper_passes_each_argument_through_unchanged() {
	package wrapper-arguments
	built
	tools wrapper-arguments
	assert_eq "wrapper passes each argument through unchanged" \
		"arg:search
arg:two words
arg:
arg:--keyword" \
		"$(PATH="$tools" /bin/sh "$pkg/bin/rutter" search "two words" "" --keyword 2>&1)"
}

test_wrapper_without_a_binary_says_it_is_not_built() {
	package wrapper-unbuilt
	tools wrapper-unbuilt
	output=$(PATH="$tools" /bin/sh "$pkg/bin/rutter" sessions 2>&1 >/dev/null)
	status=$?
	root=$(cd "$pkg" && pwd -P)
	assert_eq "wrapper without a binary says it is not built" \
		"1 rutter is not built yet in $root. It builds at session start, which takes up to a few minutes. If it stays unbuilt, run: sh $root/scripts/setup.sh" \
		"$status $output"
}

# A cargo that records its arguments, then succeeds or fails as told.
with_cargo() {
	printf '#!/bin/sh\nprintf "%%s\\n" "$*" >>"%s/cargo.log"\nexit %s\n' "$work/$1" "$2" >"$tools/cargo"
	chmod +x "$tools/cargo"
}

test_setup_builds_a_missing_binary() {
	package setup-missing
	tools setup-missing
	with_cargo setup-missing 0
	PATH="$tools" /bin/sh "$pkg/scripts/setup.sh"
	status=$?
	root=$(cd "$pkg" && pwd -P)
	assert_eq "setup builds a missing binary" \
		"0 build --release --locked --quiet --manifest-path $root/Cargo.toml --target-dir $root/target" \
		"$status $(cat "$work/setup-missing/cargo.log" 2>&1)"
}

test_setup_leaves_a_binary_newer_than_its_sources() {
	package setup-fresh
	touch -t 202601010000 "$pkg/src/main.rs" "$pkg/Cargo.toml" "$pkg/Cargo.lock" \
		"$pkg/skills/rutter/SKILL.md" "$pkg/skills/rutter/references/pi.md"
	built
	tools setup-fresh
	with_cargo setup-fresh 0
	PATH="$tools" /bin/sh "$pkg/scripts/setup.sh"
	status=$?
	assert_eq "setup leaves a binary newer than its sources" \
		"0 no build" \
		"$status $(cat "$work/setup-fresh/cargo.log" 2>/dev/null || echo no build)"
}

test_setup_rebuilds_when_a_source_is_newer() {
	package setup-stale
	built
	touch -t 202601010000 "$pkg/target/release/rutter"
	tools setup-stale
	with_cargo setup-stale 0
	PATH="$tools" /bin/sh "$pkg/scripts/setup.sh"
	status=$?
	assert_eq "setup rebuilds when a source is newer" \
		"0 1" \
		"$status $(wc -l <"$work/setup-stale/cargo.log" | tr -d ' ')"
}

test_setup_rebuilds_when_a_skill_file_is_newer() {
	package setup-skill
	built
	touch -t 202601010000 "$pkg/src" "$pkg/src/main.rs" "$pkg/Cargo.toml" "$pkg/Cargo.lock" \
		"$pkg/skills/rutter" "$pkg/skills/rutter/references" "$pkg/skills/rutter/references/pi.md"
	touch -t 202601020000 "$pkg/target/release/rutter"
	touch -t 202601030000 "$pkg/skills/rutter/SKILL.md"
	tools setup-skill
	with_cargo setup-skill 0
	PATH="$tools" /bin/sh "$pkg/scripts/setup.sh"
	status=$?
	assert_eq "setup rebuilds when a skill file is newer" \
		"0 1" \
		"$status $(wc -l <"$work/setup-skill/cargo.log" | tr -d ' ')"
}

test_setup_without_cargo_exits_2_with_a_message() {
	package setup-no-cargo
	tools setup-no-cargo
	output=$(PATH="$tools" /bin/sh "$pkg/scripts/setup.sh" 2>&1)
	status=$?
	assert_eq "setup without cargo exits 2 with a message" \
		"2 rutter cannot build: cargo is not on PATH. Install a Rust toolchain, for example from https://rustup.rs, then start a new session." \
		"$status $output"
}

test_setup_with_a_failed_build_exits_2_with_a_message() {
	package setup-failed
	tools setup-failed
	with_cargo setup-failed 101
	output=$(PATH="$tools" /bin/sh "$pkg/scripts/setup.sh" 2>&1)
	status=$?
	assert_eq "setup with a failed build exits 2 with a message" \
		"2 rutter cannot build: cargo build failed with status 101. Run sh $(cd "$pkg" && pwd -P)/scripts/setup.sh to see its output." \
		"$status $output"
}

# Loads extensions/rutter.ts twice with recording stand-ins for pi, then reports
# how often PATH holds bin/ and which events the first load registered.
test_extension_adds_bin_to_the_path_once_and_registers_session_start() {
	if ! command -v bun >/dev/null 2>&1; then
		printf 'skip extension adds bin to the path once and registers session_start: bun is not on PATH\n'
		return
	fi
	bun=$(command -v bun)
	root=$(cd "$repo" && pwd -P)
	cat >"$work/extension-smoke.ts" <<-EOF
		import extension from "$root/extensions/rutter.ts";
		import { delimiter } from "node:path";
		const first: string[] = [];
		extension({ on: (event: string) => first.push(event) } as never);
		extension({ on: () => {} } as never);
		const entries = (process.env.PATH ?? "").split(delimiter);
		console.log("bin count " + entries.filter((entry) => entry === "$root/bin").length);
		console.log("bin last " + (entries[entries.length - 1] === "$root/bin"));
		console.log("events " + first.join(","));
	EOF
	assert_eq "extension adds bin to the path once and registers session_start" \
		"bin count 1
bin last true
events session_start" \
		"$(PATH=/usr/bin:/bin "$bun" "$work/extension-smoke.ts" 2>&1)"
}

test_wrapper_runs_the_built_binary_with_its_arguments
test_extension_adds_bin_to_the_path_once_and_registers_session_start
test_wrapper_passes_each_argument_through_unchanged
test_wrapper_without_a_binary_says_it_is_not_built
test_setup_builds_a_missing_binary
test_setup_leaves_a_binary_newer_than_its_sources
test_setup_rebuilds_when_a_source_is_newer
test_setup_rebuilds_when_a_skill_file_is_newer
test_setup_without_cargo_exits_2_with_a_message
test_setup_with_a_failed_build_exits_2_with_a_message

[ "$failures" -eq 0 ] || exit 1
