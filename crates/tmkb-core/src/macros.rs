//! Macro storage (command 5). Layout built by KBAccess.dll `AddMacro`/`SetMacro`:
//!
//! ```text
//! N x { u16 offset, u16 length }   offsets count from the start of the blob
//! N x { u8 name_len, name, events[4 * k] }
//! ```
//! Each event is 4 bytes (`new_key_action`):
//! `[type << 4 | release << 7 | delay[19:16], delay[15:8], delay[7:0], code]`.

use serde::{Deserialize, Serialize};

use crate::g5kb::MACRO_MAX;
use crate::Error;

pub const MAX_MACROS: usize = 100;
pub const MAX_DELAY_MS: u32 = 0xfffff;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MacroInput {
    /// HID keyboard usage, modifiers as 0xE0..0xE7.
    Key { hid: u8 },
    /// Mouse buttons as bits: 1 left, 2 right, 4 middle, 8 back, 16 forward.
    Mouse { buttons: u8 },
    /// Wheel: positive = up, negative = down.
    Wheel { up: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroEvent {
    pub input: MacroInput,
    pub pressed: bool,
    /// Delay in milliseconds stored with the event.
    pub delay_ms: u32,
}

impl MacroEvent {
    pub fn encode(&self) -> [u8; 4] {
        let (ty, code) = match self.input {
            MacroInput::Key { hid } => (1u8, hid),
            MacroInput::Mouse { buttons } => (2, buttons),
            MacroInput::Wheel { up } => (5, if up { 1 } else { 0xff }),
        };
        let d = self.delay_ms.min(MAX_DELAY_MS);
        let mut b0 = ((d >> 16) as u8 & 0x0f) | ty << 4;
        if !self.pressed {
            b0 |= 0x80;
        }
        [b0, (d >> 8) as u8, d as u8, code]
    }

    pub fn decode(b: [u8; 4]) -> Option<Self> {
        let ty = (b[0] >> 4) & 0x07;
        let input = match ty {
            1 => MacroInput::Key { hid: b[3] },
            2 => MacroInput::Mouse { buttons: b[3] },
            5 => MacroInput::Wheel { up: b[3] != 0xff },
            _ => return None,
        };
        Some(Self {
            input,
            pressed: b[0] & 0x80 == 0,
            delay_ms: ((b[0] as u32 & 0x0f) << 16) | (b[1] as u32) << 8 | b[2] as u32,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Macro {
    pub name: String,
    pub events: Vec<MacroEvent>,
}

/// Builds the blob sent with command 5. Names stay on the computer (the
/// Windows app also sends an empty name), so every record starts with 0.
pub fn build(macros: &[Macro]) -> Result<Vec<u8>, Error> {
    if macros.len() > MAX_MACROS {
        return Err(Error::Param("too many macros"));
    }
    let n = macros.len();
    let mut head = Vec::with_capacity(n * 4);
    let mut body = Vec::new();
    for m in macros {
        let off = n * 4 + body.len();
        let start = body.len();
        body.push(0u8);
        for e in &m.events {
            body.extend_from_slice(&e.encode());
        }
        let len = body.len() - start;
        head.extend_from_slice(&(off as u16).to_le_bytes());
        head.extend_from_slice(&(len as u16).to_le_bytes());
    }
    head.extend_from_slice(&body);
    if head.len() > MACRO_MAX {
        return Err(Error::Param("macros larger than 4096 bytes"));
    }
    Ok(head)
}

/// Parses a blob read back with command 0x85 (best effort).
pub fn parse(blob: &[u8], count: usize) -> Vec<Vec<MacroEvent>> {
    let mut out = Vec::new();
    for i in 0..count.min(MAX_MACROS) {
        let h = i * 4;
        if h + 4 > blob.len() {
            break;
        }
        let off = u16::from_le_bytes([blob[h], blob[h + 1]]) as usize;
        let len = u16::from_le_bytes([blob[h + 2], blob[h + 3]]) as usize;
        if len == 0 || off + len > blob.len() {
            break;
        }
        let rec = &blob[off..off + len];
        let name_len = rec[0] as usize;
        let ev = rec.get(1 + name_len..).unwrap_or(&[]);
        out.push(ev.chunks_exact(4).filter_map(|c| MacroEvent::decode(c.try_into().unwrap())).collect());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(hid: u8, pressed: bool, delay_ms: u32) -> MacroEvent {
        MacroEvent { input: MacroInput::Key { hid }, pressed, delay_ms }
    }

    #[test]
    fn event_bytes_match_dll() {
        // new_key_action: VK 'A' down, 100 ms -> [0x10, 0x00, 0x64, 0x04]
        assert_eq!(key(0x04, true, 100).encode(), [0x10, 0x00, 0x64, 0x04]);
        assert_eq!(key(0x04, false, 0x12345).encode(), [0x91, 0x23, 0x45, 0x04]);
        let w = MacroEvent { input: MacroInput::Wheel { up: false }, pressed: true, delay_ms: 0 };
        assert_eq!(w.encode(), [0x50, 0, 0, 0xff]);
    }

    #[test]
    fn blob_layout() {
        let a = Macro { name: "a".into(), events: vec![key(4, true, 10), key(4, false, 10)] };
        let b = Macro { name: "b".into(), events: vec![key(5, true, 0)] };
        let blob = build(&[a.clone(), b]).unwrap();
        assert_eq!(&blob[..8], &[8, 0, 9, 0, 17, 0, 5, 0]);
        assert_eq!(blob[8], 0);
        assert_eq!(blob.len(), 8 + 9 + 5);
        let back = parse(&blob, 2);
        assert_eq!(back[0], a.events);
    }
}
