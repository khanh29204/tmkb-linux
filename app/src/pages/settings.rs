//! Settings: key locks, and profile files to export or import.

use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::{
    rems, Context, EventEmitter, IntoElement, ParentElement as _, PathPromptOptions, Render, Styled as _, Window,
};

use super::{PageContext, PageEvent};
use crate::backend::KeyLock;
use crate::i18n::texts;
use crate::widgets::{hint, m3_button, material, outlined_card, report, title, ButtonKind};

pub struct SettingsPage {
    context: PageContext,
    /// Win, Alt+Tab, Alt+F4, as read from the keyboard.
    locks: Option<[bool; 3]>,
}

impl EventEmitter<PageEvent> for SettingsPage {}

fn lock_label(key_lock: KeyLock) -> &'static str {
    let text = texts();
    match key_lock {
        KeyLock::Win => text.lock_win,
        KeyLock::AltTab => text.lock_alt_tab,
        KeyLock::AltF4 => text.lock_alt_f4,
    }
}

impl SettingsPage {
    pub fn new(context: PageContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let read = || -> Result<[bool; 3], String> {
            let mut locks = [false; 3];
            for (position, key_lock) in KeyLock::ALL.into_iter().enumerate() {
                locks[position] = context.session.key_lock(key_lock)?;
            }
            Ok(locks)
        };
        let locks = report(window, cx, read(), None);
        Self { context, locks }
    }

    fn toggle(&mut self, position: usize, enabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        let outcome = self.context.session.set_key_lock(KeyLock::ALL[position], enabled);
        if report(window, cx, outcome, Some(texts().saved)).is_some() {
            if let Some(locks) = self.locks.as_mut() {
                locks[position] = enabled;
            }
            cx.notify();
        }
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = std::env::var("HOME").map(std::path::PathBuf::from).unwrap_or_default();
        let chosen = cx.prompt_for_new_path(&home, Some("tmkb-profile.json"));
        cx.spawn_in(window, async move |page, cx| {
            let Ok(Ok(Some(path))) = chosen.await else { return };
            page.update_in(cx, |page, window, cx| {
                report(window, cx, page.context.session.export_profile(&path), Some(texts().exported));
            })
            .ok();
        })
        .detach();
    }

    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen =
            cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |page, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            page.update_in(cx, |page, window, cx| {
                let outcome = page.context.session.import_profile(&path);
                if report(window, cx, outcome, Some(texts().saved)).is_some() {
                    cx.emit(PageEvent::Reconnect);
                }
            })
            .ok();
        })
        .detach();
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = texts();
        let lock_switches: Vec<_> = self
            .locks
            .into_iter()
            .flat_map(|locks| KeyLock::ALL.into_iter().enumerate().map(move |(position, key_lock)| (position, key_lock, locks[position])))
            .map(|(position, key_lock, enabled)| {
                Switch::new(("lock", position))
                    .label(lock_label(key_lock))
                    .checked(enabled)
                    .large()
                    .on_change(cx.listener(move |page, enabled, window, cx| page.toggle(position, *enabled, window, cx)))
            })
            .collect();
        v_flex()
            .gap_4()
            .child(outlined_card(cx).max_w(rems(40.0)).child(v_flex().gap_5().child(title(text.locks)).children(lock_switches)))
            .child(
                outlined_card(cx).max_w(rems(40.0)).child(
                    v_flex()
                        .gap_5()
                        .child(title(text.profiles))
                        .child(hint(text.profiles_hint, cx))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    m3_button("export-profile", text.export_profile, ButtonKind::Tonal, cx)
                                        .icon(material("download"))
                                        .on_click(cx.listener(|page, _, window, cx| page.export(window, cx))),
                                )
                                .child(
                                    m3_button("import-profile", text.import_profile, ButtonKind::Tonal, cx)
                                        .icon(material("upload"))
                                        .on_click(cx.listener(|page, _, window, cx| page.import(window, cx))),
                                ),
                        ),
                ),
            )
    }
}
