//! Key colors: one of six custom color sets, painted key by key.

use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_kit::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    div, AppContext as _, Context, Entity, EventEmitter, Hsla, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window,
};
use tmkb_core::device::KeyDef;
use tmkb_core::lighting::Rgb;

use super::{PageContext, PageEvent};
use crate::i18n::texts;
use crate::widgets::keyboard_view::{fit_unit, KeyPress, KeyboardView};
use crate::widgets::{M3Disabled as _, 
    content_width, hint, hsla_to_rgb, m3_button, material, report, rgb_to_hsla, segmented, ButtonKind, Segment,
};

const PROFILE_COUNT: u8 = 6;
/// Starting paint color, as in the old app.
const START_COLOR: Rgb = Rgb { r: 0xff, g: 0x6a, b: 0x00 };

pub struct KeyColorsPage {
    context: PageContext,
    keys: Rc<Vec<KeyDef>>,
    profile: u8,
    key_colors: Vec<Rgb>,
    selection: BTreeSet<usize>,
    paint: Hsla,
    picker: Entity<ColorPickerState>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PageEvent> for KeyColorsPage {}

impl KeyColorsPage {
    pub fn new(context: PageContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let paint = rgb_to_hsla(START_COLOR);
        let picker = cx.new(|cx| ColorPickerState::new(window, cx).default_value(paint));
        let subscription = cx.subscribe_in(&picker, window, |page, _, event, _, cx| {
            if let ColorPickerEvent::Change(Some(color)) = event {
                page.paint = *color;
                cx.notify();
            }
        });
        let mut page = Self {
            keys: Rc::new(context.status.device.keys.clone()),
            context,
            profile: 0,
            key_colors: Vec::new(),
            selection: BTreeSet::new(),
            paint,
            picker,
            _subscriptions: vec![subscription],
        };
        page.load(window, cx);
        page
    }

    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(key_colors) = report(window, cx, self.context.session.key_colors(self.profile), None) {
            self.key_colors = key_colors;
        }
        cx.notify();
    }

    fn pick_profile(&mut self, profile: u8, window: &mut Window, cx: &mut Context<Self>) {
        self.profile = profile;
        self.load(window, cx);
    }

    fn click_key(&mut self, press: &KeyPress, cx: &mut Context<Self>) {
        // Plain click selects just this key; Ctrl/Shift+click toggles it.
        if !press.add_to_selection {
            self.selection.clear();
        }
        if !self.selection.remove(&press.slot) {
            self.selection.insert(press.slot);
        }
        cx.notify();
    }

    fn paint_slots(&mut self, slots: Vec<usize>, cx: &mut Context<Self>) {
        let color = hsla_to_rgb(self.paint);
        for slot in slots {
            if let Some(key_color) = self.key_colors.get_mut(slot) {
                *key_color = color;
            }
        }
        cx.notify();
    }

    fn write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let outcome = self.context.session.set_key_colors(self.profile, &self.key_colors);
        report(window, cx, outcome, Some(texts().saved));
    }
}

impl Render for KeyColorsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = texts();
        let unit = fit_unit(&self.keys, content_width(window));
        let page = cx.entity().downgrade();
        let segments = (0..PROFILE_COUNT)
            .map(|profile| Segment {
                id: ("profile", usize::from(profile)).into(),
                label: format!("{} {}", text.profile, profile + 1).into(),
                selected: profile == self.profile,
            })
            .collect();
        let slots = self.key_colors.len();
        let bar_colors = self.key_colors.iter().map(|color| Some(rgb_to_hsla(*color))).collect();
        let selected = (0..slots).map(|slot| self.selection.contains(&slot)).collect();
        let all_slots: Vec<usize> = self.keys.iter().map(|key| usize::from(key.index)).collect();

        v_flex()
            .gap_4()
            .child(h_flex().child(segmented(
                segments,
                move |position, window, cx| {
                    page.update(cx, |page, cx| page.pick_profile(position as u8, window, cx)).ok();
                },
                cx,
            )))
            .child(
                KeyboardView::new("color-keyboard", self.keys.clone(), unit)
                    .bar_colors(bar_colors)
                    .selected(selected)
                    .on_key(cx.listener(|page, press: &KeyPress, _, cx| page.click_key(press, cx))),
            )
            .child(hint(text.select_hint, cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(ColorPicker::new(&self.picker).accessibility_label(text.color))
                    .child(
                        m3_button("fill-selected", text.fill_selected, ButtonKind::Tonal, cx)
                            .m3_disabled(ButtonKind::Tonal, self.selection.is_empty(), cx)
                            .on_click(cx.listener(|page, _, _, cx| {
                                let slots = page.selection.iter().copied().collect();
                                page.paint_slots(slots, cx);
                            })),
                    )
                    .child(
                        m3_button("fill-all", text.fill_all, ButtonKind::Tonal, cx)
                            .on_click(cx.listener(move |page, _, _, cx| page.paint_slots(all_slots.clone(), cx))),
                    )
                    .child(m3_button("clear-selection", text.clear_selection, ButtonKind::Text, cx).on_click(
                        cx.listener(|page, _, _, cx| {
                            page.selection.clear();
                            cx.notify();
                        }),
                    ))
                    .child(div().flex_1())
                    .child(
                        m3_button("write-colors", text.write, ButtonKind::Filled, cx)
                            .icon(material("save"))
                            .m3_disabled(ButtonKind::Filled, self.key_colors.is_empty(), cx)
                            .on_click(cx.listener(|page, _, window, cx| page.write(window, cx))),
                    ),
            )
    }
}
