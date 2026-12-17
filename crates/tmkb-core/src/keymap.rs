//! One slot of the key matrix (4 bytes). Encodings come from KBAccess.dll
//! `SetKey`/`ReadKey`. Anything not understood is kept as `Raw` and written
//! back unchanged.

use serde::{Deserialize, Serialize};

use crate::g5kb::{MATRIX_LEN, MATRIX_SLOTS};

/// Modifier bits, same as the HID boot report.
pub mod modifier {
    pub const LCTRL: u8 = 0x01;
    pub const LSHIFT: u8 = 0x02;
    pub const LALT: u8 = 0x04;
    pub const LGUI: u8 = 0x08;
    pub const RCTRL: u8 = 0x10;
    pub const RSHIFT: u8 = 0x20;
    pub const RALT: u8 = 0x40;
    pub const RGUI: u8 = 0x80;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

impl MouseButton {
    fn code(self) -> u8 {
        // DLL table for app index 0..4: [1, 2, 3, 5, 4]
        match self {
            Self::Left => 1,
            Self::Right => 2,
            Self::Middle => 3,
            Self::Back => 5,
            Self::Forward => 4,
        }
    }
    fn from_code(c: u8) -> Option<Self> {
        Some(match c {
            1 => Self::Left,
            2 => Self::Right,
            3 => Self::Middle,
            5 => Self::Back,
            4 => Self::Forward,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum KeyAction {
    /// Slot is empty: the key does nothing.
    None,
    /// Keyboard usage (HID page 7) with modifier bits. The Windows app stores a
    /// plain modifier key (Shift, Ctrl...) as `hid: 0` with its bit in `mods`.
    Key { hid: u8, mods: u8 },
    Mouse { button: MouseButton },
    /// Consumer usage (HID page 0x0C): volume, media, browser keys.
    Consumer { usage: u16 },
    /// Runs macro `index`. `mode`/`count` are passed through as the
    /// keyboard stores them.
    Macro { index: u8, mode: u8, count: u8 },
    /// Fn key (variant 0) or second Fn key (variant 1).
    Fn { variant: u8 },
    /// Unknown encoding, kept byte for byte.
    Raw { bytes: [u8; 4] },
}

impl KeyAction {
    pub fn decode(b: [u8; 4]) -> Self {
        match b {
            [0, 0, 0, 0] => Self::None,
            [0x00, mods, 0, hid] => Self::Key { hid, mods },
            [0x01, c, _, _] if MouseButton::from_code(c).is_some() => {
                Self::Mouse { button: MouseButton::from_code(c).unwrap() }
            }
            [0x02, 0, hi, lo] => Self::Consumer { usage: u16::from_be_bytes([hi, lo]) },
            // app [2, a1, a2, a3] <-> device [3, a2, a3, a1]; a1 is the macro index.
            [0x03, mode, count, index] => Self::Macro { index, mode, count },
            [0x0d, v @ (0 | 1), 0, 0] => Self::Fn { variant: v },
            _ => Self::Raw { bytes: b },
        }
    }

    pub fn encode(&self) -> [u8; 4] {
        match *self {
            Self::None => [0; 4],
            Self::Key { hid, mods } => [0x00, mods, 0, hid],
            Self::Mouse { button } => [0x01, button.code(), 0x01, 0x00],
            Self::Consumer { usage } => {
                let [hi, lo] = usage.to_be_bytes();
                [0x02, 0, hi, lo]
            }
            Self::Macro { index, mode, count } => [0x03, mode, count, index],
            Self::Fn { variant } => [0x0d, variant, 0, 0],
            Self::Raw { bytes } => bytes,
        }
    }
}

/// Consumer usages the Windows app offers.
pub const CONSUMER_KEYS: &[(u16, &str)] = &[
    (0x0183, "Media player"),
    (0x00cd, "Play/Pause"),
    (0x00b7, "Stop"),
    (0x00b6, "Previous track"),
    (0x00b5, "Next track"),
    (0x00e9, "Volume up"),
    (0x00ea, "Volume down"),
    (0x00e2, "Mute"),
    (0x018a, "Mail"),
    (0x0192, "Calculator"),
    (0x0194, "My computer"),
    (0x0221, "Web search"),
    (0x0223, "Web home"),
    (0x0224, "Web back"),
    (0x0225, "Web forward"),
    (0x0226, "Web stop"),
    (0x0227, "Web refresh"),
    (0x022a, "Web favorites"),
];

/// A whole layer: 126 slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer(pub Vec<[u8; 4]>);

impl Layer {
    pub fn from_bytes(b: &[u8]) -> Self {
        Self(b.chunks_exact(4).take(MATRIX_SLOTS).map(|c| c.try_into().unwrap()).collect())
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v: Vec<u8> = self.0.iter().flatten().copied().collect();
        v.resize(MATRIX_LEN, 0);
        v
    }
    pub fn get(&self, slot: usize) -> KeyAction {
        KeyAction::decode(self.0[slot])
    }
    pub fn set(&mut self, slot: usize, a: KeyAction) {
        self.0[slot] = a.encode();
    }
}


/// Default slot value the Windows app writes for a key with HID usage `hid`.
pub fn default_action(hid: u8) -> KeyAction {
    // The Windows layouts give the Fn key the code 0xAF, which is no HID key.
    if hid == 0xaf {
        KeyAction::Fn { variant: 0 }
    } else if (0xe0..=0xe7).contains(&hid) {
        KeyAction::Key { hid: 0, mods: 1 << (hid - 0xe0) }
    } else {
        KeyAction::Key { hid, mods: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dll_constants_round_trip() {
        // Values the DLL writes for app codes 0x21 and 0x33.
        assert_eq!(KeyAction::decode(0x83010002u32.to_le_bytes()), KeyAction::Consumer { usage: 0x183 });
        assert_eq!(KeyAction::decode(0x21020002u32.to_le_bytes()), KeyAction::Consumer { usage: 0x221 });
        assert_eq!(KeyAction::decode(0x10du32.to_le_bytes()), KeyAction::Fn { variant: 1 });
        assert_eq!(default_action(0xaf), KeyAction::Fn { variant: 0 });
        for a in [
            KeyAction::Key { hid: 0x29, mods: 0 },
            KeyAction::Key { hid: 0x04, mods: modifier::LCTRL | modifier::LSHIFT },
            KeyAction::Key { hid: 0, mods: modifier::LSHIFT },
            KeyAction::Mouse { button: MouseButton::Back },
            KeyAction::Consumer { usage: 0xe9 },
            KeyAction::Macro { index: 3, mode: 1, count: 2 },
            KeyAction::Raw { bytes: [6, 1, 2, 7] },
        ] {
            assert_eq!(KeyAction::decode(a.encode()), a);
        }
        // Mouse table from SetKey: app index 3 -> code 5, 4 -> code 4.
        assert_eq!(KeyAction::Mouse { button: MouseButton::Back }.encode(), [1, 5, 1, 0]);
    }
}
