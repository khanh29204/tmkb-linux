//! Macros: a list on the left, the chosen macro's events on the right.
//! Recording listens to the keys typed into this window.

use std::time::Instant;

use gpui_kit::component::button::{Button, ButtonRounded, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::{
    div, prelude::FluentBuilder as _, rems, AppContext as _, Context, Entity, EventEmitter, FocusHandle,
    InteractiveElement as _, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ModifiersChangedEvent,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
};
use tmkb_core::macros::{Macro, MacroEvent, MacroInput};

use super::{PageContext, PageEvent};
use crate::hid_names::{hid_from_key_name, hid_name, remappable_keys};
use crate::i18n::texts;
use crate::theme::{colors, HOVER_LAYER};
use crate::widgets::{M3Disabled as _, hint, m3_button, material, report, ButtonKind, Choice};

const MAX_BYTES: usize = 4096;
const MAX_MACROS: usize = 100;
const MAX_DELAY: u32 = 0xfffff;
const DEFAULT_DELAY: u32 = 10;

/// Bytes the macros take on the keyboard (name byte, header, 4 per event).
fn stored_size(macros: &[Macro]) -> usize {
    macros.iter().map(|item| 4 + 1 + item.events.len() * 4).sum()
}

fn describe(event: &MacroEvent) -> String {
    let text = texts();
    let what = match event.input {
        MacroInput::Key { hid } => hid_name(hid),
        MacroInput::Mouse { buttons } => format!("Mouse {buttons}"),
        MacroInput::Wheel { up } => if up { "Wheel ↑" } else { "Wheel ↓" }.into(),
    };
    format!("{what} {}", if event.pressed { text.press } else { text.release })
}

fn tap(input: MacroInput) -> Vec<MacroEvent> {
    vec![
        MacroEvent { input, pressed: true, delay_ms: DEFAULT_DELAY },
        MacroEvent { input, pressed: false, delay_ms: DEFAULT_DELAY },
    ]
}

/// Modifier presses and releases between two modifier states, as left-hand
/// HID keys (the window does not tell left from right).
fn modifier_events(before: Modifiers, after: Modifiers) -> Vec<MacroEvent> {
    [(before.control, after.control, 0xe0), (before.shift, after.shift, 0xe1), (before.alt, after.alt, 0xe2), (before.platform, after.platform, 0xe3)]
        .into_iter()
        .filter(|(was, now, _)| was != now)
        .map(|(_, now, hid)| MacroEvent { input: MacroInput::Key { hid }, pressed: now, delay_ms: DEFAULT_DELAY })
        .collect()
}

pub struct MacrosPage {
    context: PageContext,
    macros: Vec<Macro>,
    current: usize,
    recording: bool,
    last_recorded: Option<Instant>,
    held_modifiers: Modifiers,
    name_input: Entity<InputState>,
    delay_inputs: Vec<Entity<InputState>>,
    add_key_select: Entity<SelectState<Vec<Choice>>>,
    add_key: u8,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
    row_subscriptions: Vec<Subscription>,
}

impl EventEmitter<PageEvent> for MacrosPage {}

impl MacrosPage {
    pub fn new(context: PageContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let macros = report(window, cx, context.session.load_macros(), None).unwrap_or_default();
        let name_input = cx.new(|cx| InputState::new(window, cx).placeholder(texts().name));
        let key_choices: Vec<Choice> = remappable_keys().map(|key| Choice::new(key.name.clone(), u32::from(key.hid))).collect();
        let add_key_select = cx.new(|cx| SelectState::new(key_choices, Some(Default::default()), window, cx).searchable(true));
        let subscriptions = vec![
            cx.subscribe_in(&name_input, window, |page, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let name = input.read(cx).value().to_string();
                    if let Some(item) = page.macros.get_mut(page.current) {
                        item.name = name;
                        cx.notify();
                    }
                }
            }),
            cx.subscribe_in(&add_key_select, window, |page, _, event, _, _| {
                if let SelectEvent::Confirm(Some(hid)) = event {
                    page.add_key = *hid as u8;
                }
            }),
        ];
        let mut page = Self {
            context,
            macros,
            current: 0,
            recording: false,
            last_recorded: None,
            held_modifiers: Modifiers::default(),
            name_input,
            delay_inputs: Vec::new(),
            add_key_select,
            add_key: 4,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
            row_subscriptions: Vec::new(),
        };
        page.show_macro(0, window, cx);
        page
    }

    /// Makes `index` the edited macro and fills its name and delay fields.
    fn show_macro(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.recording = false;
        self.current = index;
        let name = self.macros.get(index).map(|item| item.name.clone()).unwrap_or_default();
        self.name_input.update(cx, |input, cx| input.set_value(name, window, cx));
        self.rebuild_delay_inputs(window, cx);
        cx.notify();
    }

    fn rebuild_delay_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let delays: Vec<u32> =
            self.macros.get(self.current).map(|item| item.events.iter().map(|event| event.delay_ms).collect()).unwrap_or_default();
        self.row_subscriptions.clear();
        self.delay_inputs = delays
            .into_iter()
            .enumerate()
            .map(|(row, delay)| {
                let input = cx.new(|cx| {
                    InputState::new(window, cx)
                        .default_value(delay.to_string())
                        .validate(|typed, _| typed.chars().all(|character| character.is_ascii_digit()))
                });
                self.row_subscriptions.push(cx.subscribe_in(&input, window, move |page, input, event: &InputEvent, _, cx| {
                    if !matches!(event, InputEvent::Change) {
                        return;
                    }
                    let delay = input.read(cx).value().parse::<u32>().unwrap_or(0).min(MAX_DELAY);
                    if let Some(event) = page.macros.get_mut(page.current).and_then(|item| item.events.get_mut(row)) {
                        event.delay_ms = delay;
                    }
                }));
                input
            })
            .collect();
    }

    /// Adds events to the edited macro. While recording, the previous event
    /// gets the measured time since it happened.
    fn push(&mut self, new_events: Vec<MacroEvent>, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let measured = self.recording.then(|| self.last_recorded.map(|at| now.duration_since(at))).flatten();
        let Some(item) = self.macros.get_mut(self.current) else { return };
        if let (Some(elapsed), Some(previous)) = (measured, item.events.last_mut()) {
            previous.delay_ms = (elapsed.as_millis() as u32).min(MAX_DELAY);
        }
        if self.recording {
            self.last_recorded = Some(now);
        }
        item.events.extend(new_events);
        self.rebuild_delay_inputs(window, cx);
        cx.notify();
    }

    fn toggle_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.recording = !self.recording;
        self.last_recorded = None;
        self.held_modifiers = window.modifiers();
        if self.recording {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Records a key, plus any modifier change the key event shows that no
    /// modifier event reported first.
    fn record_key(&mut self, keystroke: &Keystroke, pressed: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut events = modifier_events(self.held_modifiers, keystroke.modifiers);
        self.held_modifiers = keystroke.modifiers;
        if let Some(hid) = hid_from_key_name(&keystroke.key) {
            events.push(MacroEvent { input: MacroInput::Key { hid }, pressed, delay_ms: DEFAULT_DELAY });
        }
        if !events.is_empty() {
            self.push(events, window, cx);
        }
    }

    fn add_macro(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = format!("{} {}", texts().macros, self.macros.len() + 1);
        self.macros.push(Macro { name, events: Vec::new() });
        self.show_macro(self.macros.len() - 1, window, cx);
    }

    fn delete_macro(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current < self.macros.len() {
            self.macros.remove(self.current);
        }
        self.show_macro(0, window, cx);
    }

    fn delete_event(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.macros.get_mut(self.current) {
            if row < item.events.len() {
                item.events.remove(row);
            }
        }
        self.rebuild_delay_inputs(window, cx);
        cx.notify();
    }

    fn write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        report(window, cx, self.context.session.save_macros(&self.macros), Some(texts().saved));
    }

    fn render_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = texts();
        let palette = colors(cx);
        let bytes = stored_size(&self.macros);
        v_flex()
            .w(rems(16.25))
            .flex_none()
            .gap_3()
            .child(v_flex().gap_1().children(self.macros.iter().enumerate().map(|(index, item)| {
                let is_current = index == self.current;
                div()
                    .id(("macro", index))
                    .px_4()
                    .py_3()
                    .rounded_2xl()
                    .cursor_pointer()
                    .when(is_current, |row| row.bg(palette.secondary_container).text_color(palette.on_secondary_container))
                    .when(!is_current, |row| row.hover(|style| style.bg(palette.on_surface.opacity(HOVER_LAYER))))
                    .on_click(cx.listener(move |page, _, window, cx| page.show_macro(index, window, cx)))
                    .child(format!("M{} {}", index + 1, item.name))
            })))
            .when(self.macros.is_empty(), |list| list.child(hint(text.no_macro, cx)))
            .child(
                h_flex().child(
                    m3_button("new-macro", text.new_macro, ButtonKind::Tonal, cx)
                        .icon(material("add"))
                        .m3_disabled(ButtonKind::Tonal, self.macros.len() >= MAX_MACROS, cx)
                        .on_click(cx.listener(|page, _, window, cx| page.add_macro(window, cx))),
                ),
            )
            .child(Progress::new("macro-bytes").value((bytes as f32 * 100.0 / MAX_BYTES as f32).min(100.0)))
            .child(hint(format!("{bytes} / {MAX_BYTES} {}", text.bytes), cx))
    }

    fn render_editor(&self, item: &Macro, cx: &mut Context<Self>) -> impl IntoElement {
        let text = texts();
        let palette = colors(cx);
        let header_cell = |content: SharedString| div().text_color(palette.on_surface_variant).child(content);
        let delete_button = |id: (&'static str, usize)| {
            Button::new(id).ghost().icon(material("delete")).rounded(ButtonRounded::Size(cx.theme().radius_full())).tooltip(text.delete)
        };
        v_flex()
            .flex_1()
            .gap_4()
            .child(
                h_flex()
                    .gap_3()
                    .child(div().w(rems(16.0)).child(Input::new(&self.name_input)))
                    .child(
                        m3_button(
                            "record",
                            if self.recording { text.stop_recording } else { text.record },
                            if self.recording { ButtonKind::Filled } else { ButtonKind::Tonal },
                            cx,
                        )
                        .icon(material(if self.recording { "stop" } else { "fiber_manual_record" }))
                        .on_click(cx.listener(|page, _, window, cx| page.toggle_recording(window, cx))),
                    )
                    .child(delete_button(("delete-macro", 0)).on_click(cx.listener(|page, _, window, cx| page.delete_macro(window, cx)))),
            )
            .when(self.recording, |editor| editor.child(hint(text.record_hint, cx)))
            .child(
                v_flex()
                    .child(
                        h_flex()
                            .gap_2()
                            .py_1()
                            .border_b_1()
                            .border_color(palette.outline_variant)
                            .child(header_cell("#".into()).w(rems(2.5)))
                            .child(header_cell(text.events.into()).flex_1())
                            .child(header_cell(text.delay.into()).w(rems(8.0)))
                            .child(div().w(rems(2.5))),
                    )
                    .children(item.events.iter().enumerate().map(|(row, event)| {
                        h_flex()
                            .gap_2()
                            .py_1()
                            .border_b_1()
                            .border_color(palette.outline_variant)
                            .child(div().w(rems(2.5)).child(format!("{}", row + 1)))
                            .child(div().flex_1().child(describe(event)))
                            .child(div().w(rems(8.0)).children(self.delay_inputs.get(row).map(Input::new)))
                            .child(
                                delete_button(("delete-event", row))
                                    .on_click(cx.listener(move |page, _, window, cx| page.delete_event(row, window, cx))),
                            )
                    })),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(div().w(rems(12.0)).child(Select::new(&self.add_key_select)))
                    .child(m3_button("add-key", format!("+ {}", text.action_key), ButtonKind::Text, cx).on_click(
                        cx.listener(|page, _, window, cx| page.push(tap(MacroInput::Key { hid: page.add_key }), window, cx)),
                    ))
                    .child(m3_button("add-click", "+ Click", ButtonKind::Text, cx).on_click(
                        cx.listener(|page, _, window, cx| page.push(tap(MacroInput::Mouse { buttons: 1 }), window, cx)),
                    ))
                    .children([("add-wheel-up", "+ Wheel ↑", true), ("add-wheel-down", "+ Wheel ↓", false)].map(
                        |(id, label, up)| {
                            m3_button(id, label, ButtonKind::Text, cx).on_click(cx.listener(move |page, _, window, cx| {
                                let wheel = MacroEvent { input: MacroInput::Wheel { up }, pressed: true, delay_ms: DEFAULT_DELAY };
                                page.push(vec![wheel], window, cx)
                            }))
                        },
                    )),
            )
    }
}

impl Render for MacrosPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = texts();
        let bytes = stored_size(&self.macros);
        let editor = self.macros.get(self.current).cloned().map(|item| self.render_editor(&item, cx));
        v_flex()
            .id("macros-page")
            .track_focus(&self.focus)
            .gap_4()
            .on_key_down(cx.listener(|page, event: &KeyDownEvent, window, cx| {
                if page.recording && !event.is_held {
                    page.record_key(&event.keystroke, true, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_key_up(cx.listener(|page, event: &KeyUpEvent, window, cx| {
                if page.recording {
                    page.record_key(&event.keystroke, false, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_modifiers_changed(cx.listener(|page, event: &ModifiersChangedEvent, window, cx| {
                if page.recording {
                    let changes = modifier_events(page.held_modifiers, event.modifiers);
                    page.held_modifiers = event.modifiers;
                    if !changes.is_empty() {
                        page.push(changes, window, cx);
                    }
                }
            }))
            .child(h_flex().items_start().gap_6().child(self.render_list(cx)).children(editor))
            .child(
                h_flex().justify_end().child(
                    m3_button("write-macros", text.write, ButtonKind::Filled, cx)
                        .icon(material("save"))
                        .m3_disabled(ButtonKind::Filled, bytes > MAX_BYTES, cx)
                        .on_click(cx.listener(|page, _, window, cx| page.write(window, cx))),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_counts_header_and_events() {
        let item = Macro { name: "a".into(), events: tap(MacroInput::Key { hid: 4 }) };
        assert_eq!(stored_size(&[item.clone(), item]), 2 * (5 + 8));
    }

    #[test]
    fn modifier_changes_become_left_hand_key_events() {
        let shift = Modifiers { shift: true, ..Default::default() };
        let pressed = modifier_events(Modifiers::default(), shift);
        assert_eq!(pressed.len(), 1);
        assert_eq!(pressed[0].input, MacroInput::Key { hid: 0xe1 });
        assert!(pressed[0].pressed);
        let released = modifier_events(shift, Modifiers::default());
        assert!(!released[0].pressed);
    }
}
