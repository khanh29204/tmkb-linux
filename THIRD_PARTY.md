# Third-party notices

## sinowealth-kb-tool

`crates/tmkb-core/src/isp.rs` ports the SinoWealth ISP bootloader protocol from
[sinowealth-kb-tool](https://github.com/carlossless/sinowealth-kb-tool).

```
Copyright 2023 Karolis Stasaitis

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the “Software”), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED “AS IS”, WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

## GPUI Kit

The app UI is built with [GPUI Kit](https://github.com/longbridge/gpui-kit)
(`gpui-kit`, Apache License 2.0, Longbridge) on [GPUI](https://github.com/zed-industries/gpui)
(Apache License 2.0, Zed Industries). Its bundled Lucide icons are ISC licensed.

## Material design

The colors in `app/src/theme.rs` are the Material 3 roles that
[M3E](https://github.com/matraic/m3e) (MIT License, by matraic) generates from
the app's seed color, kept so the look matches the earlier M3E version. The
icons in `app/assets/icons` are Material Symbols (Apache License 2.0, Google),
taken from `@m3e/icons` and bundled so the app needs no network.

## Kemove

No images, sounds, texts or binaries from the Kemove Windows software are
included. The keyboard layout in `devices/tmkb-t63.json` (key positions and
codes) was written from the layout data the Windows app uses.
