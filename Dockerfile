# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends libasound2-dev libudev-dev \
    && rm -rf /var/lib/apt/lists/*

# Mirror the relative path in the game's Cargo.toml and the sibling backend workspace.
WORKDIR /build/game/i-cast-fireball
COPY --from=bevy_ratatui /Cargo.toml /PersonalProjects/bevy_ratatui/
COPY --from=bevy_ratatui /src/ /PersonalProjects/bevy_ratatui/src/
COPY --from=ratatui-alacritty /Cargo.toml /PersonalProjects/ratatui-alacritty/
COPY --from=ratatui-alacritty /alacritty/ /PersonalProjects/ratatui-alacritty/alacritty/
COPY --from=ratatui-alacritty /alacritty_terminal/ /PersonalProjects/ratatui-alacritty/alacritty_terminal/
COPY i-cast-fireball/Cargo.toml i-cast-fireball/Cargo.lock ./
COPY i-cast-fireball/src/ src/
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,target=/build/game/i-cast-fireball/target,sharing=locked \
    cargo build --release --locked --bin i-cast-fireball \
    && install -m755 target/release/i-cast-fireball /usr/local/bin/i-cast-fireball

FROM debian:bookworm AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    fonts-dejavu-core libasound2 libegl1 libgl1-mesa-dri libglx-mesa0 libudev1 \
    libwayland-client0 libwayland-cursor0 libwayland-egl1 libx11-6 libxcursor1 \
    libxi6 libxkbcommon-x11-0 libxrandr2 && rm -rf /var/lib/apt/lists/*
RUN groupadd -g 1001 appgroup && useradd -u 1001 -g appgroup -m appuser
COPY --from=build /usr/local/bin/i-cast-fireball /usr/local/bin/
COPY assets/ /usr/local/bin/assets/
USER appuser
ENTRYPOINT ["/usr/local/bin/i-cast-fireball"]

FROM runtime AS appimage
USER root
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl file \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /appimage
ARG APPIMAGETOOL_VERSION=1.9.1
RUN curl -fL --retry 3 \
    "https://github.com/AppImage/appimagetool/releases/download/${APPIMAGETOOL_VERSION}/appimagetool-$(uname -m).AppImage" \
    -o appimagetool.AppImage \
    && chmod +x appimagetool.AppImage \
    && ./appimagetool.AppImage --appimage-extract
RUN mkdir -p AppDir/usr/bin AppDir/usr/lib AppDir/usr/share /out \
    && cp /usr/local/bin/i-cast-fireball AppDir/usr/bin/ \
    && cp -a /usr/local/bin/assets AppDir/usr/bin/ \
    && cp -L /usr/lib/*-linux-gnu/libasound.so.2 AppDir/usr/lib/libasound.so.2 \
    && cp -a /usr/share/alsa AppDir/usr/share/alsa
COPY assets/images/Muffin.png AppDir/i-cast-fireball.png
COPY <<'EOF' AppDir/AppRun
#!/bin/sh
set -eu
APPDIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
# Keep the host ALSA library paired with its PipeWire/PulseAudio plugins.
ALSA_LIB_DIR="$APPDIR/usr/lib"
for libdir in /usr/lib/"$(uname -m)"-linux-gnu /lib/"$(uname -m)"-linux-gnu \
    /usr/lib64 /usr/lib /lib64 /lib; do
    if [ -r "$libdir/libasound.so.2" ]; then
        ALSA_LIB_DIR="$libdir"
        break
    fi
done
export LD_LIBRARY_PATH="${LD_LIBRARY_PATH:+$LD_LIBRARY_PATH:}$ALSA_LIB_DIR"
# Preserve the host's device routing and any explicit ALSA overrides.
if [ -z "${ALSA_CONFIG_DIR:-}" ] && [ ! -r /usr/share/alsa/alsa.conf ]; then
    export ALSA_CONFIG_DIR="$APPDIR/usr/share/alsa"
fi
if [ -z "${ALSA_CONFIG_PATH:-}" ] && [ -n "${ALSA_CONFIG_DIR:-}" ]; then
    export ALSA_CONFIG_PATH="$ALSA_CONFIG_DIR/alsa.conf"
fi
cd "$APPDIR/usr/bin"
exec ./i-cast-fireball "$@"
EOF
COPY <<'EOF' AppDir/i-cast-fireball.desktop
[Desktop Entry]
Type=Application
Name=I Cast Fireball
Exec=i-cast-fireball
Icon=i-cast-fireball
Terminal=false
Categories=Game;
EOF
RUN chmod +x AppDir/AppRun \
    && ARCH="$(uname -m)" ./squashfs-root/AppRun --no-appstream \
        AppDir /out/i-cast-fireball.AppImage

# Export with: just package
# The tagged Linux container is built by the linux Bake target.
FROM scratch AS artifact
COPY --from=appimage /out/ /
