# G5KB protocol (TMKB / Kemove T63)

Worked out from the Windows app (`DeviceDriver.exe` and `KBAccess.dll`,
version 2.0.4.0) by static analysis only. Nothing below was captured from a
live keyboard yet, so treat every byte as "matches the Windows code", not
"tested on hardware".

## Transport

- USB `258a:010c`, interface 1, vendor collection usage page `0xff00`, usage 1.
- Every message is a 520-byte (`0x208`) **feature report with ID 6**:

  ```
  [0]  6          report id
  [1]  op         command (write) or 0x80 | command (read)
  [2]  a          argument (layer, profile...)
  [3]  b          second argument (multi-board keyboards only, 0 here)
  [4]  pages      ceil(len / 512)
  [5]  page       page index
  [6]  len_lo
  [7]  len_hi
  [8..520] data   up to 512 bytes
  ```

- Write: send one report per page.
- Read: send the header with `op = 0x80 | cmd`, then *get* feature report 6;
  data starts at byte 8.
- The DLL waits 20 ms before each report (7 ms for music frames) and retries a
  failed set three times, 50 ms apart.
- Multi-board mode splits the argument: `a = arg & 0xf`, `b = (arg >> 4) & 3`.
  The Windows app calls `SetMultiBoard` right after every `OpenDevice`, so it is
  always on. For the matrix the app passes `arg = (profile << 4) | layer`, with
  `profile` = the profile picked in the app minus 1 and `layer = 0`.
- The T63 has five on-board profiles (Fn+Q/W/E/R = 1-4, Fn+T = 0; hold Fn to
  see which key lights). Two bits of `b` can only reach four of them; which
  ones is not confirmed yet.

## Commands

| cmd  | data                          | length            |
|------|-------------------------------|-------------------|
| 0x82 | read only: firmware id (`a = 1`) | 6              |
| 0x03 | key matrix of layer `a`       | 126 × 4 = 504     |
| 0x04 | config table                  | 128               |
| 0x05 | macros                        | ≤ 4096            |
| 0x06 | per-key colors of custom profile `a` (0–5) | 378 = R[126] G[126] B[126] |
| 0x08 | music frame, write only       | 378 = 126 × [R, G, B] |
| 0x0a | color of each light mode      | 420 = 20 × 21; mode `m` color at `m*21` as [R, G, B] |

Color byte order is R, G, B. Checked on a real T63 for per-key colors (command 6: R[126], G[126], B[126]); the mode colors and music frames are assumed to use the same order.

## Config table (0x04)

| offset          | meaning |
|-----------------|---------|
| 0x09            | custom per-key light on |
| 0x0a            | light mode |
| 0x0b            | `0x20 + custom profile` |
| 0x0f            | disable Windows key |
| 0x16, 0x17      | written as `0x7f, 0x00` by every light change |
| 0x1f            | disable Alt+Tab |
| 0x20            | disable Alt+F4 |
| 0x38 + 2·mode   | brightness |
| 0x39 + 2·mode   | `speed << 4 \| (rainbow ? 7 : 0)`; mode 0 slot is `0xff, 0xff` |

Changing the light is read-modify-write of this table, then (single color
only) 80 ms later the mode color table.

## Key matrix slots (0x03)

Slot = `key_index` from the Windows layout (126 slots, the T63 uses 63). Checked against a real T63: its default map puts Esc in slot 1, Tab in 2, CapsLock in 3, LShift in 4 and LCtrl in 5. In general slot = `column × 6 + row + 1`, and columns run left to right on the board. On the T63 that puts RShift in 64, `/` in 88, ← in 65, ↓ in 83 and → in 89; a swap of RShift and `/` made with the Windows app changed exactly slots 64 and 88. Each slot is 4 bytes:

| bytes                 | action |
|-----------------------|--------|
| `0, mods, 0, hid`     | keyboard key (HID page 7) with modifier bits; a lone modifier is `0, bit, 0, 0` |
| `1, button, 1, 0`     | mouse: 1 left, 2 right, 3 middle, 4 forward, 5 back |
| `2, 0, hi, lo`        | consumer usage (volume, media, browser, calculator...) |
| `3, mode, times, n`   | run macro `n` `times` times (the Windows app always writes mode 1) |
| `0x0d, 0 \| 1, 0, 0`  | Fn / second Fn |
| `0, 0, 0, 0`          | disabled |

The Windows app keeps its four profiles on the PC and writes layer 0 only.

## Macros (0x05)

```
header: N × { u16 offset (from blob start), u16 length }   little endian
record: [name_len = 0] then events, 4 bytes each
event:  [type << 4 | released << 7 | delay >> 16 & 0xf, delay >> 8, delay, code]
```

Types: 1 key (HID code), 2 mouse buttons (bits 1, 2, 4, 8, 16), 5 wheel
(`1` up, `0xff` down). Limits: 100 macros, 4096 bytes, delay ≤ `0xfffff` ms.

## Firmware

The Windows app does not flash firmware itself; it downloads a separate
Windows updater. tmkb has SinoWealth ISP bootloader code (protocol from
sinowealth-kb-tool), but it is off for the T63: the FCC internal photos
(FCC ID 2A6LZ-T63) show a BYK916 controller, so the steps below do not apply
to it:

1. Feature report `[5, 0x75, 0, 0, 0, 0]` to the keyboard; it comes back as
   `0603:1020` or `0603:1021`, interface 0.
2. Report 5 commands: `0x55` enable firmware, `0x52` start read at address,
   `0x57` start write, `0x45` erase (then wait 2 s), `0x5a` reboot.
3. Report 6 carries 2048-byte pages: `0x72` read, `0x77` write.
4. Assumed flash layout: 61 440 bytes of firmware, 4096-byte bootloader
   (SH68F90). The T63's chip is not confirmed yet.

Flashing copies bytes 1..3 to `size - 4`, erases, writes, zeroes
`size - 4..size - 2`, reads everything back to verify, then enables the
firmware.

## Not supported

- DKS and per-key actuation settings appear only in the Windows app's file
  import; there is no device command for them in this protocol.
