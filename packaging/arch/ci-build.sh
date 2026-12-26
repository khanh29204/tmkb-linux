#!/bin/sh
# Builds the Arch package from this checkout inside an archlinux container.
# Run as root from the repository root. Output: dist/*.pkg.tar.zst
# Set CI_CACHE to an absolute path to reuse downloads and build output.
set -eu
repo="$(pwd)"
# Build and test needs; vulkan-swrast stands in for vulkan-driver in the container.
pacman -Syu --noconfirm --needed base-devel git rust libpulse systemd-libs vulkan-icd-loader vulkan-swrast \
  libxkbcommon libxkbcommon-x11 wayland libxcb fontconfig freetype2
git config --system --add safe.directory '*'
useradd -m builder 2>/dev/null || true
# A fixed build directory: a path that changes every run can end up in the
# compiler flags and force every dependency to build again.
work=/tmp/tmkb-build
rm -rf "$work" && mkdir -p "$work"
cp packaging/arch/PKGBUILD packaging/arch/tmkb-linux.install "$work/"
# Build the checked-out commit instead of the release tag.
sed -i "s|^source=.*|source=(\"\$pkgname::git+file://$repo#commit=$(git rev-parse HEAD)\")|" "$work/PKGBUILD"
chown -R builder "$work"
# Optional cache dir (cargo registry, cargo target) kept between CI runs.
envs=""
if [ -n "${CI_CACHE:-}" ]; then
  mkdir -p "$CI_CACHE/cargo" "$CI_CACHE/target"
  chown -R builder "$CI_CACHE"
  envs="CARGO_HOME=$CI_CACHE/cargo CARGO_TARGET_DIR=$CI_CACHE/target"
fi
su builder -c "cd '$work' && env $envs makepkg --noconfirm"
# Keep only third-party build output in the cache; our own crates change
# every commit and would only make the cache bigger.
if [ -n "${CI_CACHE:-}" ]; then
  for p in release debug; do
    rm -rf "$CI_CACHE/target/$p/incremental" "$CI_CACHE/target/$p"/deps/*tmkb* \
      "$CI_CACHE/target/$p"/.fingerprint/tmkb-* "$CI_CACHE/target/$p"/build/tmkb-*
  done
fi
mkdir -p dist
cp "$work"/*.pkg.tar.zst dist/
ls -1 dist
