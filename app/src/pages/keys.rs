//! Keys: pick a key on the drawing, choose what it sends, then write the
//! changed keys to the keyboard in one go.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{InputEvent, InputState, NumberInput, NumberInputEvent, StepAction};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::{
    div, prelude::FluentBuilder as _, rems, AppContext as _, Context, Entity, EventEmitter, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window,
};
use tmkb_core::device::KeyDef;
use tmkb_core::keymap::{KeyAction, MouseButton};
use tmkb_core::macros::Macro;

use super::{PageContext, PageEvent};
use crate::hid_names::{action_label, mouse_button_name, remappable_keys, CONSUMER_KEYS, MODIFIER_BITS, MOUSE_BUTTONS};
use crate::i18n::texts;
use crate::theme::colors;
use crate::widgets::keyboard_view::{fit_unit, KeyPress, KeyboardView};
use crate::widgets::{M3Disabled as _, content_width, hint, m3_button, material, report, segmented, title, ButtonKind, Choice, Segment};

type ChoiceSelect = Entity<SelectState<Vec<Choice>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActionKind {
    Key,
    Mouse,
    Consumer,
    Macro,
    Fn,
    None,
}

impl ActionKind {
    const ALL: [ActionKind; 6] =
        [ActionKind::Key, ActionKind::Mouse, ActionKind::Consumer, ActionKind::Macro, ActionKind::Fn, ActionKind::None];

    fn of(action: &KeyAction) -> ActionKind {
        match action {
            KeyAction::Key { .. } => ActionKind::Key,
            KeyAction::Mouse { .. } => ActionKind::Mouse,
            KeyAction::Consumer { .. } => ActionKind::Consumer,
            KeyAction::Macro { .. } => ActionKind::Macro,
            KeyAction::Fn { .. } => ActionKind::Fn,
            KeyAction::None | KeyAction::Raw { .. } => ActionKind::None,
        }
    }

    fn label(self) -> &'static str {
        let text = texts();
        match self {
            ActionKind::Key => text.action_key,
            ActionKind::Mouse => text.action_mouse,
            ActionKind::Consumer => text.action_media,
            ActionKind::Macro => text.action_macro,
            ActionKind::Fn => text.action_fn,
            ActionKind::None => text.action_none,
        }
    }

    /// What a key becomes when the user switches it to this kind.
    fn default_action(self) -> KeyAction {
        match self {
            ActionKind::Key => KeyAction::Key { hid: 4, mods: 0 },
            ActionKind::Mouse => KeyAction::Mouse { button: MouseButton::Left },
            ActionKind::Consumer => KeyAction::Consumer { usage: CONSUMER_KEYS[0].0 },
            ActionKind::Macro => KeyAction::Macro { index: 0, mode: 1, count: 1 },
            ActionKind::Fn => KeyAction::Fn { variant: 0 },
            ActionKind::None => KeyAction::None,
        }
    }
}

fn mouse_value(button: MouseButton) -> u32 {
    MOUSE_BUTTONS.iter().position(|candidate| *candidate == button).unwrap_or(0) as u32
}

fn macro_choices(macros: &[Macro]) -> Vec<Choice> {
    macros.iter().enumerate().map(|(index, item)| Choice::new(format!("M{} {}", index + 1, item.name), index as u32)).collect()
}

pub struct KeysPage {
    context: PageContext,
    keys: Rc<Vec<KeyDef>>,
    keymap: Vec<KeyAction>,
    changes: BTreeMap<usize, KeyAction>,
    current: Option<usize>,
    key_select: ChoiceSelect,
    mouse_select: ChoiceSelect,
    consumer_select: ChoiceSelect,
    macro_select: ChoiceSelect,
    play_count: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PageEvent> for KeysPage {}

impl KeysPage {
    pub fn new(context: PageContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let keymap = report(window, cx, context.session.keymap(), None).unwrap_or_default();
        let macros = report(window, cx, context.session.load_macros(), None).unwrap_or_default();

        let mut key_choices = vec![Choice::new("—", 0)];
        key_choices.extend(remappable_keys().map(|key| Choice::new(key.name.clone(), u32::from(key.hid))));
        let mouse_choices: Vec<Choice> =
            MOUSE_BUTTONS.iter().map(|button| Choice::new(mouse_button_name(*button), mouse_value(*button))).collect();
        let consumer_choices: Vec<Choice> =
            CONSUMER_KEYS.iter().map(|(usage, name)| Choice::new(*name, u32::from(*usage))).collect();

        let key_select = cx.new(|cx| SelectState::new(key_choices, None, window, cx).searchable(true));
        let mouse_select = cx.new(|cx| SelectState::new(mouse_choices, None, window, cx));
        let consumer_select = cx.new(|cx| SelectState::new(consumer_choices, None, window, cx));
        let macro_select = cx.new(|cx| SelectState::new(macro_choices(&macros), None, window, cx));
        // No `step()`: the steps come back as events, so this page sees them.
        let play_count = cx.new(|cx| InputState::new(window, cx).default_value("1").min(1.0).max(255.0));

        let subscriptions = vec![
            cx.subscribe_in(&key_select, window, |page, _, event, _, cx| {
                let SelectEvent::Confirm(Some(hid)) = event else { return };
                page.update_action(cx, |action| {
                    if let KeyAction::Key { hid: key_hid, .. } = action {
                        *key_hid = *hid as u8;
                    }
                });
            }),
            cx.subscribe_in(&mouse_select, window, |page, _, event, _, cx| {
                let SelectEvent::Confirm(Some(position)) = event else { return };
                let button = MOUSE_BUTTONS[*position as usize];
                page.update_action(cx, |action| *action = KeyAction::Mouse { button });
            }),
            cx.subscribe_in(&consumer_select, window, |page, _, event, _, cx| {
                let SelectEvent::Confirm(Some(usage)) = event else { return };
                page.update_action(cx, |action| *action = KeyAction::Consumer { usage: *usage as u16 });
            }),
            cx.subscribe_in(&macro_select, window, |page, _, event, _, cx| {
                let SelectEvent::Confirm(Some(index)) = event else { return };
                page.update_action(cx, |action| {
                    if let KeyAction::Macro { index: macro_index, .. } = action {
                        *macro_index = *index as u8;
                    }
                });
            }),
            cx.subscribe_in(&play_count, window, |page, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let typed = input.read(cx).value().trim().parse::<u32>().unwrap_or(1);
                    page.set_play_count(typed, cx);
                }
            }),
            cx.subscribe_in(&play_count, window, |page, input, event: &NumberInputEvent, window, cx| {
                let NumberInputEvent::Step(step) = event;
                let current = input.read(cx).value().trim().parse::<u32>().unwrap_or(1);
                let next = match step {
                    StepAction::Increment => current + 1,
                    StepAction::Decrement => current.saturating_sub(1),
                }
                .clamp(1, 255);
                input.update(cx, |input, cx| input.set_value(next.to_string(), window, cx));
                page.set_play_count(next, cx);
            }),
        ];

        Self {
            keys: Rc::new(context.status.device.keys.clone()),
            context,
            keymap,
            changes: BTreeMap::new(),
            current: None,
            key_select,
            mouse_select,
            consumer_select,
            macro_select,
            play_count,
            _subscriptions: subscriptions,
        }
    }

    fn effective(&self, slot: usize) -> Option<KeyAction> {
        self.changes.get(&slot).or_else(|| self.keymap.get(slot)).copied()
    }

    fn put(&mut self, action: KeyAction, cx: &mut Context<Self>) {
        if let Some(slot) = self.current {
            self.changes.insert(slot, action);
            cx.notify();
        }
    }

    fn update_action(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut KeyAction)) {
        if let Some(mut action) = self.current.and_then(|slot| self.effective(slot)) {
            change(&mut action);
            self.put(action, cx);
        }
    }

    fn set_play_count(&mut self, count: u32, cx: &mut Context<Self>) {
        let count = count.clamp(1, 255) as u8;
        self.update_action(cx, |action| {
            if let KeyAction::Macro { count: play_count, .. } = action {
                *play_count = count;
            }
        });
    }

    /// Shows the controls for the clicked key with its current action.
    fn pick_key(&mut self, slot: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.current = Some(slot);
        self.sync_controls(window, cx);
        cx.notify();
    }

    fn sync_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(action) = self.current.and_then(|slot| self.effective(slot)) else { return };
        match action {
            KeyAction::Key { hid, .. } => {
                self.key_select.update(cx, |select, cx| select.set_selected_value(&u32::from(hid), window, cx));
            }
            KeyAction::Mouse { button } => {
                self.mouse_select.update(cx, |select, cx| select.set_selected_value(&mouse_value(button), window, cx));
            }
            KeyAction::Consumer { usage } => {
                self.consumer_select.update(cx, |select, cx| select.set_selected_value(&u32::from(usage), window, cx));
            }
            KeyAction::Macro { index, count, .. } => {
                self.macro_select.update(cx, |select, cx| select.set_selected_value(&u32::from(index), window, cx));
                self.play_count.update(cx, |input, cx| input.set_value(count.to_string(), window, cx));
            }
            _ => {}
        }
    }

    fn set_kind(&mut self, kind: ActionKind, window: &mut Window, cx: &mut Context<Self>) {
        let current_kind = self.current.and_then(|slot| self.effective(slot)).map(|action| ActionKind::of(&action));
        if current_kind != Some(kind) {
            self.put(kind.default_action(), cx);
            self.sync_controls(window, cx);
        }
    }

    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(keymap) = report(window, cx, self.context.session.keymap(), None) {
            self.keymap = keymap;
            self.changes.clear();
            self.sync_controls(window, cx);
            cx.notify();
        }
    }

    fn write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let changes: Vec<(usize, KeyAction)> = self.changes.iter().map(|(slot, action)| (*slot, *action)).collect();
        if report(window, cx, self.context.session.set_keys(&changes), Some(texts().saved)).is_some() {
            self.reload(window, cx);
        }
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if report(window, cx, self.context.session.reset_keys(), Some(texts().saved)).is_some() {
            self.reload(window, cx);
        }
    }

    fn render_editor(&self, slot: usize, action: KeyAction, cx: &mut Context<Self>) -> impl IntoElement {
        let text = texts();
        let palette = colors(cx);
        let key_name = self.keys.iter().find(|key| usize::from(key.index) == slot).map(|key| key.label.clone());
        let kind = ActionKind::of(&action);
        let page = cx.entity().downgrade();
        let segments = ActionKind::ALL
            .iter()
            .map(|candidate| Segment {
                id: ("kind", *candidate as usize).into(),
                label: candidate.label().into(),
                selected: *candidate == kind,
            })
            .collect();
        let modifiers = match action {
            KeyAction::Key { mods, .. } => Some(mods),
            _ => None,
        };

        v_flex()
            .gap_3()
            .p_4()
            .rounded_3xl()
            .bg(palette.surface_container)
            .child(
                h_flex()
                    .gap_2()
                    .child(title(key_name.unwrap_or_default()))
                    .child(hint(format!("· {}", action_label(&action)), cx).text_xl()),
            )
            .child(h_flex().child(segmented(
                segments,
                move |position, window, cx| {
                    page.update(cx, |page, cx| page.set_kind(ActionKind::ALL[position], window, cx)).ok();
                },
                cx,
            )))
            .when_some(modifiers, |editor, mods| {
                editor.child(
                    h_flex()
                        .flex_wrap()
                        .gap_4()
                        .children(MODIFIER_BITS.iter().map(|(bit, name)| {
                            let bit = *bit;
                            Checkbox::new(("modifier", usize::from(bit)))
                                .label(*name)
                                .checked(mods & bit != 0)
                                .on_change(cx.listener(move |page, _, _, cx| {
                                    page.update_action(cx, |action| {
                                        if let KeyAction::Key { mods, .. } = action {
                                            *mods ^= bit;
                                        }
                                    });
                                }))
                        }))
                        .child(
                            div().w(rems(16.0)).child(Select::new(&self.key_select).large().placeholder(text.action_key)),
                        ),
                )
            })
            .when(kind == ActionKind::Mouse, |editor| {
                editor.child(div().w(rems(16.0)).child(Select::new(&self.mouse_select).large()))
            })
            .when(kind == ActionKind::Consumer, |editor| {
                editor.child(div().w(rems(16.0)).child(Select::new(&self.consumer_select).large()))
            })
            .when(kind == ActionKind::Macro, |editor| {
                editor.child(div().w(rems(16.0)).child(Select::new(&self.macro_select).large())).child(
                    h_flex()
                        .gap_3()
                        .child(text.play_times)
                        .child(div().w(rems(8.0)).child(NumberInput::new(&self.play_count))),
                )
            })
    }
}

impl Render for KeysPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = texts();
        let palette = colors(cx);
        let unit = fit_unit(&self.keys, content_width(window));
        let labels: Vec<SharedString> = self
            .keys
            .iter()
            .map(|key| self.effective(usize::from(key.index)).map(|action| action_label(&action)).unwrap_or_default().into())
            .collect();
        let slots = self.keymap.len().max(self.keys.iter().map(|key| usize::from(key.index) + 1).max().unwrap_or(0));
        let selected = (0..slots).map(|slot| Some(slot) == self.current).collect();
        let bar_colors = (0..slots).map(|slot| self.changes.contains_key(&slot).then_some(palette.tertiary)).collect();
        let pending = self.changes.len();
        let editing = self.current.and_then(|slot| self.effective(slot).map(|action| (slot, action)));

        v_flex()
            .gap_4()
            .child(
                KeyboardView::new("keys-keyboard", self.keys.clone(), unit)
                    .labels(labels)
                    .selected(selected)
                    .bar_colors(bar_colors)
                    .on_key(cx.listener(|page, press: &KeyPress, window, cx| page.pick_key(press.slot, window, cx))),
            )
            .map(|column| match editing {
                Some((slot, action)) => column.child(self.render_editor(slot, action, cx)),
                None => column.child(hint(text.pick_key, cx)),
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        m3_button("reset-keys", text.reset_keys, ButtonKind::Text, cx)
                            .icon(material("restart_alt"))
                            .on_click(cx.listener(|page, _, window, cx| page.reset(window, cx))),
                    )
                    .child(div().flex_1())
                    .when(pending > 0, |row| row.child(hint(format!("{pending} {}", text.pending), cx)))
                    .child(
                        m3_button("write-keys", text.write, ButtonKind::Filled, cx)
                            .icon(material("save"))
                            .m3_disabled(ButtonKind::Filled, pending == 0, cx)
                            .on_click(cx.listener(|page, _, window, cx| page.write(window, cx))),
                    ),
            )
    }
}
