#!/bin/sh
# Builds the Arch package from this checkout inside an archlinux container.
# Run as root from the repository root. Output: dist/*.pkg.tar.zst
# Set CI_CACHE to an absolute path to reuse downloads and build output.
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
# Optional cache dir (cargo registry, npm, cargo target) kept between CI runs.
envs=""
if [ -n "${CI_CACHE:-}" ]; then
  mkdir -p "$CI_CACHE/cargo" "$CI_CACHE/npm" "$CI_CACHE/target"
  chown -R builder "$CI_CACHE"
  envs="CARGO_HOME=$CI_CACHE/cargo npm_config_cache=$CI_CACHE/npm CARGO_TARGET_DIR=$CI_CACHE/target"
fi
su builder -c "cd '$work' && env $envs makepkg --noconfirm"
mkdir -p dist
cp "$work"/*.pkg.tar.zst dist/
ls -1 dist
