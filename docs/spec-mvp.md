# MVP implementation spec (for bounded implementation chunks)

Crate: gpui-98, Rust 2024, dependency gpui-kit =1.0.0
(default-features=false, features gpui-pre+x11). Import GPUI as
`gpui_kit::*`, base primitives as `gpui_kit::base::*`.
PATH for cargo: $HOME/.cargo/bin.

Already written by architect (do not rewrite): src/theme.rs (Scheme,
Rgb, 14 schemes), src/metrics.rs (all layout constants), src/bevel.rs
(BevelStyle, edge_layers, bevel_overlay, focus_rect_overlay),
src/access_key.rs, src/label.rs (Label), src/lib.rs (exports listed
there — your modules must provide exactly those names).

## General control pattern

- Controls are `RenderOnce` structs with builder methods. Every
  interactive control takes `id: impl Into<ElementId>` first, label/
  content next, `scheme: Scheme` last in `new`.
- Internal state (pressed, hover, open, focus handle) via
  `window.use_keyed_state(id, cx, |_, cx| ...)` in render.
  Focus handle pattern (from gpui-base Button):
  `window.use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle()).read(cx).clone()`,
  then `.track_focus(&handle.tab_index(0).tab_stop(true))`.
  GPUI div on_click already fires for Enter/Space when focused.
- Callbacks: `Rc<dyn Fn(&mut Window, &mut App)>` unless noted.
  on_click builder takes `impl Fn(&mut Window, &mut App) + 'static`.
- All sizes from crate::metrics constants. No magic numbers except
  0/1/2 bevel insets. Colors only from Scheme fields.
- Font: Label for text; containers set font_family(theme::FONT_FAMILY),
  text_size(px(metrics::FONT_SIZE)), text_color(scheme.control_text).
- Bevel: relative container + bevel_overlay(style, scheme) as LAST
  child; pad content by bevel::thickness(style).
- No hover effect on push buttons. Toolbar/menu items: thin bevel on
  hover. Pressed content offset metrics::PRESSED_OFFSET (1px).
- Disabled: Label disabled embossing, no click handler, mouse-down
  stops propagation.

## src/controls.rs

Export: Button, CheckBox, RadioButton, GroupBox, TextBox, ComboBox,
ListBox, TabControl, ProgressBar, StatusBar, ToolBar, ToolButton,
ScrollBar. (MessageBox may be added here too.)

- Button::new(id, label, scheme).default(bool).disabled(bool)
  .on_click(f).min_width(f32)
  Height metrics::BUTTON_HEIGHT, min-width BUTTON_MIN_WIDTH,
  padding-x BUTTON_PADDING_X, centered Label. Bevel Raised /
  RaisedFocused if default / RaisedPressed while mouse down.
  Focus dotted rect inset 4 when focused.
- CheckBox::new(id, label, scheme).checked(bool).disabled(bool).on_click(f)
  13px sunken white box; check mark drawn with canvas pixel quads
  (thick polyline), not a text glyph. Label gap CHECKBOX_GAP.
- RadioButton: same API with .selected(bool). 12px white circle
  (rounded-full, 1px border control_dark, plus inner shadow illusion
  optional), 4px black dot when selected.
- GroupBox::new(label, scheme).child(el) (ParentElement).
  Etched bevel; label at top-left inset GROUPBOX_LABEL_INSET with
  scheme.control background patch over the etched line; content
  padding GROUPBOX_PADDING, top padding larger for label.
- TextBox::new(state: Entity<base::input::InputState>, scheme)
  Sunken white box height TEXTBOX_HEIGHT, padding-x
  TEXTBOX_PADDING_X, child base::Input::new(&state). Set font on
  container so input text inherits.
- ComboBox::new(id, scheme).items(Vec<String>).selected(usize)
  .on_select(Fn(usize, &mut Window, &mut App)).width(f32)
  Field: sunken white, selected text, 16px AltRaised button with
  canvas triangle. Dropdown via base::Popup::new(id, trigger)
  .anchor(Anchor::TopLeft).content(list) — Popup paints below the
  trigger. Open state keyed bool toggled by click; item click
  selects + closes; hover item = highlight bg + highlight_text.
  Dropdown: white, sunken bevel, items LIST_ITEM_HEIGHT.
- ListBox::new(id, scheme).items(Vec<String>).selected(Option<usize>)
  .on_select(Fn(usize,...)).height(f32)
  Sunken white, padding LIST_PADDING, item height LIST_ITEM_HEIGHT,
  selected = highlight bg + highlight_text + dotted outline.
  Container focusable; on_key_down up/down moves selection
  (clamped) and calls on_select.
- TabControl::new(id, scheme).tabs(Vec<String>).selected(usize)
  .on_select(Fn(usize,...)).child(page) (ParentElement, one page)
  Tabs row: each tab bg control, height TAB_HEIGHT, padding-x
  TAB_PADDING_X, canvas edges top/left white, right dark_dark+dark,
  no bottom. Selected tab TAB_SELECTED_EXTRA_HEIGHT taller, sits
  over page top border (negative margin / z-order: page first in
  layout below, tab row above with margin-bottom -2 for selected).
  Page: Raised bevel, padding 10.
- ProgressBar::new(scheme).value(f32 0..=1)
  Height PROGRESS_HEIGHT, sunken bevel, canvas blocks:
  block width PROGRESS_BLOCK_WIDTH, gap PROGRESS_BLOCK_GAP,
  color scheme.highlight, count = floor(value * max_blocks).
- StatusBar::new(scheme).panel(text, Option<f32> width)
  Row gap STATUS_PANEL_GAP; panel: ThinPressed/etched 1px bevel,
  height STATUS_PANEL_HEIGHT, padding-x STATUS_PANEL_PADDING_X,
  width None = flex-1.
- ToolBar::new(scheme) ParentElement; container flex row,
  padding TOOLBAR_PADDING, top etched line (canvas or border-t
  white + ...). ToolButton::new(id,label,scheme).toggled(bool)
  .disabled(bool).on_click(f): height TOOLBAR_BUTTON_HEIGHT,
  padding-x TOOLBAR_BUTTON_PADDING_X; hover (on_hover keyed state)
  ThinRaised, pressed/toggled ThinPressed + content offset.
- ScrollBar::new(id, scheme).vertical(bool).value(f32)
  .thumb_fraction(f32).on_change(Fn(f32, &mut Window, &mut App))
  Width/height SCROLLBAR_SIZE. Arrow buttons AltRaised with canvas
  triangles; click arrow = value ±0.1 clamped. Track: white bg +
  gpui_kit::checkerboard(scheme.control, 1.0) dither; click track
  pages ±thumb_fraction toward click. Thumb: Raised bevel,
  size = thumb_fraction of track (min SCROLLBAR_SIZE), position by
  value. Drag: capture bounds via canvas prepaint into keyed state,
  on_mouse_down on thumb sets dragging, on_mouse_move while
  dragging computes value from position; on_mouse_up clears.
  If drag proves unreliable, keep arrows/track and report it.

## src/menu.rs

Export MenuBar, Menu, MenuItem.
- MenuItem::new(id: &str, label) .disabled(bool) .checked(bool);
  MenuItem::separator().
- Menu::new(label, items: Vec<MenuItem>).
- MenuBar::new(id, scheme).menus(Vec<Menu>)
  .on_select(Fn(String, &mut Window, &mut App))
  Bar height MENU_BAR_HEIGHT, items padding-x 8, Label with access
  key underline. Open index in keyed state; click toggles; hovering
  another top item while open switches. Dropdown via base::Popup
  per menu (anchor TopLeft), content only when open: bg scheme.menu,
  Raised bevel, min-width 160, items height MENU_ITEM_HEIGHT,
  left check column MENU_CHECK_WIDTH (✓ canvas or text), label,
  padding-right 16; hover = menu_highlight bg + highlight_text;
  separator = etched horizontal line with margin 3px 2px;
  disabled = embossed label, no click. Item click: on_select(id),
  close.

## src/window_frame.rs

Export ClassicWindow.
- ClassicWindow::new(title, scheme).active(bool) ParentElement.
- Root: size_full, bg scheme.control, relative, Raised bevel
  overlay last, padding WINDOW_FRAME.
- Title bar: height CAPTION_HEIGHT, bg linear_gradient(90.,
  active_caption, gradient_active_caption) or inactive pair;
  title Label bold, color active_caption_text / inactive_caption_text,
  left inset 3. Drag: on_mouse_down on title bar (not buttons)
  window.start_window_move(); double-click (click_count==2)
  window.zoom_window().
- Caption buttons right: minimize, maximize, close; each
  CAPTION_BUTTON_WIDTH x CAPTION_BUTTON_HEIGHT, AltRaised /
  AltPressed while down, glyphs drawn with canvas pixel quads
  (minimize: thick bar bottom-left; maximize: hollow rect with
  thick top; close: X). Group gap CAPTION_BUTTON_GROUP_GAP before
  close. Clicks: window.minimize_window() / zoom_window() /
  remove_window(). Mouse-down on buttons must stop_propagation so
  drag does not start.
- Children below title bar in a flex column, flex-1.

## examples/gallery.rs (chunk B)

Japanese gallery reproducing the approved mockup, plus scheme
switching and interaction counters in the status bar. Spec in the
task message to the implementer.
