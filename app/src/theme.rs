//! Material 3 Expressive look: the color roles the old M3E web theme made
//! from seed #4a5c92 (tonal spot, spec 2025), for light and dark, mapped onto
//! the gpui-kit theme so its components wear the same colors.
//!
//! This file is the theme definition, so it is the one place with raw colors.

use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeConfig, ThemeMode};
use gpui_kit::{rgb, App, Hsla, Window, WindowAppearance};
use serde_json::json;

macro_rules! material_roles {
    ($($role:ident),* $(,)?) => {
        /// Material color roles as 0xRRGGBB.
        #[derive(Clone, Copy)]
        struct Palette { $($role: u32,)* }

        /// Material color roles ready to paint with. Some roles only feed
        /// the gpui-kit theme, so not every field is read by a page.
        #[allow(dead_code)]
        #[derive(Clone, Copy)]
        pub struct Colors { $(pub $role: Hsla,)* }

        impl Palette {
            fn colors(&self) -> Colors {
                Colors { $($role: rgb(self.$role).into(),)* }
            }
        }
    };
}

material_roles!(
    primary,
    on_primary,
    primary_container,
    on_primary_container,
    secondary_container,
    on_secondary_container,
    tertiary,
    surface,
    surface_container_low,
    surface_container,
    surface_container_high,
    surface_container_highest,
    on_surface,
    on_surface_variant,
    outline,
    outline_variant,
    error,
    on_error,
    error_container,
    on_error_container,
);

const LIGHT: Palette = Palette {
    primary: 0x4f5d8c,
    on_primary: 0xfaf8ff,
    primary_container: 0xb3c2f7,
    on_primary_container: 0x2d3c68,
    secondary_container: 0xdde1f9,
    on_secondary_container: 0x4c5164,
    tertiary: 0x6d567f,
    surface: 0xfaf8fe,
    surface_container_low: 0xf4f3fa,
    surface_container: 0xeeedf6,
    surface_container_high: 0xe8e7f1,
    surface_container_highest: 0xe1e2ed,
    on_surface: 0x30323b,
    on_surface_variant: 0x5d5f68,
    outline: 0x797a84,
    outline_variant: 0xb0b1bc,
    error: 0xa83836,
    on_error: 0xfff7f6,
    error_container: 0xfa746f,
    on_error_container: 0x6e0a12,
};

const DARK: Palette = Palette {
    primary: 0xbac5ee,
    on_primary: 0x343f61,
    primary_container: 0x465174,
    on_primary_container: 0xdce2ff,
    secondary_container: 0x353b4d,
    on_secondary_container: 0xbabed5,
    tertiary: 0xf3deff,
    surface: 0x0d0e12,
    surface_container_low: 0x121318,
    surface_container: 0x181920,
    surface_container_high: 0x1e1f26,
    surface_container_highest: 0x23252e,
    on_surface: 0xe4e4f0,
    on_surface_variant: 0xaaaab5,
    outline: 0x73757f,
    outline_variant: 0x464750,
    error: 0xfa746f,
    on_error: 0x490006,
    error_container: 0x871f21,
    on_error_container: 0xff9993,
};

/// M3 state layers: hover 8%, pressed 10% of the content color.
pub const HOVER_LAYER: f32 = 0.08;
pub const PRESSED_LAYER: f32 = 0.10;

/// The Material roles for the current light or dark mode.
pub fn colors(cx: &App) -> Colors {
    if Theme::global(cx).is_dark() { DARK.colors() } else { LIGHT.colors() }
}

/// `base` with `layer` laid over it at `opacity`, like an M3 state layer.
pub fn state_layer(base: Hsla, layer: Hsla, opacity: f32) -> Hsla {
    let (base, layer) = (base.to_rgb(), layer.to_rgb());
    let mix = |from: f32, to: f32| from + (to - from) * opacity;
    gpui_kit::Rgba { r: mix(base.r, layer.r), g: mix(base.g, layer.g), b: mix(base.b, layer.b), a: base.a }.into()
}

fn hex(value: u32) -> String {
    format!("#{value:06x}")
}

fn hex_layer(base: u32, layer: u32, opacity: f32) -> String {
    let mixed = state_layer(rgb(base).into(), rgb(layer).into(), opacity).to_rgb();
    let channel = |value: f32| (value * 255.0).round() as u32;
    hex(channel(mixed.r) << 16 | channel(mixed.g) << 8 | channel(mixed.b))
}

/// gpui-kit theme for one mode, filled from the Material roles.
fn theme_config(palette: &Palette, name: &str, mode: &str) -> ThemeConfig {
    let color_roles: [(&str, String); 44] = [
        ("background", hex(palette.surface)),
        ("foreground", hex(palette.on_surface)),
        ("border", hex(palette.outline_variant)),
        ("input.border", hex(palette.outline)),
        ("ring", hex(palette.primary)),
        ("caret", hex(palette.primary)),
        ("link", hex(palette.primary)),
        ("link.hover", hex(palette.primary)),
        ("link.active", hex(palette.primary)),
        ("primary.background", hex(palette.primary)),
        ("primary.foreground", hex(palette.on_primary)),
        ("primary.hover.background", hex_layer(palette.primary, palette.on_primary, HOVER_LAYER)),
        ("primary.active.background", hex_layer(palette.primary, palette.on_primary, PRESSED_LAYER)),
        ("secondary.background", hex(palette.secondary_container)),
        ("secondary.foreground", hex(palette.on_secondary_container)),
        ("secondary.hover.background", hex_layer(palette.secondary_container, palette.on_secondary_container, HOVER_LAYER)),
        ("secondary.active.background", hex_layer(palette.secondary_container, palette.on_secondary_container, PRESSED_LAYER)),
        ("accent.background", hex(palette.secondary_container)),
        ("accent.foreground", hex(palette.on_secondary_container)),
        ("muted.background", hex(palette.surface_container_highest)),
        ("muted.foreground", hex(palette.on_surface_variant)),
        ("popover.background", hex(palette.surface_container)),
        ("popover.foreground", hex(palette.on_surface)),
        ("list.background", hex(palette.surface_container)),
        ("list.hover.background", hex_layer(palette.surface_container, palette.on_surface, HOVER_LAYER)),
        ("list.active.background", hex(palette.secondary_container)),
        ("list.active.border", hex(palette.secondary_container)),
        ("list.highlight.foreground", hex(palette.primary)),
        ("selection.background", hex(palette.primary_container)),
        ("danger.background", hex(palette.error)),
        ("danger.foreground", hex(palette.on_error)),
        ("switch.background", hex(palette.surface_container_highest)),
        ("slider.background", hex(palette.primary)),
        ("slider.thumb.background", hex(palette.primary)),
        ("progress.bar.background", hex(palette.primary)),
        ("skeleton.background", hex(palette.surface_container_high)),
        ("group_box.background", hex(palette.surface_container_low)),
        ("group_box.foreground", hex(palette.on_surface)),
        ("scrollbar.thumb.background", hex(palette.outline_variant)),
        ("scrollbar.thumb.hover.background", hex(palette.outline)),
        ("title_bar.background", hex(palette.surface)),
        ("title_bar.border", hex(palette.outline_variant)),
        ("window.border", hex(palette.outline_variant)),
        ("overlay", "#00000052".into()),
    ];
    let colors: serde_json::Map<String, serde_json::Value> =
        color_roles.into_iter().map(|(role, value)| (role.to_string(), value.into())).collect();
    let config = json!({
        "name": name,
        "mode": mode,
        "radius": 12,
        "radius.lg": 16,
        "shadow": false,
        "colors": colors,
    });

    serde_json::from_value(config).expect("built-in theme is valid")
}

/// Installs the Material themes and picks light or dark from the system.
pub fn install(cx: &mut App) {
    let light = Rc::new(theme_config(&LIGHT, "TMKB Light", "light"));
    let dark = Rc::new(theme_config(&DARK, "TMKB Dark", "dark"));
    Theme::update(cx, |theme| {
        theme.light_theme = light;
        theme.dark_theme = dark;
    });
    follow_appearance(cx.window_appearance(), cx);
}

/// Matches the window's light or dark setting, as `scheme="auto"` did.
pub fn follow_appearance(appearance: WindowAppearance, cx: &mut App) {
    let mode = match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
        WindowAppearance::Light | WindowAppearance::VibrantLight => ThemeMode::Light,
    };
    Theme::change(mode, None::<&mut Window>, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_modes_parse_into_gpui_kit_themes() {
        let light = theme_config(&LIGHT, "TMKB Light", "light");
        let dark = theme_config(&DARK, "TMKB Dark", "dark");
        assert!(!light.mode.is_dark());
        assert!(dark.mode.is_dark());
    }

    #[test]
    fn state_layer_mixes_toward_the_layer() {
        assert_eq!(hex_layer(0x000000, 0xffffff, 0.5), "#808080");
        assert_eq!(hex_layer(0x4f5d8c, 0x4f5d8c, 0.3), "#4f5d8c");
    }
}
