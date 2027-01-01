//! HID keyboard usages (page 7) with short names, the GPUI key name for each
//! (to record macros), modifier bits and the consumer keys the Windows app offers.

use std::sync::OnceLock;

use tmkb_core::keymap::{KeyAction, MouseButton};

pub struct HidKey {
    pub hid: u8,
    pub name: String,
    /// Key name GPUI reports in `Keystroke::key` on Linux, if any.
    pub key_name: Option<String>,
}

fn build_table() -> Vec<HidKey> {
    let mut table = Vec::new();
    let mut add = |hid: u8, name: &str, key_name: Option<&str>| {
        table.push(HidKey { hid, name: name.into(), key_name: key_name.map(Into::into) });
    };
    for offset in 0..26u8 {
        let letter = (b'A' + offset) as char;
        add(4 + offset, &letter.to_string(), Some(&letter.to_ascii_lowercase().to_string()));
    }
    for digit in 1..=9u8 {
        add(29 + digit, &digit.to_string(), Some(&digit.to_string()));
    }
    add(39, "0", Some("0"));
    let named: [(u8, &str, Option<&str>); 31] = [
        (40, "Enter", Some("enter")),
        (41, "Esc", Some("escape")),
        (42, "Backspace", Some("backspace")),
        (43, "Tab", Some("tab")),
        (44, "Space", Some("space")),
        (45, "-", Some("-")),
        (46, "=", Some("=")),
        (47, "[", Some("[")),
        (48, "]", Some("]")),
        (49, "\\", Some("\\")),
        (51, ";", Some(";")),
        (52, "'", Some("'")),
        (53, "`", Some("`")),
        (54, ",", Some(",")),
        (55, ".", Some(".")),
        (56, "/", Some("/")),
        (57, "CapsLock", None),
        (70, "PrtSc", None),
        (71, "ScrLk", None),
        (72, "Pause", None),
        (73, "Insert", Some("insert")),
        (74, "Home", Some("home")),
        (75, "PgUp", Some("pageup")),
        (76, "Delete", Some("delete")),
        (77, "End", Some("end")),
        (78, "PgDn", Some("pagedown")),
        (79, "→", Some("right")),
        (80, "←", Some("left")),
        (81, "↓", Some("down")),
        (82, "↑", Some("up")),
        (83, "NumLock", None),
    ];
    for (hid, name, key_name) in named {
        add(hid, name, key_name);
    }
    for (hid, name) in [(84, "Num /"), (85, "Num *"), (86, "Num -"), (87, "Num +"), (88, "Num Enter"), (99, "Num .")] {
        add(hid, name, None);
    }
    add(101, "Menu", None);
    for digit in 1..=9u8 {
        add(88 + digit, &format!("Num {digit}"), None);
    }
    add(98, "Num 0", None);
    for number in 1..=12u8 {
        add(57 + number, &format!("F{number}"), Some(&format!("f{number}")));
    }
    for number in 13..=24u8 {
        add(91 + number, &format!("F{number}"), Some(&format!("f{number}")));
    }
    for (hid, name) in MODIFIER_KEYS {
        add(hid, name, None);
    }
    table
}

/// Modifier keys as HID usages, used for macro events.
pub const MODIFIER_KEYS: [(u8, &str); 8] = [
    (0xe0, "LCtrl"),
    (0xe1, "LShift"),
    (0xe2, "LAlt"),
    (0xe3, "LWin"),
    (0xe4, "RCtrl"),
    (0xe5, "RShift"),
    (0xe6, "RAlt"),
    (0xe7, "RWin"),
];

fn table() -> &'static [HidKey] {
    static TABLE: OnceLock<Vec<HidKey>> = OnceLock::new();
    TABLE.get_or_init(build_table)
}

pub fn hid_name(hid: u8) -> String {
    table().iter().find(|key| key.hid == hid).map(|key| key.name.clone()).unwrap_or_else(|| format!("0x{hid:x}"))
}

/// HID usage for a GPUI key name (lower case, as `Keystroke::key`).
pub fn hid_from_key_name(key_name: &str) -> Option<u8> {
    table().iter().find(|key| key.key_name.as_deref() == Some(key_name)).map(|key| key.hid)
}

/// Keys a remap or a macro step can send, without modifiers.
pub fn remappable_keys() -> impl Iterator<Item = &'static HidKey> {
    table().iter().filter(|key| key.hid < 0xe0)
}

/// Modifier bits as the keyboard stores them.
pub const MODIFIER_BITS: [(u8, &str); 8] = [
    (0x01, "LCtrl"),
    (0x02, "LShift"),
    (0x04, "LAlt"),
    (0x08, "LWin"),
    (0x10, "RCtrl"),
    (0x20, "RShift"),
    (0x40, "RAlt"),
    (0x80, "RWin"),
];

/// Consumer usages the Windows app offers (same list as tmkb-core).
pub const CONSUMER_KEYS: [(u16, &str); 18] = [
    (0x183, "Media player"),
    (0xcd, "Play/Pause"),
    (0xb7, "Stop"),
    (0xb6, "Previous track"),
    (0xb5, "Next track"),
    (0xe9, "Volume up"),
    (0xea, "Volume down"),
    (0xe2, "Mute"),
    (0x18a, "Mail"),
    (0x192, "Calculator"),
    (0x194, "My computer"),
    (0x221, "Web search"),
    (0x223, "Web home"),
    (0x224, "Web back"),
    (0x225, "Web forward"),
    (0x226, "Web stop"),
    (0x227, "Web refresh"),
    (0x22a, "Web favorites"),
];

pub const MOUSE_BUTTONS: [MouseButton; 5] =
    [MouseButton::Left, MouseButton::Right, MouseButton::Middle, MouseButton::Back, MouseButton::Forward];

pub fn mouse_button_name(button: MouseButton) -> &'static str {
    match button {
        MouseButton::Left => "Left",
        MouseButton::Right => "Right",
        MouseButton::Middle => "Middle",
        MouseButton::Back => "Back",
        MouseButton::Forward => "Forward",
    }
}

/// Short text drawn on a key for its current action.
pub fn action_label(action: &KeyAction) -> String {
    match action {
        KeyAction::None => "—".into(),
        KeyAction::Key { hid, mods } => {
            let mut parts: Vec<String> = MODIFIER_BITS
                .iter()
                .filter(|(bit, _)| mods & bit != 0)
                .map(|(_, name)| name[1..].to_string())
                .collect();
            if *hid != 0 {
                parts.push(hid_name(*hid));
            }
            if parts.is_empty() {
                "—".into()
            } else {
                parts.join("+")
            }
        }
        KeyAction::Mouse { button } => format!("Mouse {}", mouse_button_name(*button)),
        KeyAction::Consumer { usage } => CONSUMER_KEYS
            .iter()
            .find(|(code, _)| code == usage)
            .map(|(_, name)| name.to_string())
            .unwrap_or_else(|| "Media".into()),
        KeyAction::Macro { index, .. } => format!("M{}", index + 1),
        KeyAction::Fn { variant } => if *variant != 0 { "Fn2" } else { "Fn" }.into(),
        KeyAction::Raw { .. } => "?".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_key_names() {
        assert_eq!(hid_name(4), "A");
        assert_eq!(hid_name(39), "0");
        assert_eq!(hid_name(0xe5), "RShift");
        assert_eq!(hid_name(0xf0), "0xf0");
        assert_eq!(hid_from_key_name("a"), Some(4));
        assert_eq!(hid_from_key_name("enter"), Some(40));
        assert_eq!(hid_from_key_name("f13"), Some(104));
        assert_eq!(hid_from_key_name("nothing"), None);
        assert!(remappable_keys().all(|key| key.hid < 0xe0));
    }

    #[test]
    fn labels_match_the_old_app() {
        assert_eq!(action_label(&KeyAction::Key { hid: 6, mods: 0x01 | 0x02 }), "Ctrl+Shift+C");
        assert_eq!(action_label(&KeyAction::Key { hid: 0, mods: 0x20 }), "Shift");
        assert_eq!(action_label(&KeyAction::Key { hid: 0, mods: 0 }), "—");
        assert_eq!(action_label(&KeyAction::Consumer { usage: 0xe9 }), "Volume up");
        assert_eq!(action_label(&KeyAction::Macro { index: 2, mode: 1, count: 1 }), "M3");
        assert_eq!(action_label(&KeyAction::Fn { variant: 1 }), "Fn2");
    }
}
