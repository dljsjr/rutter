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
exec zig cc -target "$RUTTER_ZIG_TARGET" "$@"
