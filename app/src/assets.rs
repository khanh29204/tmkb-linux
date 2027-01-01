//! Icons: the Material Symbols the old app used (bundled, no network), then
//! gpui-kit's own icons for its components.

use std::borrow::Cow;

use gpui_kit::{AssetSource, SharedString};

macro_rules! material_icons {
    ($($file:literal),* $(,)?) => {
        const MATERIAL_ICONS: &[(&str, &[u8])] = &[
            $((concat!("material/", $file), include_bytes!(concat!("../assets/icons/", $file)))),*
        ];
    };
}

material_icons!(
    "add.svg",
    "delete.svg",
    "download.svg",
    "fiber_manual_record.svg",
    "keyboard.svg",
    "keyboard-filled.svg",
    "lightbulb.svg",
    "lightbulb-filled.svg",
    "memory.svg",
    "memory-filled.svg",
    "music_note.svg",
    "music_note-filled.svg",
    "palette.svg",
    "palette-filled.svg",
    "play_arrow.svg",
    "refresh.svg",
    "restart_alt.svg",
    "save.svg",
    "settings.svg",
    "settings-filled.svg",
    "smart_toy.svg",
    "smart_toy-filled.svg",
    "stop.svg",
    "upload.svg",
    "warning.svg",
);

/// Asset path of a bundled Material icon, e.g. `material_icon("save")`.
pub fn material_icon(name: &str) -> SharedString {
    format!("material/{name}.svg").into()
}

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        match MATERIAL_ICONS.iter().find(|(name, _)| *name == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(bytes))),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut names = gpui_kit::assets::Assets.list(path)?;
        names.extend(MATERIAL_ICONS.iter().filter(|(name, _)| name.starts_with(path)).map(|(name, _)| (*name).into()));
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_icons_load_and_kit_icons_still_resolve() {
        let icon = AppAssets.load(&material_icon("save")).expect("load").expect("present");
        assert!(icon.starts_with(b"<svg"));
        assert!(AppAssets.load("icons/check.svg").expect("kit icon").is_some());
    }
}
