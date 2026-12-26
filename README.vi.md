# tmkb-linux

English: [README.md](README.md)

Phần mềm cấu hình bàn phím **TMKB / Kemove T63** cho Linux, viết để hoạt động
giống bản Windows chính hãng. Gồm thư viện lõi viết bằng Rust, lệnh `tmkb` và
ứng dụng desktop giao diện Material 3 Expressive, vẽ trực tiếp bằng
[GPUI Kit](https://github.com/longbridge/gpui-kit) (không dùng web view). Ưu tiên Arch và Debian/Ubuntu. Giao diện tự chuyển sang tiếng
Việt khi hệ thống dùng tiếng Việt.

**Tình trạng:** dựng lại từ mã của bản Windows, chưa thử trên bàn phím thật.
Nên bắt đầu bằng các lệnh chỉ đọc ở dưới.

## Tính năng

| Bản Windows                                  | tmkb |
|----------------------------------------------|------|
| Hiệu ứng đèn, độ sáng, tốc độ, màu           | ✓ |
| Màu từng phím (6 profile tùy chỉnh)          | ✓ |
| Gán phím: phím, tổ hợp, chuột, media, macro, Fn | ✓ |
| Macro (ghi hoặc chỉnh tay)                   | ✓ |
| Chế độ nhạc                                  | ✓ (nghe từ monitor PulseAudio/PipeWire, hiệu ứng riêng) |
| Khóa Win / Alt+Tab / Alt+F4                  | ✓ |
| Profile                                      | ✓ xuất/nhập file JSON |
| Cập nhật firmware                            | đang tắt cho T63 (xem bên dưới) |
| DKS / hành trình phím                        | ✗ giao thức này không có |

## Cài đặt

### Gói dựng sẵn

Tải gói `.deb` và gói Arch ở [Releases](https://github.com/khanh29204/tmkb-linux/releases).
Mỗi lần đẩy lên `main` cũng build cả hai, nằm ở mục Artifacts của lần chạy trong tab Actions.

Để ra bản mới: đặt cùng một số phiên bản trong `Cargo.toml` và `packaging/arch/PKGBUILD`,
merge vào `main`, rồi push tag dạng `v0.1.0` từ một commit trên `main`.

### Arch

```sh
cd packaging/arch && makepkg -si
```

### Debian / Ubuntu

```sh
sudo apt install cargo libudev-dev libpulse-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libvulkan-dev libx11-xcb-dev libxcb1-dev libfontconfig-dev libfreetype-dev
packaging/build-deb.sh
sudo apt install ./target/release/bundle/deb/*.deb
```

Cả hai gói đều cài `70-tmkb.rules` để user thường mở được bàn phím mà không
cần root. Rút ra cắm lại bàn phím một lần sau khi cài.

## Ứng dụng giao diện

Sau khi cài, mở **TMKB** trong menu ứng dụng, hoặc chạy `tmkb-app`.
Nếu chưa cắm bàn phím, app mở ở chế độ demo và không gửi gì xuống.
App vẽ bằng Vulkan (X11 hoặc Wayland). Nếu app không mở được, kiểm tra máy đã
có driver Vulkan chưa (`vulkaninfo --summary`): `mesa-vulkan-drivers` trên
Debian/Ubuntu, `vulkan-radeon`, `vulkan-intel` hoặc `vulkan-nouveau` trên Arch.

## Dòng lệnh

```sh
tmkb list                          # các mẫu hỗ trợ và mẫu đang cắm
tmkb backup settings.json          # đọc toàn bộ cấu hình, không ghi gì
tmkb light get
tmkb light set --mode 1 --brightness 4 --color '#ff8800'
tmkb light set --mode 3 --speed 2  # không có --color: cầu vồng
tmkb color set all '#00aaff' --profile 0
tmkb key set CapsLock '{"type":"key","hid":41,"mods":0}'   # CapsLock -> Esc
tmkb key reset
tmkb lock --win true
tmkb macro examples/macros.json   # xem file này để biết định dạng
tmkb music
tmkb firmware backup t63.bin
tmkb firmware flash new.bin        # bắt gõ câu xác nhận
```

Thêm `--dry-run` để in ra các gói tin thay vì gửi xuống bàn phím.

## Firmware: đọc trước khi làm

- Luôn chạy `tmkb firmware backup` và giữ file trước khi nạp.
- `flash` chỉ nhận file đúng kích thước bộ nhớ flash và có reset vector hợp
  lệ, nạp xong sẽ đọc lại để kiểm tra.
- Đang tắt cho T63: ảnh mạch trong hồ sơ FCC cho thấy chip BYK916, không phải
  SinoWealth SH68F90 mà phần bootloader này viết cho. `tmkb firmware` sẽ từ
  chối cho tới khi file model có bố cục flash đã xác nhận.
- Không dùng trình cập nhật của Kemove (chỉ chạy trên Windows).

## Build từ mã nguồn

```sh
cargo test -p tmkb-core
cargo build --release -p tmkb-cli
cargo run -p tmkb-app
```

## Thêm bàn phím khác

Mỗi mẫu là một file JSON trong `devices/`. Bàn phím dùng cùng giao thức chỉ
cần thêm file có USB id, vị trí phím và các chế độ đèn. Xem
[docs/PROTOCOL.md](docs/PROTOCOL.md).

## Giấy phép

MIT. Xem [THIRD_PARTY.md](THIRD_PARTY.md) về mã và thư viện được dùng. Dự án
không liên quan đến Kemove hay TMKB.
