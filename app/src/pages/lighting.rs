//! Lighting: effect, brightness, speed, rainbow and color, applied at once.

use gpui_kit::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex, Disableable as _, Sizable as _};
use gpui_kit::{
    div, prelude::FluentBuilder as _, rems, AppContext as _, Context, Entity, EventEmitter, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window,
};
use tmkb_core::lighting::LightState;

use super::{PageContext, PageEvent};
use crate::i18n::texts;
use crate::theme::colors;
use crate::widgets::{choice_index, hsla_to_rgb, m3_button, outlined_card, report, rgb_to_hsla, ButtonKind, Choice};

pub struct LightingPage {
    context: PageContext,
    light: Option<LightState>,
    effect: Entity<SelectState<Vec<Choice>>>,
    brightness: Entity<SliderState>,
    speed: Entity<SliderState>,
    color: Entity<ColorPickerState>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PageEvent> for LightingPage {}

fn slider_state(max: u8, value: u8) -> SliderState {
    SliderState::new().min(0.0).max(f32::from(max)).step(1.0).default_value(f32::from(value))
}

impl LightingPage {
    pub fn new(context: PageContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let light = report(window, cx, context.session.light(), None);
        let definition = &context.status.device.light;
        let current = light.unwrap_or(LightState {
            mode: definition.default_mode,
            brightness: definition.brightness_max,
            speed: 0,
            colorful: false,
            color: tmkb_core::lighting::Rgb::BLACK,
            custom_profile: None,
        });
        let choices: Vec<Choice> =
            definition.modes.iter().map(|mode| Choice::new(mode.name.clone(), u32::from(mode.id))).collect();
        let selected = choice_index(&choices, u32::from(current.mode));
        let effect = cx.new(|cx| SelectState::new(choices, selected, window, cx));
        let brightness = cx.new(|_| slider_state(definition.brightness_max, current.brightness));
        let speed = cx.new(|_| slider_state(definition.speed_max, current.speed));
        let color = cx.new(|cx| ColorPickerState::new(window, cx).default_value(rgb_to_hsla(current.color)));

        let subscriptions = vec![
            cx.subscribe_in(&effect, window, |page, _, event, _, cx| {
                let SelectEvent::Confirm(Some(mode)) = event else { return };
                page.edit(cx, |light| light.mode = *mode as u8);
            }),
            cx.subscribe_in(&brightness, window, |page, _, event, _, cx| {
                let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
                page.edit(cx, |light| light.brightness = value.start() as u8);
            }),
            cx.subscribe_in(&speed, window, |page, _, event, _, cx| {
                let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
                page.edit(cx, |light| light.speed = value.start() as u8);
            }),
            cx.subscribe_in(&color, window, |page, _, event, _, cx| {
                let ColorPickerEvent::Change(Some(color)) = event else { return };
                page.edit(cx, |light| light.color = hsla_to_rgb(*color));
            }),
        ];
        Self { context, light, effect, brightness, speed, color, _subscriptions: subscriptions }
    }

    fn edit(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut LightState)) {
        if let Some(light) = self.light.as_mut() {
            change(light);
            cx.notify();
        }
    }

    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(light) = self.light {
            report(window, cx, self.context.session.set_light(&light), Some(texts().saved));
        }
    }
}

fn slider_row(label: &'static str, slider: &Entity<SliderState>, value: u8, disabled: bool) -> impl IntoElement {
    h_flex()
        .gap_3()
        .child(div().w(rems(7.5)).flex_none().child(label))
        .child(div().flex_1().child(Slider::new(slider).disabled(disabled).accessibility_label(label)))
        .child(div().w(rems(2.0)).flex_none().text_right().child(SharedString::from(value.to_string())))
}

impl Render for LightingPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(light) = self.light else { return div() };
        let text = texts();
        let palette = colors(cx);
        let off = light.mode == 0;
        let color_locked = off || light.colorful;
        let swatch = rgb_to_hsla(light.color);

        div().child(
            outlined_card(cx).max_w(rems(40.0)).child(
                v_flex()
                    .gap_5()
                    .py_2()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(div().text_sm().text_color(palette.on_surface_variant).child(text.mode))
                            .child(Select::new(&self.effect).large().accessibility_label(text.mode)),
                    )
                    .child(slider_row(text.brightness, &self.brightness, light.brightness, off))
                    .child(slider_row(text.speed, &self.speed, light.speed, off))
                    .child(
                        Switch::new("colorful")
                            .label(text.colorful)
                            .checked(light.colorful)
                            .large()
                            .disabled(off)
                            .on_change(cx.listener(|page, checked, _, cx| page.edit(cx, |light| light.colorful = *checked))),
                    )
                    .child(
                        h_flex()
                            .gap_3()
                            .map(|row| {
                                if color_locked {
                                    // The picker has no disabled state; show the color, dimmed.
                                    row.child(div().size_8().rounded_lg().bg(swatch).opacity(0.38))
                                } else {
                                    row.child(ColorPicker::new(&self.color).accessibility_label(text.color))
                                }
                            })
                            .child(text.color),
                    )
                    .child(
                        h_flex().child(
                            m3_button("apply", text.apply, ButtonKind::Filled, cx)
                                .on_click(cx.listener(|page, _, window, cx| page.apply(window, cx))),
                        ),
                    ),
            ),
        )
    }
}
