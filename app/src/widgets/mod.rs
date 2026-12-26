//! Material 3 Expressive building blocks on top of gpui-kit components:
//! pill buttons, segmented buttons, cards, banners and snackbars.

pub mod keyboard_view;
pub mod nav_rail;

use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonRounded, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::{h_flex, ActiveTheme as _, Disableable as _, Icon, IconName, WindowExt as _};
use gpui_kit::{
    div, prelude::FluentBuilder as _, rems, Anchor, App, Div, ElementId, FontWeight, Hsla, ParentElement as _,
    Pixels, SharedString, Styled as _, Window,
};

use crate::assets::material_icon;
use crate::backend::Outcome;
use crate::theme::{colors, state_layer, HOVER_LAYER, PRESSED_LAYER};

/// Width of the expanded navigation rail.
pub const RAIL_WIDTH_REMS: f32 = 14.0;
/// Horizontal padding of the page area, each side.
pub const PAGE_PADDING_REMS: f32 = 1.75;

/// Width left for page content in this window.
pub fn content_width(window: &Window) -> Pixels {
    let reserved = rems(RAIL_WIDTH_REMS + PAGE_PADDING_REMS * 2.0).to_pixels(window.rem_size());
    window.viewport_size().width - reserved
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Filled,
    Tonal,
    Outlined,
    Text,
}

/// An M3 common button: pill shaped, 40 px tall, label-large text.
pub fn m3_button(id: impl Into<ElementId>, label: impl Into<SharedString>, kind: ButtonKind, cx: &App) -> Button {
    let palette = colors(cx);
    let transparent = cx.theme().transparent;
    let (container, content) = match kind {
        ButtonKind::Filled => (palette.primary, palette.on_primary),
        ButtonKind::Tonal => (palette.secondary_container, palette.on_secondary_container),
        ButtonKind::Outlined | ButtonKind::Text => (transparent, palette.primary),
    };
    let (hover, active) = if container == transparent {
        (content.opacity(HOVER_LAYER), content.opacity(PRESSED_LAYER))
    } else {
        (state_layer(container, content, HOVER_LAYER), state_layer(container, content, PRESSED_LAYER))
    };
    let variant = ButtonCustomVariant::new(cx).color(container).foreground(content).hover(hover).active(active);
    Button::new(id)
        .label(label)
        .custom(variant)
        .rounded(ButtonRounded::Size(cx.theme().radius_full()))
        .h_10()
        .px_4()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .when(container != transparent, |button| button.bg(container))
        .when(kind == ButtonKind::Outlined, |button| button.border_1().border_color(palette.outline_variant))
}

/// M3 disabled look for a common button: 12% container, 38% content.
/// Needed because the solid fill above is an instance style and would stay.
pub trait M3Disabled {
    fn m3_disabled(self, kind: ButtonKind, disabled: bool, cx: &App) -> Self;
}

impl M3Disabled for Button {
    fn m3_disabled(self, kind: ButtonKind, disabled: bool, cx: &App) -> Self {
        let on_surface = colors(cx).on_surface;
        let filled = matches!(kind, ButtonKind::Filled | ButtonKind::Tonal);
        self.disabled(disabled)
            .when(disabled, |button| button.text_color(on_surface.opacity(DISABLED_CONTENT)))
            .when(disabled && filled, |button| button.bg(on_surface.opacity(DISABLED_CONTAINER)))
    }
}

const DISABLED_CONTENT: f32 = 0.38;
const DISABLED_CONTAINER: f32 = 0.12;

/// A bundled Material icon, 18 px as in M3 buttons.
pub fn material(name: &str) -> Icon {
    Icon::empty().path(material_icon(name)).size(rems(1.125))
}

/// One option of an M3 segmented button.
pub struct Segment {
    pub id: ElementId,
    pub label: SharedString,
    pub selected: bool,
}

/// Classic M3 segmented button: one outlined pill split into options, the
/// chosen one filled with secondary container and marked with a check.
pub fn segmented(segments: Vec<Segment>, on_pick: impl Fn(usize, &mut Window, &mut App) + 'static, cx: &App) -> Div {
    let palette = colors(cx);
    let on_pick = std::rc::Rc::new(on_pick);
    h_flex()
        .flex_wrap()
        .rounded_full()
        .border_1()
        .border_color(palette.outline)
        .overflow_hidden()
        .children(segments.into_iter().enumerate().map(|(position, segment)| {
            let container = if segment.selected { palette.secondary_container } else { cx.theme().transparent };
            let content = if segment.selected { palette.on_secondary_container } else { palette.on_surface };
            let hover = if segment.selected {
                state_layer(container, content, HOVER_LAYER)
            } else {
                content.opacity(HOVER_LAYER)
            };
            let variant = ButtonCustomVariant::new(cx).color(container).foreground(content).hover(hover).active(hover);
            let on_pick = on_pick.clone();
            Button::new(segment.id)
                .label(segment.label)
                .custom(variant)
                .rounded(ButtonRounded::None)
                .when(segment.selected, |button| button.bg(container).icon(Icon::new(IconName::Check).size(rems(1.125))))
                .h_10()
                .px_3()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .when(position > 0, |button| button.border_l_1().border_color(palette.outline))
                .on_click(move |_, window, cx| on_pick(position, window, cx))
        }))
}

/// M3 outlined card.
pub fn outlined_card(cx: &App) -> Div {
    let palette = colors(cx);
    div().rounded_xl().border_1().border_color(palette.outline_variant).bg(palette.surface).p_4()
}

/// The filled info strip shown for demo mode.
pub fn banner(text: impl Into<SharedString>, cx: &App) -> Div {
    let palette = colors(cx);
    div().rounded_2xl().px_4().py_3().bg(palette.secondary_container).text_color(palette.on_secondary_container).child(text.into())
}

/// Muted helper text under a control.
pub fn hint(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_color(colors(cx).on_surface_variant).child(text.into())
}

/// Title-large heading.
pub fn title(text: impl Into<SharedString>) -> Div {
    div().text_xl().child(text.into())
}

/// Shows a short message at the bottom of the window, like an M3 snackbar.
pub fn snackbar(window: &mut Window, cx: &mut App, message: impl Into<SharedString>, failed: bool) {
    let notification = if failed { Notification::error(message) } else { Notification::new().message(message) };
    window.push_notification(notification.placement(Anchor::BottomCenter), cx);
}

/// Shows the error, or `success` when given, and passes the value on.
pub fn report<T>(window: &mut Window, cx: &mut App, outcome: Outcome<T>, success: Option<&str>) -> Option<T> {
    match outcome {
        Ok(value) => {
            if let Some(message) = success {
                snackbar(window, cx, message.to_string(), false);
            }
            Some(value)
        }
        Err(message) => {
            snackbar(window, cx, message, true);
            None
        }
    }
}

/// An entry of a gpui-kit `Select`: shown text plus a numeric value.
#[derive(Clone)]
pub struct Choice {
    pub title: SharedString,
    pub value: u32,
}

impl Choice {
    pub fn new(title: impl Into<SharedString>, value: u32) -> Self {
        Self { title: title.into(), value }
    }
}

impl SearchableListItem for Choice {
    type Value = u32;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &u32 {
        &self.value
    }
}

/// Index of `value` in `choices`, for `SelectState::new`.
pub fn choice_index(choices: &[Choice], value: u32) -> Option<gpui_kit::component::IndexPath> {
    choices.iter().position(|choice| choice.value == value).map(gpui_kit::component::IndexPath::new)
}

/// Color of a key's light as the keyboard stores it.
pub fn rgb_to_hsla(color: tmkb_core::lighting::Rgb) -> Hsla {
    gpui_kit::rgb(u32::from(color.r) << 16 | u32::from(color.g) << 8 | u32::from(color.b)).into()
}

pub fn hsla_to_rgb(color: Hsla) -> tmkb_core::lighting::Rgb {
    let rgba = color.to_rgb();
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    tmkb_core::lighting::Rgb { r: channel(rgba.r), g: channel(rgba.g), b: channel(rgba.b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_survive_the_round_trip() {
        for color in [(0, 0, 0), (255, 106, 0), (12, 200, 255), (255, 255, 255)] {
            let rgb = tmkb_core::lighting::Rgb { r: color.0, g: color.1, b: color.2 };
            assert_eq!(hsla_to_rgb(rgb_to_hsla(rgb)), rgb);
        }
    }
}
