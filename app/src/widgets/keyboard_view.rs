//! The keyboard drawn from the device file, so any layout can be shown.
//! Same shapes as the old SVG: rounded keycaps, a color bar for the light,
//! primary container for the selected key.

use std::rc::Rc;

use gpui_kit::{
    div, prelude::FluentBuilder as _, px, relative, App, ClickEvent, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};
use tmkb_core::device::KeyDef;

use crate::theme::colors;

// Geometry of the old SVG at 56 px per key unit; everything scales with the
// unit, which follows the window width. These are drawing measurements of
// the layout data, not UI spacing, so they stay in pixels.
const REFERENCE_UNIT: f32 = 56.0;
const GAP: f32 = 4.0;
const CORNER: f32 = 10.0;
const BAR_INSET: f32 = 5.0;
const BAR_HEIGHT: f32 = 5.0;
const BAR_BOTTOM: f32 = 6.0;
const LABEL_SIZE: f32 = 13.0;
const LONG_LABEL_SIZE: f32 = 10.0;
/// The old app capped the keyboard at 1000 px wide.
const MAX_WIDTH: f32 = 1000.0;

/// A click on a key: its matrix slot, and whether Ctrl or Shift was held.
pub struct KeyPress {
    pub slot: usize,
    pub add_to_selection: bool,
}

type KeyClick = Rc<dyn Fn(&KeyPress, &mut Window, &mut App)>;

/// Width of one key unit so the keyboard fills `available` (up to 1000 px).
pub fn fit_unit(keys: &[KeyDef], available: Pixels) -> Pixels {
    let units = keys.iter().map(|key| key.x + key.w).fold(1.0, f32::max);
    let width = f32::from(available).clamp(320.0, MAX_WIDTH);
    px(width * REFERENCE_UNIT / (units * REFERENCE_UNIT + GAP))
}

#[derive(IntoElement)]
pub struct KeyboardView {
    id: SharedString,
    keys: Rc<Vec<KeyDef>>,
    unit: Pixels,
    labels: Option<Vec<SharedString>>,
    bar_colors: Vec<Option<Hsla>>,
    selected: Vec<bool>,
    on_key: Option<KeyClick>,
}

impl KeyboardView {
    pub fn new(id: impl Into<SharedString>, keys: Rc<Vec<KeyDef>>, unit: Pixels) -> Self {
        Self { id: id.into(), keys, unit, labels: None, bar_colors: Vec::new(), selected: Vec::new(), on_key: None }
    }

    /// Text per key, in the order of `keys`; the key's own label otherwise.
    pub fn labels(mut self, labels: Vec<SharedString>) -> Self {
        self.labels = Some(labels);
        self
    }

    /// Light color bar per matrix slot.
    pub fn bar_colors(mut self, bar_colors: Vec<Option<Hsla>>) -> Self {
        self.bar_colors = bar_colors;
        self
    }

    /// Selection per matrix slot.
    pub fn selected(mut self, selected: Vec<bool>) -> Self {
        self.selected = selected;
        self
    }

    /// Called when a key is clicked.
    pub fn on_key(mut self, on_key: impl Fn(&KeyPress, &mut Window, &mut App) + 'static) -> Self {
        self.on_key = Some(Rc::new(on_key));
        self
    }
}

impl RenderOnce for KeyboardView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = colors(cx);
        let scale = f32::from(self.unit) / REFERENCE_UNIT;
        let unit = f32::from(self.unit);
        let gap = GAP * scale;
        let columns = self.keys.iter().map(|key| key.x + key.w).fold(0.0, f32::max);
        let rows = self.keys.iter().map(|key| key.y).fold(0.0, f32::max) + 1.0;
        let clickable = self.on_key.is_some();

        div()
            .id(self.id.clone())
            .relative()
            .flex_none()
            .w(px(columns * unit))
            .h(px(rows * unit))
            .children(self.keys.iter().enumerate().map(|(position, key)| {
                let slot = usize::from(key.index);
                let is_selected = self.selected.get(slot).copied().unwrap_or(false);
                let bar_color = self.bar_colors.get(slot).copied().flatten();
                let text: SharedString = match &self.labels {
                    Some(labels) => labels.get(position).cloned().unwrap_or_default(),
                    None => key.label.clone().into(),
                };
                let label_size = if text.chars().count() > 6 { LONG_LABEL_SIZE } else { LABEL_SIZE } * scale;
                let key_width = key.w * unit - gap;
                let key_height = unit - gap;
                let on_key = self.on_key.clone();

                div()
                    .id(("key", slot))
                    .absolute()
                    .left(px(key.x * unit))
                    .top(px(key.y * unit))
                    .w(px(key_width))
                    .h(px(key_height))
                    .rounded(px(CORNER * scale))
                    .bg(palette.surface_container_high)
                    .border_1()
                    .border_color(palette.outline_variant)
                    .text_color(palette.on_surface)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(clickable && !is_selected, |key_cap| {
                        key_cap.cursor_pointer().hover(|style| style.bg(palette.surface_container_highest))
                    })
                    .when(is_selected, |key_cap| {
                        key_cap
                            .bg(palette.primary_container)
                            .border_2()
                            .border_color(palette.primary)
                            .text_color(palette.on_primary_container)
                    })
                    .when_some(on_key, |key_cap, on_key| {
                        key_cap.on_click(move |event: &ClickEvent, window, cx| {
                            let modifiers = event.modifiers();
                            let press = KeyPress { slot, add_to_selection: modifiers.control || modifiers.shift };
                            on_key(&press, window, cx)
                        })
                    })
                    .child(div().text_size(px(label_size)).line_height(relative(1.0)).child(text))
                    .when_some(bar_color, |key_cap, color| {
                        key_cap.child(
                            div()
                                .absolute()
                                .left(px(BAR_INSET * scale))
                                .right(px(BAR_INSET * scale))
                                .bottom(px(BAR_BOTTOM * scale))
                                .h(px(BAR_HEIGHT * scale))
                                .rounded(px(BAR_HEIGHT * scale / 2.0))
                                .bg(color),
                        )
                    })
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_fits_the_width_and_stops_at_the_old_cap() {
        let keys = vec![KeyDef { index: 0, hid: 4, label: "A".into(), x: 0.0, y: 0.0, w: 15.0 }];
        let wide = f32::from(fit_unit(&keys, px(4000.0)));
        assert!((wide * 15.0 + GAP * wide / REFERENCE_UNIT - MAX_WIDTH).abs() < 0.5);
        let narrow = f32::from(fit_unit(&keys, px(600.0)));
        assert!(narrow < wide);
    }
}
