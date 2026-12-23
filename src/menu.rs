//! Menu bar with dropdown menus.

use std::rc::Rc;

use gpui_kit::base::Popup;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, ElementId, Entity, IntoElement, RenderOnce, Styled, Window, div, px,
};
use gpui_kit::{InteractiveElement as _, ParentElement as _, StatefulInteractiveElement as _};

use crate::bevel::{BevelStyle, bevel_overlay};
use crate::label::Label;
use crate::metrics;
use crate::theme::{FONT_FAMILY, Scheme};

#[derive(Clone)]
pub struct MenuItem {
    id: String,
    label: String,
    disabled: bool,
    checked: bool,
    separator: bool,
}

impl MenuItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            disabled: false,
            checked: false,
            separator: false,
        }
    }
    pub fn separator() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            disabled: false,
            checked: false,
            separator: true,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
}

#[derive(Clone)]
pub struct Menu {
    label: String,
    items: Vec<MenuItem>,
}

impl Menu {
    pub fn new(label: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self {
            label: label.into(),
            items,
        }
    }
}

pub type MenuSelectHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct MenuBar {
    id: ElementId,
    scheme: Scheme,
    menus: Vec<Menu>,
    on_select: Option<MenuSelectHandler>,
}

impl MenuBar {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            menus: Vec::new(),
            on_select: None,
        }
    }
    pub fn menus(mut self, menus: Vec<Menu>) -> Self {
        self.menus = menus;
        self
    }
    pub fn on_select(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

fn set_open(state: &Entity<Option<usize>>, value: Option<usize>, cx: &mut App) {
    state.update(cx, |v, cx| {
        if *v != value {
            *v = value;
            cx.notify();
        }
    });
}

impl RenderOnce for MenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let open_state =
            window.use_keyed_state((self.id.clone(), "open"), cx, |_, _| None::<usize>);
        let open = *open_state.read(cx);
        let on_select = self.on_select;

        let items: Vec<AnyElement> = self
            .menus
            .into_iter()
            .enumerate()
            .map(|(mi, menu)| {
                let is_open = open == Some(mi);
                let click_state = open_state.clone();
                let hover_state = open_state.clone();
                let trigger = div()
                    .id((self.id.clone(), format!("item-{}", mi)))
                    .relative()
                    .h(px(metrics::MENU_BAR_HEIGHT))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .on_click(move |_, _, cx| {
                        let now = *click_state.read(cx);
                        set_open(
                            &click_state,
                            if now == Some(mi) { None } else { Some(mi) },
                            cx,
                        );
                    })
                    .on_hover(move |hovered, _, cx| {
                        if *hovered && hover_state.read(cx).is_some() {
                            set_open(&hover_state, Some(mi), cx);
                        }
                    })
                    .child(Label::new(menu.label, scheme))
                    .when(is_open, |d| {
                        d.child(bevel_overlay(BevelStyle::ThinPressed, scheme))
                    });
                let mut popup = Popup::new((self.id.clone(), format!("popup-{mi}")), trigger)
                    .anchor(Anchor::TopLeft);
                if is_open {
                    let rows: Vec<AnyElement> = menu
                        .items
                        .into_iter()
                        .enumerate()
                        .map(|(ii, item)| {
                            if item.separator {
                                return div()
                                    .relative()
                                    .h(px(7.0))
                                    .mx(px(2.0))
                                    .child(
                                        div()
                                            .absolute()
                                            .top(px(3.0))
                                            .left_0()
                                            .w_full()
                                            .h(px(1.0))
                                            .bg(scheme.control_dark),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .top(px(4.0))
                                            .left_0()
                                            .w_full()
                                            .h(px(1.0))
                                            .bg(scheme.control_light_light),
                                    )
                                    .into_any_element();
                            }
                            let handler = on_select.clone();
                            let close_state = open_state.clone();
                            let item_id = item.id.clone();
                            let disabled = item.disabled;
                            div()
                                .id((self.id.clone(), format!("item-{mi}-{ii}")))
                                .h(px(metrics::MENU_ITEM_HEIGHT))
                                .flex()
                                .flex_row()
                                .items_center()
                                .pr(px(16.0))
                                .when(!disabled, |d| {
                                    d.hover(|s| s.bg(scheme.menu_highlight)).on_click(
                                        move |_, window, cx| {
                                            set_open(&close_state, None, cx);
                                            if let Some(f) = &handler {
                                                f(item_id.clone(), window, cx);
                                            }
                                        },
                                    )
                                })
                                .child(
                                    div()
                                        .w(px(metrics::MENU_CHECK_WIDTH))
                                        .flex()
                                        .justify_center()
                                        .when(item.checked, |d| d.child(Label::new("✓", scheme))),
                                )
                                .child(Label::new(item.label, scheme).disabled(disabled))
                                .into_any_element()
                        })
                        .collect();
                    popup = popup.content(
                        div()
                            .relative()
                            .min_w(px(180.0))
                            .bg(scheme.menu)
                            .p(px(2.0))
                            .flex()
                            .flex_col()
                            .font_family(FONT_FAMILY)
                            .text_size(px(metrics::FONT_SIZE))
                            .children(rows)
                            .child(bevel_overlay(BevelStyle::Raised, scheme)),
                    );
                }
                popup.into_any_element()
            })
            .collect();

        div()
            .id(self.id)
            .h(px(metrics::MENU_BAR_HEIGHT))
            .bg(scheme.menu_bar)
            .flex()
            .flex_row()
            .items_center()
            .px(px(2.0))
            .font_family(FONT_FAMILY)
            .text_size(px(metrics::FONT_SIZE))
            .text_color(scheme.menu_text)
            .children(items)
    }
}
