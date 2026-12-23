//! Menu bar with dropdown menus.
//!
//! Win98 menu behaviour: Esc closes and returns focus, an outside click
//! closes and is consumed (the control below is not pressed), hovering
//! another title switches menus, arrow keys move the highlight, Enter
//! chooses, Alt+access-key opens a menu, and a plain access key chooses
//! an item while a menu is open.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::Popup;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, ElementId, Entity, FocusHandle, IntoElement, RenderOnce, Styled,
    Subscription, Window, div, px,
};
use gpui_kit::{InteractiveElement as _, ParentElement as _, StatefulInteractiveElement as _};

use crate::access_key;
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
    fn selectable(&self) -> bool {
        !self.separator && !self.disabled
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

#[derive(Default)]
struct MenuBarState {
    open: Option<usize>,
    highlight: Option<usize>,
    return_focus: Option<FocusHandle>,
}

/// Latest menus + handler, shared with the keystroke interceptor (which is
/// registered once but must see current data, e.g. check marks).
#[derive(Default)]
struct MenuBarData {
    menus: Vec<Menu>,
    on_select: Option<MenuSelectHandler>,
}

fn first_selectable(items: &[MenuItem]) -> Option<usize> {
    items.iter().position(|i| i.selectable())
}

fn last_selectable(items: &[MenuItem]) -> Option<usize> {
    items.iter().rposition(|i| i.selectable())
}

/// Next selectable index from `current` moving `dir` (+1/-1), wrapping and
/// skipping separators and disabled items.
fn step_selectable(items: &[MenuItem], current: Option<usize>, dir: isize) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let Some(start) = current else {
        return if dir >= 0 {
            first_selectable(items)
        } else {
            last_selectable(items)
        };
    };
    let n = items.len() as isize;
    let mut i = start as isize;
    for _ in 0..items.len() {
        i = (i + dir).rem_euclid(n);
        if items[i as usize].selectable() {
            return Some(i as usize);
        }
    }
    None
}

fn open_menu(
    state: &Entity<MenuBarState>,
    focus: &FocusHandle,
    menu: usize,
    highlight: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) {
    let previous = window.focused(cx);
    state.update(cx, |s, cx| {
        if s.open.is_none() {
            // Remember where focus returns on Esc / selection. If the menu
            // bar itself already has focus, keep the older target.
            if let Some(prev) = previous
                && prev != *focus
            {
                s.return_focus = Some(prev);
            }
        }
        s.open = Some(menu);
        s.highlight = highlight;
        cx.notify();
    });
    focus.focus(window, cx);
}

fn close_menu(state: &Entity<MenuBarState>, window: &mut Window, cx: &mut App) {
    let return_focus = state.update(cx, |s, cx| {
        s.open = None;
        s.highlight = None;
        cx.notify();
        s.return_focus.take()
    });
    if let Some(handle) = return_focus {
        handle.focus(window, cx);
    }
}

fn choose(
    state: &Entity<MenuBarState>,
    data: &Rc<RefCell<MenuBarData>>,
    menu: usize,
    item: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let (id, handler) = {
        let data = data.borrow();
        let Some(entry) = data.menus.get(menu).and_then(|m| m.items.get(item)) else {
            return;
        };
        if !entry.selectable() {
            return;
        }
        (entry.id.clone(), data.on_select.clone())
    };
    close_menu(state, window, cx);
    if let Some(f) = handler {
        f(id, window, cx);
    }
}

/// Handle a keystroke for the menu bar. Returns true when consumed.
/// `alt` distinguishes Alt+access-key (opens) from a plain access key
/// (chooses while open).
#[allow(clippy::too_many_arguments)]
fn handle_key(
    state: &Entity<MenuBarState>,
    data: &Rc<RefCell<MenuBarData>>,
    focus: &FocusHandle,
    key: &str,
    alt: bool,
    control: bool,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if control {
        return false;
    }
    let (open, highlight) = {
        let s = state.read(cx);
        (s.open, s.highlight)
    };
    if alt {
        // Alt+access-key opens (or closes, if that menu is already open).
        let Some(ch) = key.chars().next().filter(|_| key.chars().count() == 1) else {
            return false;
        };
        let ch = ch.to_lowercase().next().unwrap_or(ch);
        let found = data
            .borrow()
            .menus
            .iter()
            .position(|m| access_key::parse(&m.label).key == Some(ch));
        let Some(mi) = found else {
            return false;
        };
        if open == Some(mi) {
            close_menu(state, window, cx);
        } else {
            let first = first_selectable(&data.borrow().menus[mi].items);
            open_menu(state, focus, mi, first, window, cx);
        }
        return true;
    }
    let Some(mi) = open else {
        return false;
    };
    let menu_count = data.borrow().menus.len();
    match key {
        "escape" => {
            close_menu(state, window, cx);
            true
        }
        "down" | "up" => {
            let dir = if key == "down" { 1 } else { -1 };
            let next = step_selectable(&data.borrow().menus[mi].items, highlight, dir);
            state.update(cx, |s, cx| {
                s.highlight = next;
                cx.notify();
            });
            true
        }
        "left" | "right" => {
            if menu_count == 0 {
                return true;
            }
            let dir: isize = if key == "right" { 1 } else { -1 };
            let next = (mi as isize + dir).rem_euclid(menu_count as isize) as usize;
            let first = first_selectable(&data.borrow().menus[next].items);
            open_menu(state, focus, next, first, window, cx);
            true
        }
        "enter" => {
            if let Some(ii) = highlight {
                choose(state, data, mi, ii, window, cx);
            } else {
                close_menu(state, window, cx);
            }
            true
        }
        _ => {
            // Plain access key chooses the item immediately.
            let Some(ch) = key.chars().next().filter(|_| key.chars().count() == 1) else {
                return false;
            };
            let ch = ch.to_lowercase().next().unwrap_or(ch);
            let found = data.borrow().menus[mi]
                .items
                .iter()
                .position(|i| i.selectable() && access_key::parse(&i.label).key == Some(ch));
            match found {
                Some(ii) => {
                    choose(state, data, mi, ii, window, cx);
                    true
                }
                None => false,
            }
        }
    }
}

impl RenderOnce for MenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| {
            MenuBarState::default()
        });
        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let data: Rc<RefCell<MenuBarData>> = window
            .use_keyed_state((self.id.clone(), "data"), cx, |_, _| {
                Rc::new(RefCell::new(MenuBarData::default()))
            })
            .read(cx)
            .clone();
        {
            let mut d = data.borrow_mut();
            d.menus = self.menus.clone();
            d.on_select = self.on_select.clone();
        }
        // Register the Alt+access-key / open-menu key interceptor once.
        // It must run before the focused control sees the key, otherwise
        // Alt+F would never reach the menu bar from a text box.
        let _subscription: Entity<Subscription> =
            window.use_keyed_state((self.id.clone(), "keys"), cx, |_, cx| {
                let state = state.clone();
                let data = data.clone();
                let focus = focus.clone();
                cx.intercept_keystrokes(move |event, window, cx| {
                    let ks = &event.keystroke;
                    if handle_key(
                        &state,
                        &data,
                        &focus,
                        &ks.key,
                        ks.modifiers.alt,
                        ks.modifiers.control || ks.modifiers.platform,
                        window,
                        cx,
                    ) {
                        cx.stop_propagation();
                    }
                })
            });

        let (open, highlight) = {
            let s = state.read(cx);
            (s.open, s.highlight)
        };
        let on_select = self.on_select;

        let items: Vec<AnyElement> = self
            .menus
            .into_iter()
            .enumerate()
            .map(|(mi, menu)| {
                let is_open = open == Some(mi);
                let click_state = state.clone();
                let click_focus = focus.clone();
                let hover_state = state.clone();
                let trigger = div()
                    .id((self.id.clone(), format!("item-{}", mi)))
                    .relative()
                    .h(px(metrics::MENU_BAR_HEIGHT))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .on_click(move |_, window, cx| {
                        if click_state.read(cx).open == Some(mi) {
                            close_menu(&click_state, window, cx);
                        } else {
                            open_menu(&click_state, &click_focus, mi, None, window, cx);
                        }
                    })
                    .on_hover(move |hovered, window, cx| {
                        if *hovered
                            && hover_state.read(cx).open.is_some()
                            && hover_state.read(cx).open != Some(mi)
                        {
                            // Switching by hover keeps keyboard focus where
                            // it is; only the open menu changes.
                            hover_state.update(cx, |s, cx| {
                                s.open = Some(mi);
                                s.highlight = None;
                                cx.notify();
                            });
                            let _ = window;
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
                            let close_state = state.clone();
                            let hover_state = state.clone();
                            let item_id = item.id.clone();
                            let disabled = item.disabled;
                            let is_highlighted = highlight == Some(ii) && !disabled;
                            div()
                                .id((self.id.clone(), format!("item-{mi}-{ii}")))
                                .h(px(metrics::MENU_ITEM_HEIGHT))
                                .flex()
                                .flex_row()
                                .items_center()
                                .pr(px(16.0))
                                .when(is_highlighted, |d| d.bg(scheme.menu_highlight))
                                .when(!disabled, |d| {
                                    d.on_hover(move |hovered, _, cx| {
                                        if *hovered {
                                            hover_state.update(cx, |s, cx| {
                                                if s.highlight != Some(ii) {
                                                    s.highlight = Some(ii);
                                                    cx.notify();
                                                }
                                            });
                                        }
                                    })
                                    .on_click(
                                        move |_, window, cx| {
                                            close_menu(&close_state, window, cx);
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
                                        .when(item.checked, |d| {
                                            d.child(Label::new("✓", scheme).color(
                                                if is_highlighted {
                                                    scheme.highlight_text
                                                } else {
                                                    scheme.menu_text
                                                },
                                            ))
                                        }),
                                )
                                .child(Label::new(item.label, scheme).disabled(disabled).color(
                                    if is_highlighted {
                                        scheme.highlight_text
                                    } else {
                                        scheme.menu_text
                                    },
                                ))
                                .into_any_element()
                        })
                        .collect();
                    let out_state = state.clone();
                    popup = popup.content(
                        div()
                            .id((self.id.clone(), format!("menu-{mi}")))
                            .relative()
                            .min_w(px(180.0))
                            .bg(scheme.menu)
                            .p(px(2.0))
                            .flex()
                            .flex_col()
                            .font_family(FONT_FAMILY)
                            .text_size(px(metrics::FONT_SIZE))
                            .on_mouse_down_out(move |_, window, cx| {
                                // Win98: clicking elsewhere dismisses the
                                // menu and the click is consumed.
                                close_menu(&out_state, window, cx);
                                cx.stop_propagation();
                            })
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
            .track_focus(&focus.tab_index(0).tab_stop(false))
            .children(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<MenuItem> {
        vec![
            MenuItem::new("new", "新規(&N)"),
            MenuItem::separator(),
            MenuItem::new("undo", "元に戻す(&U)").disabled(true),
            MenuItem::new("exit", "終了(&X)"),
        ]
    }

    #[test]
    fn step_skips_separator_and_disabled() {
        let items = items();
        assert_eq!(first_selectable(&items), Some(0));
        assert_eq!(last_selectable(&items), Some(3));
        assert_eq!(step_selectable(&items, None, 1), Some(0));
        assert_eq!(step_selectable(&items, None, -1), Some(3));
        assert_eq!(step_selectable(&items, Some(0), 1), Some(3));
        assert_eq!(step_selectable(&items, Some(3), 1), Some(0));
        assert_eq!(step_selectable(&items, Some(0), -1), Some(3));
    }
}

/// Right-click context menu: same popup, keyboard and dismissal behavior
/// as the menu bar (Esc / outside click closes and is consumed).
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    scheme: Scheme,
    items: Vec<MenuItem>,
    on_select: Option<MenuSelectHandler>,
    children: Vec<AnyElement>,
}

impl ContextMenu {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            items: Vec::new(),
            on_select: None,
            children: Vec::new(),
        }
    }
    pub fn items(mut self, items: Vec<MenuItem>) -> Self {
        self.items = items;
        self
    }
    pub fn on_select(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl gpui_kit::ParentElement for ContextMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

#[derive(Default)]
struct ContextState {
    open: bool,
    highlight: Option<usize>,
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let state =
            window.use_keyed_state((self.id.clone(), "ctx"), cx, |_, _| ContextState::default());
        let focus = window
            .use_keyed_state((self.id.clone(), "ctx-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let (open, highlight) = {
            let s = state.read(cx);
            (s.open, s.highlight)
        };
        let items = self.items;
        let on_select = self.on_select;
        let open_state = state.clone();
        let open_focus = focus.clone();
        let open_items = items.clone();
        let key_state = state.clone();
        let key_items = items.clone();
        let key_select = on_select.clone();
        let trigger = div()
            .id((self.id.clone(), "trigger"))
            .track_focus(&focus.tab_index(0).tab_stop(false))
            .on_mouse_down(gpui_kit::MouseButton::Right, move |_, window, cx| {
                open_focus.focus(window, cx);
                open_state.update(cx, |s, cx| {
                    s.open = true;
                    s.highlight = first_selectable(&open_items);
                    cx.notify();
                });
                cx.stop_propagation();
            })
            .on_key_down(move |event, window, cx| {
                let ks = &event.keystroke;
                let (is_open, hl) = {
                    let s = key_state.read(cx);
                    (s.open, s.highlight)
                };
                if !is_open {
                    // Shift+F10 / Menu key opens, like Win98.
                    if ks.key == "f10" && ks.modifiers.shift {
                        key_state.update(cx, |s, cx| {
                            s.open = true;
                            s.highlight = first_selectable(&key_items);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    return;
                }
                match ks.key.as_str() {
                    "escape" => {
                        key_state.update(cx, |s, cx| {
                            s.open = false;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    "down" | "up" => {
                        let dir = if ks.key == "down" { 1 } else { -1 };
                        let next = step_selectable(&key_items, hl, dir);
                        key_state.update(cx, |s, cx| {
                            s.highlight = next;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    "enter" | "space" => {
                        if let Some(ii) = hl {
                            let id = key_items[ii].id.clone();
                            key_state.update(cx, |s, cx| {
                                s.open = false;
                                cx.notify();
                            });
                            if let Some(f) = &key_select {
                                f(id, window, cx);
                            }
                        }
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            })
            .children(self.children);
        let mut popup = Popup::new((self.id.clone(), "popup"), trigger).anchor(Anchor::TopLeft);
        if open {
            let rows: Vec<AnyElement> = items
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
                    let close_state = state.clone();
                    let hover_state = state.clone();
                    let item_id = item.id.clone();
                    let disabled = item.disabled;
                    let is_highlighted = highlight == Some(ii) && !disabled;
                    div()
                        .id((self.id.clone(), format!("ctx-item-{ii}")))
                        .h(px(metrics::MENU_ITEM_HEIGHT))
                        .flex()
                        .flex_row()
                        .items_center()
                        .pr(px(16.0))
                        .when(is_highlighted, |d| d.bg(scheme.menu_highlight))
                        .when(!disabled, |d| {
                            d.on_hover(move |hovered, _, cx| {
                                if *hovered {
                                    hover_state.update(cx, |s, cx| {
                                        if s.highlight != Some(ii) {
                                            s.highlight = Some(ii);
                                            cx.notify();
                                        }
                                    });
                                }
                            })
                            .on_click(move |_, window, cx| {
                                close_state.update(cx, |s, cx| {
                                    s.open = false;
                                    cx.notify();
                                });
                                if let Some(f) = &handler {
                                    f(item_id.clone(), window, cx);
                                }
                            })
                        })
                        .child(
                            div()
                                .w(px(metrics::MENU_CHECK_WIDTH))
                                .flex()
                                .justify_center()
                                .when(item.checked, |d| {
                                    d.child(Label::new("✓", scheme).color(if is_highlighted {
                                        scheme.highlight_text
                                    } else {
                                        scheme.menu_text
                                    }))
                                }),
                        )
                        .child(Label::new(item.label, scheme).disabled(disabled).color(
                            if is_highlighted {
                                scheme.highlight_text
                            } else {
                                scheme.menu_text
                            },
                        ))
                        .into_any_element()
                })
                .collect();
            let out_state = state.clone();
            popup = popup.content(
                div()
                    .id((self.id.clone(), "ctx-menu"))
                    .relative()
                    .min_w(px(180.0))
                    .bg(scheme.menu)
                    .p(px(2.0))
                    .flex()
                    .flex_col()
                    .font_family(FONT_FAMILY)
                    .text_size(px(metrics::FONT_SIZE))
                    .on_mouse_down_out(move |_, _, cx| {
                        out_state.update(cx, |s, cx| {
                            s.open = false;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
                    .children(rows)
                    .child(bevel_overlay(BevelStyle::Raised, scheme)),
            );
        }
        popup
    }
}
