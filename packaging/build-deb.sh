#!/bin/sh
# Builds a .deb with the app, the `tmkb` command and the udev rule.
# Needs: cargo, dpkg-deb, libudev-dev, libpulse-dev, libxkbcommon-dev,
# libxkbcommon-x11-dev, libwayland-dev, libvulkan-dev, libx11-xcb-dev,
# libxcb1-dev, libfontconfig-dev, libfreetype-dev.
# Output: target/release/bundle/deb/*.deb (the path the Tauri build used).
set -eu
cd "$(dirname "$0")/.."
cargo build --release -p tmkb-cli -p tmkb-app

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
arch=$(dpkg --print-architecture)
out=target/release/bundle/deb
root=target/release/bundle/deb-root
rm -rf "$root"
mkdir -p "$root/DEBIAN" "$out"

install -Dm755 -s target/release/tmkb-app "$root/usr/bin/tmkb-app"
install -Dm755 -s target/release/tmkb "$root/usr/bin/tmkb"
install -Dm644 packaging/udev/70-tmkb.rules "$root/usr/lib/udev/rules.d/70-tmkb.rules"
install -Dm644 packaging/linux/io.github.khanh29204.tmkb.desktop "$root/usr/share/applications/io.github.khanh29204.tmkb.desktop"
install -Dm644 app/icons/32x32.png "$root/usr/share/icons/hicolor/32x32/apps/io.github.khanh29204.tmkb.png"
install -Dm644 app/icons/128x128.png "$root/usr/share/icons/hicolor/128x128/apps/io.github.khanh29204.tmkb.png"
install -Dm644 app/icons/128x128@2x.png "$root/usr/share/icons/hicolor/256x256/apps/io.github.khanh29204.tmkb.png"
install -Dm644 LICENSE "$root/usr/share/doc/tmkb/copyright"
install -Dm644 THIRD_PARTY.md "$root/usr/share/doc/tmkb/THIRD_PARTY.md"
install -Dm755 packaging/debian/postinst "$root/DEBIAN/postinst"

# Same package name as the Tauri build ("tmkb"), so it upgrades in place.
# GPUI draws with Vulkan; mesa-vulkan-drivers gives the driver on most PCs.
cat > "$root/DEBIAN/control" <<EOF
Package: tmkb
Version: $version
Architecture: $arch
Maintainer: khanh29204 <https://github.com/khanh29204>
Section: utils
Priority: optional
Homepage: https://github.com/khanh29204/tmkb-linux
Depends: libc6, libgcc-s1, libpulse0, libudev1, libvulkan1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libx11-xcb1, libxcb1, libfontconfig1, libfreetype6
Recommends: mesa-vulkan-drivers
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Description: Keyboard configuration for TMKB/Kemove T63
 Lighting, key map, macros, music mode and firmware tools for TMKB/Kemove
 keyboards, plus the tmkb command line tool.
EOF

dpkg-deb --root-owner-group --build "$root" "$out/tmkb_${version}_${arch}.deb"
ls -1 "$out"/*.deb
