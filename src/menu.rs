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
    Anchor, AnyElement, App, ElementId, Entity, FocusHandle, IntoElement, Pixels, Point,
    RenderOnce, Styled, Subscription, Window, anchored, deferred, div, px,
};
use gpui_kit::{InteractiveElement as _, ParentElement as _, StatefulInteractiveElement as _};

use crate::access_key;
use crate::bevel::{BevelStyle, bevel_overlay};
use crate::label::Label;
use crate::metrics;
use crate::theme::{Scheme, classic_font};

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

type HoverHandler = Rc<dyn Fn(usize, &mut App)>;
type ChooseHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type DismissHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The dropdown surface shared by the menu bar, context menus and
/// [`MenuPopup`]: raised bevel, check column, navy highlight,
/// separators, and outside-click dismissal that consumes the click.
#[allow(clippy::too_many_arguments)]
fn menu_content(
    id: ElementId,
    scheme: Scheme,
    items: Vec<MenuItem>,
    highlight: Option<usize>,
    on_hover: HoverHandler,
    on_choose: ChooseHandler,
    on_dismiss: DismissHandler,
) -> AnyElement {
    let rows: Vec<AnyElement> =
        items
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
                let hover = on_hover.clone();
                let choose = on_choose.clone();
                let disabled = item.disabled;
                let is_highlighted = highlight == Some(ii) && !disabled;
                div()
                    .id((id.clone(), format!("row-{ii}")))
                    .h(px(metrics::MENU_ITEM_HEIGHT))
                    .flex()
                    .flex_row()
                    .items_center()
                    .pr(px(16.0))
                    .when(is_highlighted, |d| d.bg(scheme.menu_highlight))
                    .when(!disabled, |d| {
                        d.on_hover(move |hovered, _, cx| {
                            if *hovered {
                                hover(ii, cx);
                            }
                        })
                        .on_click(move |_, window, cx| choose(ii, window, cx))
                    })
                    .child(
                        div()
                            .relative()
                            .w(px(metrics::MENU_CHECK_WIDTH))
                            .h_full()
                            .flex_none()
                            .when(item.checked, |d| {
                                // Pixel check, not a font glyph: the
                                // text check rendered at whatever
                                // weight/baseline the fallback font had.
                                d.child(crate::glyph::check_glyph(if is_highlighted {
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
    div()
        .id((id, "content"))
        .relative()
        .min_w(px(180.0))
        .bg(scheme.menu)
        .p(px(2.0))
        .flex()
        .flex_col()
        .font(classic_font())
        .text_size(px(metrics::FONT_SIZE))
        .on_mouse_down_out(move |_, window, cx| {
            // Win98: clicking elsewhere dismisses the menu and the
            // click is consumed (the control below is not pressed).
            on_dismiss(window, cx);
            cx.stop_propagation();
        })
        .children(rows)
        .child(bevel_overlay(BevelStyle::Raised, scheme))
        .into_any_element()
}

#[derive(Default)]
struct MenuPopupState {
    highlight: Option<usize>,
    was_open: bool,
}

#[derive(Default)]
struct MenuPopupData {
    open: bool,
    items: Vec<MenuItem>,
    on_select: Option<MenuSelectHandler>,
    on_open_change: Option<crate::common::OpenChangeHandler>,
}

/// A standalone classic menu popup anchored under its trigger (the
/// children). Open state is controlled by the caller: toggle it from
/// the trigger's click / key handler and pass it back through
/// [`MenuPopup::open`]; Esc, outside click (consumed), arrow keys,
/// Enter/Space and access keys are handled here and reported through
/// `on_open_change` / `on_select`. This is the reusable popup behind
/// split/dropdown buttons and context menus.
#[derive(IntoElement)]
pub struct MenuPopup {
    id: ElementId,
    scheme: Scheme,
    items: Vec<MenuItem>,
    open: bool,
    anchor: Anchor,
    at: Option<Point<Pixels>>,
    on_select: Option<MenuSelectHandler>,
    on_open_change: Option<crate::common::OpenChangeHandler>,
    children: Vec<AnyElement>,
}

impl MenuPopup {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            items: Vec::new(),
            open: false,
            anchor: Anchor::TopLeft,
            at: None,
            on_select: None,
            on_open_change: None,
            children: Vec::new(),
        }
    }
    pub fn items(mut self, items: Vec<MenuItem>) -> Self {
        self.items = items;
        self
    }
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }
    /// Open at this window position (the cursor, for context menus)
    /// instead of under the trigger.
    pub fn at(mut self, position: Point<Pixels>) -> Self {
        self.at = Some(position);
        self
    }
    pub fn on_select(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }
}

impl gpui_kit::ParentElement for MenuPopup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for MenuPopup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let state = window.use_keyed_state((self.id.clone(), "popup-state"), cx, |_, _| {
            MenuPopupState::default()
        });
        let data: Rc<RefCell<MenuPopupData>> = window
            .use_keyed_state((self.id.clone(), "popup-data"), cx, |_, _| {
                Rc::new(RefCell::new(MenuPopupData::default()))
            })
            .read(cx)
            .clone();
        {
            let mut d = data.borrow_mut();
            d.open = self.open;
            d.items = self.items.clone();
            d.on_select = self.on_select.clone();
            d.on_open_change = self.on_open_change.clone();
        }
        // Highlight the first selectable item when the popup opens.
        let highlight = state.update(cx, |s, _| {
            if self.open && !s.was_open {
                s.highlight = first_selectable(&self.items);
            }
            if !self.open {
                s.highlight = None;
            }
            s.was_open = self.open;
            s.highlight
        });
        // Keyboard handling while open, intercepted so it works no
        // matter which control holds focus (the trigger button does).
        let _subscription: Entity<Subscription> =
            window.use_keyed_state((self.id.clone(), "popup-keys"), cx, |_, cx| {
                let state = state.clone();
                let data = data.clone();
                cx.intercept_keystrokes(move |event, window, cx| {
                    let ks = &event.keystroke;
                    if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                        return;
                    }
                    let (open, items, on_select, on_open_change) = {
                        let d = data.borrow();
                        (
                            d.open,
                            d.items.clone(),
                            d.on_select.clone(),
                            d.on_open_change.clone(),
                        )
                    };
                    if !open {
                        return;
                    }
                    let close = |window: &mut Window, cx: &mut App| {
                        if let Some(f) = &on_open_change {
                            f(false, window, cx);
                        }
                    };
                    let choose = |ii: usize, window: &mut Window, cx: &mut App| {
                        if let Some(item) = items.get(ii)
                            && item.selectable()
                        {
                            let id = item.id.clone();
                            close(window, cx);
                            if let Some(f) = &on_select {
                                f(id, window, cx);
                            }
                        }
                    };
                    match ks.key.as_str() {
                        "escape" => {
                            close(window, cx);
                            cx.stop_propagation();
                        }
                        "down" | "up" => {
                            let dir = if ks.key == "down" { 1 } else { -1 };
                            let cur = state.read(cx).highlight;
                            let next = step_selectable(&items, cur, dir);
                            state.update(cx, |s, cx| {
                                s.highlight = next;
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }
                        "enter" | "space" => {
                            if let Some(ii) = state.read(cx).highlight {
                                choose(ii, window, cx);
                            } else {
                                close(window, cx);
                            }
                            cx.stop_propagation();
                        }
                        _ => {
                            let Some(ch) = ks
                                .key
                                .chars()
                                .next()
                                .filter(|_| ks.key.chars().count() == 1)
                            else {
                                return;
                            };
                            let ch = ch.to_lowercase().next().unwrap_or(ch);
                            if let Some(ii) = items.iter().position(|i| {
                                i.selectable() && access_key::parse(&i.label).key == Some(ch)
                            }) {
                                choose(ii, window, cx);
                                cx.stop_propagation();
                            }
                        }
                    }
                })
            });

        let trigger = div()
            .id((self.id.clone(), "trigger"))
            .children(self.children);
        if !self.open {
            return trigger.into_any_element();
        }
        {
            let hover_state = state.clone();
            let on_hover: HoverHandler = Rc::new(move |ii, cx| {
                hover_state.update(cx, |s, cx| {
                    if s.highlight != Some(ii) {
                        s.highlight = Some(ii);
                        cx.notify();
                    }
                });
            });
            let items = self.items.clone();
            let on_select = self.on_select.clone();
            let on_open_change = self.on_open_change.clone();
            let on_choose: ChooseHandler = Rc::new(move |ii, window, cx| {
                if let Some(item) = items.get(ii)
                    && item.selectable()
                {
                    let id = item.id.clone();
                    if let Some(f) = &on_open_change {
                        f(false, window, cx);
                    }
                    if let Some(f) = &on_select {
                        f(id, window, cx);
                    }
                }
            });
            let dismiss_change = self.on_open_change.clone();
            let on_dismiss: DismissHandler = Rc::new(move |window, cx| {
                if let Some(f) = &dismiss_change {
                    f(false, window, cx);
                }
            });
            let content = menu_content(
                self.id.clone(),
                scheme,
                self.items,
                highlight,
                on_hover,
                on_choose,
                on_dismiss,
            );
            if let Some(position) = self.at {
                return div()
                    .relative()
                    .child(trigger)
                    .child(deferred(anchored().position(position).child(content)))
                    .into_any_element();
            }
            Popup::new((self.id.clone(), "popup"), trigger)
                .anchor(self.anchor)
                .content(content)
                .into_any_element()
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
                    let hover_state = state.clone();
                    let on_hover: HoverHandler = Rc::new(move |ii, cx| {
                        hover_state.update(cx, |s, cx| {
                            if s.highlight != Some(ii) {
                                s.highlight = Some(ii);
                                cx.notify();
                            }
                        });
                    });
                    let choose_state = state.clone();
                    let choose_data = data.clone();
                    let on_choose: ChooseHandler = Rc::new(move |ii, window, cx| {
                        choose(&choose_state, &choose_data, mi, ii, window, cx);
                    });
                    let out_state = state.clone();
                    let on_dismiss: DismissHandler = Rc::new(move |window, cx| {
                        close_menu(&out_state, window, cx);
                    });
                    popup = popup.content(menu_content(
                        (self.id.clone(), format!("menu-{mi}")).into(),
                        scheme,
                        menu.items,
                        highlight,
                        on_hover,
                        on_choose,
                        on_dismiss,
                    ));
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
            .font(classic_font())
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

/// Right-click context menu: the shared [`MenuPopup`] opened by a
/// right click (or Shift+F10) on its children, with the same Esc /
/// outside-click dismissal (click consumed), arrows and access keys.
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

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let open_state = window.use_keyed_state((self.id.clone(), "ctx-open"), cx, |_, _| false);
        let open = *open_state.read(cx);
        let pos_state =
            window.use_keyed_state(
                (self.id.clone(), "ctx-pos"),
                cx,
                |_, _| None::<Point<Pixels>>,
            );
        let position = *pos_state.read(cx);
        let focus = window
            .use_keyed_state((self.id.clone(), "ctx-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let set_open = {
            let open_state = open_state.clone();
            move |value: bool, cx: &mut App| {
                open_state.update(cx, |s, cx| {
                    if *s != value {
                        *s = value;
                        cx.notify();
                    }
                });
            }
        };
        let down_open = set_open.clone();
        let down_pos = pos_state.clone();
        let down_focus = focus.clone();
        let key_open = set_open.clone();
        let trigger = div()
            .id((self.id.clone(), "trigger"))
            .track_focus(&focus.tab_index(0).tab_stop(false))
            .on_mouse_down(gpui_kit::MouseButton::Right, move |event, window, cx| {
                down_focus.focus(window, cx);
                down_pos.update(cx, |pos, cx| {
                    *pos = Some(event.position);
                    cx.notify();
                });
                down_open(true, cx);
                cx.stop_propagation();
            })
            .on_key_down(move |event, _, cx| {
                // Shift+F10 opens, like Win98. While open, MenuPopup's
                // interceptor owns Esc/arrows/Enter/access keys.
                if event.keystroke.key == "f10" && event.keystroke.modifiers.shift {
                    key_open(true, cx);
                    cx.stop_propagation();
                }
            })
            .children(self.children);
        let change_open = set_open;
        let mut popup = MenuPopup::new(self.id.clone(), scheme)
            .items(self.items)
            .open(open)
            .when_some(position, |p, position| p.at(position))
            .on_open_change(move |value, _, cx| change_open(value, cx))
            .child(trigger);
        if let Some(f) = self.on_select {
            popup = popup.on_select(move |id, window, cx| f(id, window, cx));
        }
        popup
    }
}
