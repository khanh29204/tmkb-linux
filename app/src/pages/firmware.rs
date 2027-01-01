//! Firmware: back up or flash, for models with a known flash layout. The T63
//! has none (its chip is not a SinoWealth), so it only shows a note.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::{
    div, prelude::FluentBuilder as _, AppContext as _, Context, Entity, EventEmitter, IntoElement, ParentElement as _,
    PathPromptOptions, Render, SharedString, Styled as _, Task, Window,
};

use super::{PageContext, PageEvent};
use crate::backend::FirmwareUpdate;
use crate::i18n::texts;
use crate::theme::colors;
use crate::widgets::{M3Disabled as _, hint, m3_button, material, report, snackbar, ButtonKind};

const POLL_INTERVAL: Duration = Duration::from_millis(100);

struct Progressing {
    step: String,
    done: usize,
    total: usize,
}

pub struct FirmwarePage {
    context: PageContext,
    progress: Option<Progressing>,
    confirmation: Entity<InputState>,
    _worker: Option<Task<()>>,
}

impl EventEmitter<PageEvent> for FirmwarePage {}

impl FirmwarePage {
    pub fn new(context: PageContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let confirmation = cx.new(|cx| InputState::new(window, cx));
        Self { context, progress: None, confirmation, _worker: None }
    }

    fn phrase(&self) -> String {
        format!("FLASH {}", self.context.status.device.id)
    }

    fn backup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_default();
        let suggested = format!("{}-backup.bin", self.context.status.device.id);
        let chosen = cx.prompt_for_new_path(&home, Some(&suggested));
        cx.spawn_in(window, async move |page, cx| {
            let Ok(Ok(Some(path))) = chosen.await else { return };
            page.update_in(cx, |page, window, cx| page.run(path, false, String::new(), window, cx)).ok();
        })
        .detach();
    }

    fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen =
            cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |page, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            page.update_in(cx, |page, window, cx| {
                if let Some(size) = report(window, cx, page.context.session.firmware_check(&path), None) {
                    page.confirm_flash(path, size, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Asks for the typed phrase before flashing a checked file.
    fn confirm_flash(&mut self, path: PathBuf, size: usize, window: &mut Window, cx: &mut Context<Self>) {
        let text = texts();
        let phrase = self.phrase();
        let confirmation = self.confirmation.clone();
        confirmation.update(cx, |input, cx| input.set_value("", window, cx));
        let page = cx.entity().downgrade();
        let file_name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        window.open_dialog(cx, move |dialog, _, cx| {
            let typed = confirmation.read(cx).value();
            let matches = typed.as_ref() == phrase;
            let page = page.clone();
            let path = path.clone();
            let phrase_for_run = phrase.clone();
            dialog
                .title(SharedString::from(text.firmware_flash))
                .child(
                    v_flex()
                        .gap_3()
                        .child(format!("{}: {file_name} ({size} {})", text.firmware_checked, text.bytes))
                        .child(format!("{} {phrase}", text.firmware_type))
                        .child(Input::new(&confirmation)),
                )
                .footer(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            m3_button("flash-cancel", text.firmware_cancel, ButtonKind::Text, cx)
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            m3_button("flash-go", text.firmware_go, ButtonKind::Filled, cx).m3_disabled(ButtonKind::Filled, !matches, cx).on_click(
                                move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let (path, phrase) = (path.clone(), phrase_for_run.clone());
                                    page.update(cx, |page, cx| page.run(path, true, phrase, window, cx)).ok();
                                },
                            ),
                        ),
                )
        });
    }

    fn run(&mut self, path: PathBuf, write: bool, phrase: String, window: &mut Window, cx: &mut Context<Self>) {
        let outcome = self.context.session.firmware_run(path, write, &phrase);
        let Some(updates) = report(window, cx, outcome, None) else { return };
        self.progress = Some(Progressing { step: "start".into(), done: 0, total: 1 });
        self._worker = Some(self.follow(updates, window, cx));
        cx.notify();
    }

    fn follow(&self, updates: Receiver<FirmwareUpdate>, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |page, cx| loop {
            cx.background_executor().timer(POLL_INTERVAL).await;
            let mut finished = None;
            let mut latest = None;
            loop {
                match updates.try_recv() {
                    Ok(FirmwareUpdate::Progress { step, done, total }) => latest = Some(Progressing { step, done, total }),
                    Ok(FirmwareUpdate::Done(error)) => finished = Some(error),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        finished.get_or_insert(Some("Firmware worker stopped".into()));
                        break;
                    }
                }
            }
            let done = finished.is_some();
            let still_open = page.update_in(cx, |page, window, cx| {
                if let Some(progress) = latest {
                    page.progress = Some(progress);
                }
                if let Some(error) = finished {
                    page.progress = None;
                    let failed = error.is_some();
                    snackbar(window, cx, error.unwrap_or_else(|| texts().firmware_done.into()), failed);
                    cx.emit(PageEvent::Reconnect);
                }
                cx.notify();
            });
            if done || still_open.is_err() {
                break;
            }
        })
    }
}

impl Render for FirmwarePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = texts();
        let status = &self.context.status;
        if status.demo || status.device.isp.is_none() {
            return div().child(hint(text.firmware_demo, cx));
        }
        let palette = colors(cx);
        let busy = self.progress.is_some();
        div().child(
            v_flex()
                .gap_4()
                .child(
                    h_flex()
                        .gap_3()
                        .p_4()
                        .rounded_xl()
                        .border_1()
                        .border_color(palette.outline_variant)
                        .bg(palette.error_container)
                        .text_color(palette.on_error_container)
                        .child(material("warning").size_6())
                        .child(div().flex_1().child(text.firmware_warning)),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            m3_button("firmware-backup", text.firmware_backup, ButtonKind::Tonal, cx)
                                .icon(material("download"))
                                .m3_disabled(ButtonKind::Tonal, busy, cx)
                                .on_click(cx.listener(|page, _, window, cx| page.backup(window, cx))),
                        )
                        .child(
                            m3_button("firmware-flash", text.firmware_flash, ButtonKind::Outlined, cx)
                                .icon(material("upload"))
                                .m3_disabled(ButtonKind::Outlined, busy, cx)
                                .on_click(cx.listener(|page, _, window, cx| page.choose_file(window, cx))),
                        ),
                )
                .when_some(self.progress.as_ref(), |column, progress| {
                    let percent = progress.done as f32 * 100.0 / progress.total.max(1) as f32;
                    column.child(
                        v_flex()
                            .gap_2()
                            .child(format!("{} {}/{}", progress.step, progress.done, progress.total))
                            .child(Progress::new("firmware-progress").value(percent)),
                    )
                }),
        )
    }
}
