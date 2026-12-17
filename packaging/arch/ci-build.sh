#!/bin/sh
# Builds the Arch package from this checkout inside an archlinux container.
# Run as root from the repository root. Output: dist/*.pkg.tar.zst
set -eu
repo="$(pwd)"
pacman -Syu --noconfirm --needed base-devel git rust npm webkit2gtk-4.1 gtk3 libpulse systemd-libs
git config --system --add safe.directory '*'
useradd -m builder 2>/dev/null || true
work="$(mktemp -d)"
cp packaging/arch/PKGBUILD packaging/arch/tmkb-linux.install "$work/"
# Build the checked-out commit instead of the release tag.
sed -i "s|^source=.*|source=(\"\$pkgname::git+file://$repo#commit=$(git rev-parse HEAD)\")|" "$work/PKGBUILD"
chown -R builder "$work"
su builder -c "cd '$work' && makepkg --noconfirm"
mkdir -p dist
cp "$work"/*.pkg.tar.zst dist/
ls -1 dist
