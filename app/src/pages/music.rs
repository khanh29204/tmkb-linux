//! Music mode: the keys follow the sound the computer plays.

use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{Context, EventEmitter, IntoElement, ParentElement as _, Render, Styled as _, Task, Window};
use tmkb_core::device::KeyDef;
use tmkb_core::lighting::Rgb;

use super::{PageContext, PageEvent};
use crate::backend::MusicUpdate;
use crate::i18n::texts;
use crate::widgets::keyboard_view::{fit_unit, KeyboardView};
use crate::widgets::{content_width, hint, m3_button, material, report, rgb_to_hsla, snackbar, ButtonKind};

/// How often the drawing picks up the newest frame (about 30 per second).
const REDRAW_INTERVAL: Duration = Duration::from_millis(33);

pub struct MusicPage {
    context: PageContext,
    keys: Rc<Vec<KeyDef>>,
    frame: Vec<Rgb>,
    /// Running while `Some`; dropping it stops the redraw loop.
    redraw: Option<Task<()>>,
}

impl EventEmitter<PageEvent> for MusicPage {}

impl Drop for MusicPage {
    /// Leaving the page stops music mode, as before.
    fn drop(&mut self) {
        self.context.session.stop_music();
    }
}

impl MusicPage {
    pub fn new(context: PageContext, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self { keys: Rc::new(context.status.device.keys.clone()), context, frame: Vec::new(), redraw: None }
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.redraw.take().is_some() {
            self.context.session.stop_music();
        } else if let Some(updates) = report(window, cx, self.context.session.start_music(), None) {
            self.redraw = Some(self.follow(updates, window, cx));
        }
        cx.notify();
    }

    fn follow(&self, updates: Receiver<MusicUpdate>, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |page, cx| loop {
            cx.background_executor().timer(REDRAW_INTERVAL).await;
            let mut newest = None;
            let mut failure = None;
            let mut finished = false;
            loop {
                match updates.try_recv() {
                    Ok(MusicUpdate::Frame(frame)) => newest = Some(frame),
                    Ok(MusicUpdate::Failed(message)) => failure = Some(message),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                }
            }
            let still_open = page.update_in(cx, |page, window, cx| {
                if let Some(frame) = newest {
                    page.frame = frame;
                }
                if let Some(message) = failure {
                    snackbar(window, cx, message, true);
                }
                if finished {
                    page.redraw = None;
                }
                cx.notify();
            });
            if finished || still_open.is_err() {
                break;
            }
        })
    }
}

impl Render for MusicPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = texts();
        let running = self.redraw.is_some();
        let unit = fit_unit(&self.keys, content_width(window));
        let bar_colors = self.frame.iter().map(|color| Some(rgb_to_hsla(*color))).collect();
        v_flex()
            .gap_4()
            .child(hint(text.music_hint, cx))
            .child(KeyboardView::new("music-keyboard", self.keys.clone(), unit).bar_colors(bar_colors))
            .child(
                h_flex().child(
                    m3_button("music-toggle", if running { text.stop } else { text.start }, ButtonKind::Filled, cx)
                        .icon(material(if running { "stop" } else { "play_arrow" }))
                        .on_click(cx.listener(|page, _, window, cx| page.toggle(window, cx))),
                ),
            )
    }
}
