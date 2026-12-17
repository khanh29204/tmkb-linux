//! Light settings. Offsets in the 128-byte config table (command 4) and the
//! color tables come from KBAccess.dll `SetLED`/`ReadLED`/`SetKeyColor` and
//! DeviceDriver.exe. Bytes not listed here are left as the keyboard reports
//! them (read, change, write back).

use serde::{Deserialize, Serialize};

use crate::g5kb::{CONFIG_LEN, KEY_COLORS_LEN, MATRIX_SLOTS, MODE_COLORS_LEN, MODE_COLOR_STRIDE};
use crate::Error;

pub mod off {
    /// 1 when a custom per-key profile is shown instead of a built-in effect.
    pub const CUSTOM_ON: usize = 0x09;
    pub const MODE: usize = 0x0a;
    /// 0x20 + custom profile index (0..=5).
    pub const CUSTOM_PROFILE: usize = 0x0b;
    /// Two bytes the Windows app always writes as 0x7f, 0x00 with SetLED.
    pub const LED_EXTRA: usize = 0x16;
    pub const DISABLE_WIN: usize = 0x0f;
    pub const DISABLE_ALT_TAB: usize = 0x1f;
    pub const DISABLE_ALT_F4: usize = 0x20;
    /// Per-mode settings, 2 bytes per mode: brightness, speed << 4 | color.
    pub const MODE_SLOTS: usize = 0x38;
}

/// Low nibble of a mode's second byte: 7 = colorful (rainbow), 0 = one color.
pub const COLORFUL: u8 = 7;
pub const MAX_MODE: u8 = 20;
pub const MAX_CUSTOM_PROFILE: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
    pub fn hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim_start_matches('#');
        if s.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Rgb { r: (v >> 16) as u8, g: (v >> 8) as u8, b: v as u8 })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightState {
    pub mode: u8,
    pub brightness: u8,
    pub speed: u8,
    pub colorful: bool,
    /// One color for the mode (used when `colorful` is false).
    pub color: Rgb,
    /// `Some(profile)` while a custom per-key profile is active.
    pub custom_profile: Option<u8>,
}

/// The config table, kept whole so unknown bytes survive a write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config(pub Vec<u8>);

impl Config {
    pub fn from_bytes(b: Vec<u8>) -> Result<Self, Error> {
        if b.len() != CONFIG_LEN {
            return Err(Error::Param("config table must be 128 bytes"));
        }
        Ok(Self(b))
    }

    pub fn mode(&self) -> u8 {
        self.0[off::MODE]
    }
    fn slot(mode: u8) -> usize {
        off::MODE_SLOTS + mode as usize * 2
    }
    pub fn brightness(&self, mode: u8) -> u8 {
        self.0[Self::slot(mode)]
    }
    pub fn speed(&self, mode: u8) -> u8 {
        self.0[Self::slot(mode) + 1] >> 4
    }
    pub fn colorful(&self, mode: u8) -> bool {
        self.0[Self::slot(mode) + 1] & 0x0f == COLORFUL
    }
    pub fn custom_profile(&self) -> Option<u8> {
        (self.0[off::CUSTOM_ON] != 0).then(|| self.0[off::CUSTOM_PROFILE].wrapping_sub(0x20))
    }

    /// What `SetLED` does: select `mode` and store its settings; also leaves
    /// custom per-key mode.
    pub fn set_mode(&mut self, mode: u8, brightness: u8, speed: u8, colorful: bool) -> Result<(), Error> {
        if mode > MAX_MODE {
            return Err(Error::Param("light mode out of range"));
        }
        self.0[off::CUSTOM_ON] = 0;
        self.0[off::MODE] = mode;
        self.0[off::MODE_SLOTS] = 0xff;
        self.0[off::MODE_SLOTS + 1] = 0xff;
        if mode > 0 {
            let s = Self::slot(mode);
            self.0[s] = brightness;
            self.0[s + 1] = (speed & 0x0f) << 4 | if colorful { COLORFUL } else { 0 };
        }
        self.0[off::LED_EXTRA] = 0x7f;
        self.0[off::LED_EXTRA + 1] = 0;
        Ok(())
    }

    /// What `SetKeyColor` does to the table: show custom profile `p`.
    pub fn set_custom_profile(&mut self, p: u8) -> Result<(), Error> {
        if p > MAX_CUSTOM_PROFILE {
            return Err(Error::Param("custom profile out of range"));
        }
        self.0[off::CUSTOM_ON] = 1;
        self.0[off::CUSTOM_PROFILE] = 0x20 + p;
        Ok(())
    }

    pub fn flag(&self, offset: usize) -> bool {
        self.0[offset] != 0
    }
    pub fn set_flag(&mut self, offset: usize, on: bool) {
        self.0[offset] = on as u8;
    }
}

/// Color of each built-in mode: 21 bytes per mode, first three are R, G, B.
/// The table holds modes 0-19 only; mode 20 (Custom) has no color, so this
/// returns `None` for it instead of reading past the end.
pub fn mode_color(table: &[u8], mode: u8) -> Option<Rgb> {
    let i = mode as usize * MODE_COLOR_STRIDE;
    match table.get(i..i + 3)? {
        &[r, g, b] => Some(Rgb { r, g, b }),
        _ => None,
    }
}

/// Sets a mode's color; does nothing for a mode with no entry in the table.
pub fn set_mode_color(table: &mut [u8], mode: u8, c: Rgb) {
    assert_eq!(table.len(), MODE_COLORS_LEN);
    let i = mode as usize * MODE_COLOR_STRIDE;
    if let Some(t) = table.get_mut(i..i + 3) {
        t.copy_from_slice(&[c.r, c.g, c.b]);
    }
}

/// Per-key colors as stored by command 6: R[126], G[126], B[126]
/// (checked on a real T63: red written as B came out blue).
pub fn decode_key_colors(b: &[u8]) -> Vec<Rgb> {
    (0..MATRIX_SLOTS)
        .map(|i| Rgb { r: b[i], g: b[MATRIX_SLOTS + i], b: b[2 * MATRIX_SLOTS + i] })
        .collect()
}

pub fn encode_key_colors(c: &[Rgb]) -> Vec<u8> {
    let mut v = vec![0u8; KEY_COLORS_LEN];
    for (i, k) in c.iter().take(MATRIX_SLOTS).enumerate() {
        v[i] = k.r;
        v[MATRIX_SLOTS + i] = k.g;
        v[2 * MATRIX_SLOTS + i] = k.b;
    }
    v
}

/// One music-mode frame: 126 slots x [R, G, B] (interleaved, unlike command 6).
pub fn encode_music_frame(c: &[Rgb]) -> Vec<u8> {
    let mut v = vec![0u8; KEY_COLORS_LEN];
    for (i, k) in c.iter().take(MATRIX_SLOTS).enumerate() {
        v[i * 3] = k.r;
        v[i * 3 + 1] = k.g;
        v[i * 3 + 2] = k.b;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_mode_matches_setled() {
        let mut c = Config(vec![0; CONFIG_LEN]);
        c.0[off::CUSTOM_ON] = 1;
        c.set_mode(10, 5, 3, true).unwrap();
        assert_eq!(c.0[0x0a], 10);
        assert_eq!(c.0[0x09], 0);
        assert_eq!(&c.0[0x38..0x3a], &[0xff, 0xff]);
        assert_eq!(&c.0[0x38 + 20..0x38 + 22], &[5, 0x37]);
        assert_eq!(&c.0[0x16..0x18], &[0x7f, 0]);
        assert_eq!((c.mode(), c.brightness(10), c.speed(10), c.colorful(10)), (10, 5, 3, true));
    }

    // Mode 20 (Custom) is past the end of the 420-byte color table. Reading
    // it used to panic, which froze the app on every connect.
    #[test]
    fn custom_mode_has_no_mode_color() {
        let mut t = vec![0u8; MODE_COLORS_LEN];
        assert_eq!(mode_color(&t, 20), None);
        set_mode_color(&mut t, 20, Rgb { r: 1, g: 2, b: 3 });
        assert!(t.iter().all(|&b| b == 0));
        set_mode_color(&mut t, 19, Rgb { r: 1, g: 2, b: 3 });
        assert_eq!(mode_color(&t, 19), Some(Rgb { r: 1, g: 2, b: 3 }));
    }

    #[test]
    fn key_colors_are_planar_rgb() {
        let mut cols = vec![Rgb::BLACK; MATRIX_SLOTS];
        cols[1] = Rgb { r: 1, g: 2, b: 3 };
        let v = encode_key_colors(&cols);
        assert_eq!((v[1], v[127], v[253]), (1, 2, 3));
        assert_eq!(decode_key_colors(&v), cols);
        assert_eq!(&encode_music_frame(&cols)[3..6], &[1, 2, 3]);
    }
}
