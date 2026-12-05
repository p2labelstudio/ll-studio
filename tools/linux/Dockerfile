# Builds the Linux desktop app (x86_64, glibc 2.36+: Debian 12, Ubuntu 22.04 and newer).
# Used by tools/linux/build.sh; the source is mounted, not copied.
FROM rust:1-bookworm
# Editions that link more system libraries name them in EXTRA.
ARG EXTRA=""
RUN apt-get update && apt-get install -y --no-install-recommends \
      pkg-config libssl-dev libdbus-1-dev libudev-dev libgtk-3-dev libxkbcommon-dev \
      libwayland-dev libgl1-mesa-dev curl ca-certificates $EXTRA \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
