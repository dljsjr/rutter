#!/usr/bin/env sh
set -eu

# cc-rs supplies a Rust triple that Zig does not accept.
for arg; do
	shift
	case "$arg" in
	--target=*) ;;
	*) set -- "$@" "$arg" ;;
	esac
done
# Match Clang's default for C objects that Rust links without Zig's UBSan runtime.
exec zig cc -target "$RUTTER_ZIG_TARGET" -fno-sanitize=undefined "$@"
