//! Device definitions (one JSON file per model in `devices/`). New models are
//! added by dropping a file there; nothing in the code is T63-specific.

use serde::{Deserialize, Serialize};

use crate::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyDef {
    /// `key_index` of the Windows layout, which is also the matrix slot
    /// (checked against a real T63's default key map).
    pub index: u8,
    /// HID usage the key sends by default.
    pub hid: u8,
    pub label: String,
    /// Position and width in key units (1u = one alphanumeric key).
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

impl KeyDef {
    pub fn slot(&self) -> usize {
        self.index as usize
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModeDef {
    pub id: u8,
    pub name: String,
    /// Attribute bits from the Windows layout file (which controls a mode shows).
    pub flags: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LightDef {
    pub default_mode: u8,
    pub brightness_max: u8,
    pub speed_max: u8,
    pub modes: Vec<ModeDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceDef {
    pub id: String,
    pub name: String,
    pub vendor_id: u16,
    pub product_id: u16,
    /// USB interface with the vendor collection.
    pub interface: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub protocol: String,
    pub layers: u8,
    pub profiles: u8,
    #[serde(default)]
    pub fw_ids: Vec<String>,
    pub light: LightDef,
    #[serde(default)]
    pub features: serde_json::Value,
    pub keys: Vec<KeyDef>,
    /// Flash layout for firmware backup/flash. Absent = firmware tools off.
    #[serde(default)]
    pub isp: Option<IspDef>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct IspDef {
    pub firmware_size: usize,
    pub bootloader_size: usize,
    pub page_size: usize,
}

const BUILTIN: &[&str] = &[include_str!("../../../devices/tmkb-t63.json")];

pub fn builtin() -> Vec<DeviceDef> {
    BUILTIN.iter().map(|s| serde_json::from_str(s).expect("bad built-in device file")).collect()
}

pub fn load(path: &std::path::Path) -> Result<DeviceDef, Error> {
    let s = std::fs::read_to_string(path)?;
    serde_json::from_str(&s).map_err(|e| Error::Device(e.to_string()))
}

pub fn find(id: &str) -> Option<DeviceDef> {
    builtin().into_iter().find(|d| d.id == id)
}

#[cfg(test)]
mod tests {
    #[test]
    fn t63_loads() {
        let d = super::find("tmkb-t63").unwrap();
        assert_eq!(d.keys.len(), 63);
        assert_eq!((d.vendor_id, d.product_id), (0x258a, 0x010c));
        let esc = &d.keys[0];
        assert_eq!((esc.hid, esc.slot()), (0x29, 1));
        let mut slots: Vec<_> = d.keys.iter().map(|k| k.slot()).collect();
        slots.sort();
        slots.dedup();
        assert_eq!(slots.len(), 63);
        assert!(slots.iter().all(|&s| s < crate::g5kb::MATRIX_SLOTS));
    }

    // Slot = column * 6 + row + 1. On the keyboard, columns run left to
    // right, so within a row the slot must grow with x. Getting this wrong
    // sent remaps to the wrong key (RShift and / were swapped).
    #[test]
    fn t63_slots_follow_matrix_columns() {
        let d = super::find("tmkb-t63").unwrap();
        for row in 0..5 {
            let mut keys: Vec<_> = d.keys.iter().filter(|k| k.y as usize == row).collect();
            keys.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
            for k in &keys {
                assert_eq!((k.slot() - 1) % 6, row, "{} is not in matrix row {row}", k.label);
            }
            for w in keys.windows(2) {
                assert!(w[0].slot() < w[1].slot(), "{} and {} are out of column order", w[0].label, w[1].label);
            }
        }
        let slot = |l: &str| d.keys.iter().filter(|k| k.label == l).map(|k| k.slot()).collect::<Vec<_>>();
        assert_eq!(slot("/"), [88]);
        assert_eq!(slot("←"), [65]);
        assert_eq!(slot("↓"), [83]);
        assert_eq!(slot("→"), [89]);
    }
}
