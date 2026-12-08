#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
platform=${1:-}
case "$platform" in
    windows|linux) ;;
    *) echo "Usage: $0 windows|linux" >&2; exit 2 ;;
esac

mkdir -p dist
stage=$(mktemp -d "dist/.$platform.XXXXXX")
trap 'rm -rf "$stage"' EXIT
bundle="$stage/$platform"
mkdir "$bundle"

if [ "$platform" = windows ]; then
    target=x86_64-pc-windows-gnu
    target_dir=${CARGO_TARGET_DIR:-i-cast-fireball/target}
    cargo build --release --locked --bin i-cast-fireball --manifest-path i-cast-fireball/Cargo.toml \
        --target "$target" --target-dir "$target_dir"
    cp "$target_dir/$target/release/i-cast-fireball.exe" "$bundle/"
    cp -R assets "$bundle/"
    mingw_bin=${MINGW_BIN:-/usr/x86_64-w64-mingw32/bin}
    cp "$mingw_bin/libstdc++-6.dll" "$mingw_bin/libgcc_s_seh-1.dll" \
        "$mingw_bin/libwinpthread-1.dll" "$bundle/"
    printf '%s\r\n' '@echo off' '"%~dp0i-cast-fireball.exe" %*' 'exit /b %errorlevel%' \
        > "$bundle/i-cast-fireball-cli.cmd"
else
    docker buildx bake \
        --allow=fs.read=../../PersonalProjects/bevy_ratatui \
        --allow=fs.read=../../PersonalProjects/ratatui-alacritty \
        --set "linux-appimage.output=type=local,dest=$bundle" linux-appimage
fi

archive="i-cast-fireball-$platform.zip"
(cd "$stage" && zip -qr "$archive" "$platform")
(
    flock 9
    rm -rf "dist/$platform"
    mv "$bundle" "dist/$platform"
    mv "$stage/$archive" "dist/$archive"
) 9<dist
