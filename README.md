# tmkb-linux

Linux app for **TMKB / Kemove T63** keyboards, written to behave like the
official Windows software. Rust core, a `tmkb` command, and a desktop app with
a Material 3 Expressive UI ([M3E](https://github.com/matraic/m3e) on Tauri).

Tiếng Việt: [README.vi.md](README.vi.md)

**Status:** built from the Windows code, not yet tested on a real keyboard.
Start with the read-only commands below.

## Features

| Windows app            | tmkb |
|------------------------|------|
| Light effects, brightness, speed, color | ✓ |
| Per-key colors (6 custom profiles) | ✓ |
| Key remap: keys, combos, mouse, media, macros, Fn | ✓ |
| Macros (record or edit) | ✓ |
| Music mode | ✓ (PulseAudio/PipeWire monitor, own visual) |
| Disable Win / Alt+Tab / Alt+F4 | ✓ |
| Profiles | ✓ export/import as JSON |
| Firmware update | off for the T63 (see below) |
| DKS / actuation | ✗ not in this protocol |

## Install

### Prebuilt packages

Download the `.deb` and the Arch package from [Releases](https://github.com/khanh29204/tmkb-linux/releases).
Each push to `main` also builds both, as Artifacts of the run on the Actions tab.

To release, set the same version in `Cargo.toml` and `packaging/arch/PKGBUILD`,
merge to `main`, then push a tag such as `v0.1.0` from a commit on `main`.

### Arch

```sh
cd packaging/arch && makepkg -si
```

### Debian / Ubuntu

```sh
sudo apt install cargo npm libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libudev-dev libpulse-dev
packaging/build-deb.sh
sudo apt install ./target/release/bundle/deb/*.deb
```

Both packages install `70-tmkb.rules`, which lets your user open the keyboard
without root. Replug the keyboard once after installing.

## Desktop app

After installing, open **TMKB** from your app menu, or run `tmkb-app`.
Without a keyboard plugged in it opens in a demo mode that sends nothing.
If the window stays blank (seen with some GPU drivers and WebKitGTK), try
`WEBKIT_DISABLE_DMABUF_RENDERER=1 tmkb-app`.

## Command line

```sh
tmkb list                          # models and whether one is connected
tmkb backup settings.json          # read everything, change nothing
tmkb light get
tmkb light set --mode 1 --brightness 4 --color '#ff8800'
tmkb light set --mode 3 --speed 2  # no --color: rainbow
tmkb color set all '#00aaff' --profile 0
tmkb key set CapsLock '{"type":"key","hid":41,"mods":0}'   # CapsLock -> Esc
tmkb key reset
tmkb lock --win true
tmkb macro examples/macros.json   # see that file for the format
tmkb music
tmkb firmware backup t63.bin
tmkb firmware flash new.bin        # asks you to type a confirmation
```

Add `--dry-run` to print the packets instead of sending them.

## Firmware: read this first

- Always run `tmkb firmware backup` and keep the file before flashing.
- `flash` only takes an image of the exact flash size that starts with a
  valid reset vector, then reads it back to verify.
- Off for the T63: its FCC internal photos show a BYK916 controller, not the
  SinoWealth SH68F90 this bootloader code was written for. `tmkb firmware`
  refuses until a model file has a confirmed flash layout.
- Kemove's own updater is Windows-only and is not used.

## Build from source

```sh
cargo test -p tmkb-core
cargo build --release -p tmkb-cli
cd app && npm ci && npx tauri dev
```

## Adding a keyboard

Models are JSON files in `devices/`. A new board on the same protocol needs a
file with its USB ids, key positions and light modes. See
[docs/PROTOCOL.md](docs/PROTOCOL.md).

## License

MIT. See [THIRD_PARTY.md](THIRD_PARTY.md) for the code and libraries this
builds on. Not affiliated with Kemove or TMKB.
