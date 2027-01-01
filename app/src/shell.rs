//! The window: navigation rail on the left, header and the chosen page.

use std::rc::Rc;

use gpui_kit::component::h_flex;
use gpui_kit::component::v_flex;
use gpui_kit::{
    div, prelude::FluentBuilder as _, rems, AnyView, AppContext as _, Context, Entity, EventEmitter,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window,
};

use crate::backend::Session;
use crate::i18n::texts;
use crate::pages::{
    firmware::FirmwarePage, key_colors::KeyColorsPage, keys::KeysPage, lighting::LightingPage, macros::MacrosPage,
    music::MusicPage, settings::SettingsPage, PageContext, PageEvent,
};
use crate::theme::{colors, follow_appearance};
use crate::widgets::nav_rail::{NavItem, NavRail};
use crate::widgets::{banner, m3_button, material, ButtonKind, PAGE_PADDING_REMS};

pub struct Shell {
    context: PageContext,
    page: &'static str,
    page_view: Option<AnyView>,
    page_subscription: Option<Subscription>,
    _appearance: Subscription,
}

fn nav_items() -> Vec<NavItem> {
    let text = texts();
    vec![
        NavItem { id: "light", icon: "lightbulb", label: text.lighting.into() },
        NavItem { id: "colors", icon: "palette", label: text.key_colors.into() },
        NavItem { id: "keys", icon: "keyboard", label: text.keys.into() },
        NavItem { id: "macros", icon: "smart_toy", label: text.macros.into() },
        NavItem { id: "music", icon: "music_note", label: text.music.into() },
        NavItem { id: "fw", icon: "memory", label: text.firmware.into() },
        NavItem { id: "settings", icon: "settings", label: text.settings.into() },
    ]
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = Rc::new(Session::default());
        let status = session.connect();
        let appearance = window.observe_window_appearance(|window, cx| follow_appearance(window.appearance(), cx));
        follow_appearance(window.appearance(), cx);
        let mut shell = Self {
            context: PageContext { session, status },
            page: "light",
            page_view: None,
            page_subscription: None,
            _appearance: appearance,
        };
        shell.mount_page(window, cx);
        shell
    }

    fn navigate(&mut self, page: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
            self.mount_page(window, cx);
        }
    }

    fn reconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.context.status = self.context.session.connect();
        self.mount_page(window, cx);
    }

    /// Builds a fresh page, so it reads the keyboard again, as the old app did.
    fn mount_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let context = self.context.clone();
        match self.page {
            "colors" => self.mount(cx.new(|cx| KeyColorsPage::new(context, window, cx)), window, cx),
            "keys" => self.mount(cx.new(|cx| KeysPage::new(context, window, cx)), window, cx),
            "macros" => self.mount(cx.new(|cx| MacrosPage::new(context, window, cx)), window, cx),
            "music" => self.mount(cx.new(|cx| MusicPage::new(context, window, cx)), window, cx),
            "fw" => self.mount(cx.new(|cx| FirmwarePage::new(context, window, cx)), window, cx),
            "settings" => self.mount(cx.new(|cx| SettingsPage::new(context, window, cx)), window, cx),
            _ => self.mount(cx.new(|cx| LightingPage::new(context, window, cx)), window, cx),
        }
        cx.notify();
    }

    fn mount<V: Render + EventEmitter<PageEvent>>(&mut self, view: Entity<V>, window: &mut Window, cx: &mut Context<Self>) {
        self.page_subscription = Some(cx.subscribe_in(&view, window, |shell, _, event, window, cx| match event {
            PageEvent::Reconnect => shell.reconnect(window, cx),
        }));
        self.page_view = Some(view.into());
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = colors(cx);
        let text = texts();
        let shell = cx.entity().downgrade();
        let device_name = self.context.status.device.name.clone();
        h_flex()
            .size_full()
            .items_start()
            .bg(palette.surface)
            .text_color(palette.on_surface)
            .child(NavRail::new(nav_items(), self.page, move |page, window, cx| {
                shell.update(cx, |shell, cx| shell.navigate(page, window, cx)).ok();
            }))
            .child(
                v_flex()
                    .id("page-area")
                    .flex_1()
                    .h_full()
                    .overflow_y_scroll()
                    .px(rems(PAGE_PADDING_REMS))
                    .pt_4()
                    .pb_7()
                    .gap_4()
                    .child(
                        h_flex()
                            .justify_between()
                            .child(div().text_size(rems(1.75)).line_height(rems(2.25)).child(device_name))
                            .child(
                                m3_button("reconnect", text.reconnect, ButtonKind::Tonal, cx)
                                    .icon(material("refresh"))
                                    .on_click(cx.listener(|shell, _, window, cx| shell.reconnect(window, cx))),
                            ),
                    )
                    .when(self.context.status.demo, |area| area.child(banner(text.demo, cx)))
                    .children(self.page_view.clone()),
            )
    }
}
