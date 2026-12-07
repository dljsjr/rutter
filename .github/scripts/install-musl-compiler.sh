#!/usr/bin/env sh
set -eu

case "$TARGET" in
x86_64-unknown-linux-musl) zig_target=x86_64-linux-musl ;;
i686-unknown-linux-musl) zig_target=x86-linux-musl ;;
aarch64-unknown-linux-musl) zig_target=aarch64-linux-musl ;;
*)
	printf 'No musl C compiler for %s\n' "$TARGET" >&2; exit 1
	;;
esac

arch=$(uname -m)
case "$arch" in
x86_64) sha256=02aa270f183da276e5b5920b1dac44a63f1a49e55050ebde3aecc9eb82f93239 ;;
aarch64) sha256=958ed7d1e00d0ea76590d27666efbf7a932281b3d7ba0c6b01b0ff26498f667f ;;
*)
	printf 'No Zig archive for %s\n' "$arch" >&2; exit 1
	;;
esac

version=0.15.2
name=zig-$arch-linux-$version
stage=$(mktemp -d "$RUNNER_TEMP/rutter-zig.XXXXXX")
archive=$stage/$name.tar.xz
curl --proto '=https' --proto-redir '=https' --fail --silent --show-error \
	--location --retry 3 --max-time 120 --output "$archive" \
	"https://ziglang.org/download/$version/$name.tar.xz"
printf '%s  %s\n' "$sha256" "$archive" | sha256sum --check --strict
tar -xJf "$archive" -C "$stage"

printf '%s\n' "$stage/$name" >>"$GITHUB_PATH"
key=$(printf '%s' "$TARGET" | tr '-' '_')
printf 'RUTTER_ZIG_TARGET=%s\nCC_%s=%s/.github/scripts/zig-musl-cc.sh\nAR_%s=zig ar\n' \
	"$zig_target" "$key" "$GITHUB_WORKSPACE" "$key" >>"$GITHUB_ENV"
