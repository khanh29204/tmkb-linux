//! Expanded M3 navigation rail: icon and label in a pill, the chosen page
//! filled with secondary container and its icon drawn filled.

use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonRounded, ButtonVariants as _};
use gpui_kit::component::{v_flex, ActiveTheme as _};
use gpui_kit::{prelude::FluentBuilder as _, rems, App, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, Window};

use crate::theme::{colors, state_layer, HOVER_LAYER, PRESSED_LAYER};
use crate::widgets::{material, RAIL_WIDTH_REMS};

pub struct NavItem {
    pub id: &'static str,
    pub icon: &'static str,
    pub label: SharedString,
}

type OnNavigate = Box<dyn Fn(&'static str, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct NavRail {
    items: Vec<NavItem>,
    current: &'static str,
    on_navigate: OnNavigate,
}

impl NavRail {
    pub fn new(
        items: Vec<NavItem>,
        current: &'static str,
        on_navigate: impl Fn(&'static str, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { items, current, on_navigate: Box::new(on_navigate) }
    }
}

impl RenderOnce for NavRail {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = colors(cx);
        let on_navigate = std::rc::Rc::new(self.on_navigate);
        v_flex()
            .flex_none()
            .w(rems(RAIL_WIDTH_REMS))
            .h_full()
            .pt_11()
            .px_5()
            .gap_1()
            .items_start()
            .bg(palette.surface)
            .children(self.items.into_iter().map(|item| {
                let selected = item.id == self.current;
                let (container, content) = if selected {
                    (palette.secondary_container, palette.on_secondary_container)
                } else {
                    (cx.theme().transparent, palette.on_surface_variant)
                };
                let (hover, active) = if selected {
                    (state_layer(container, content, HOVER_LAYER), state_layer(container, content, PRESSED_LAYER))
                } else {
                    (content.opacity(HOVER_LAYER), content.opacity(PRESSED_LAYER))
                };
                let icon_name = if selected { format!("{}-filled", item.icon) } else { item.icon.to_string() };
                let on_navigate = on_navigate.clone();
                let page = item.id;
                Button::new(item.id)
                    // Children, not `.icon()`, so the icon keeps the rail's 24 px.
                    .accessibility_label(item.label.clone())
                    .child(material(&icon_name).size(rems(1.5)))
                    .child(item.label)
                    .custom(ButtonCustomVariant::new(cx).color(container).foreground(content).hover(hover).active(active))
                    .rounded(ButtonRounded::Size(cx.theme().radius_full()))
                    .h(rems(3.5))
                    .px_4()
                    .gap_3()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .when(selected, |button| button.bg(container))
                    .aria_selected(selected)
                    .on_click(move |_, window, cx| on_navigate(page, window, cx))
            }))
    }
}
