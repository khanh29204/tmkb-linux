#!/bin/sh
# Builds a .deb with the app, the `tmkb` command and the udev rule.
# Needs: cargo, npm, libwebkit2gtk-4.1-dev, libgtk-3-dev, librsvg2-dev,
# libudev-dev, libpulse-dev.
set -eu
cd "$(dirname "$0")/.."
cargo build --release -p tmkb-cli
cd app
npm ci
npx tauri build --bundles deb
ls -1 ../target/release/bundle/deb/*.deb
