//! Every layout constant in one place. Values and their sources are
//! tabulated in `docs/metrics.md`; do not scatter magic numbers in controls.
//!
//! All values are logical pixels at 96 DPI (100%). At higher DPI the whole
//! UI scales by an integer factor only (1x/2x/3x), so 1px bevel lines stay
//! exactly 1 device pixel wide per scale step and never blur.

/// Integer UI scale. Non-integer DPI scaling is deliberately unsupported:
/// it would blur the 1px bevels that define the look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiScale(pub u32);

impl UiScale {
    pub const X1: UiScale = UiScale(1);
    pub const X2: UiScale = UiScale(2);

    /// Pick the integer scale closest to a display scale factor,
    /// rounding down so the UI never overflows: 1.25x/1.5x displays get 1x,
    /// 2x gets 2x. Users may override.
    pub fn from_display_scale(factor: f32) -> UiScale {
        if factor >= 2.75 {
            UiScale(3)
        } else if factor >= 1.75 {
            UiScale(2)
        } else {
            UiScale(1)
        }
    }

    pub fn factor(self) -> f32 {
        self.0 as f32
    }
}

pub const FONT_SIZE: f32 = 11.0;
pub const FONT_SIZE_SMALL: f32 = 9.0;
pub const FONT_SIZE_LARGE: f32 = 13.0;
/// Caption (title bar) height, excluding the window frame.
pub const CAPTION_HEIGHT: f32 = 18.0;
pub const MENU_BAR_HEIGHT: f32 = 18.0;
pub const SCROLLBAR_SIZE: f32 = 16.0;
pub const CAPTION_BUTTON_WIDTH: f32 = 16.0;
pub const CAPTION_BUTTON_HEIGHT: f32 = 14.0;
/// Gap between caption button groups (min/max group vs close).
pub const CAPTION_BUTTON_GROUP_GAP: f32 = 2.0;
pub const WINDOW_FRAME: f32 = 3.0;
pub const WINDOW_PADDING: f32 = 3.0;

pub const BUTTON_MIN_WIDTH: f32 = 75.0;
pub const BUTTON_HEIGHT: f32 = 23.0;
pub const BUTTON_PADDING_X: f32 = 12.0;
/// Pressed content offset.
pub const PRESSED_OFFSET: f32 = 1.0;

pub const CHECKBOX_SIZE: f32 = 13.0;
pub const CHECKBOX_GAP: f32 = 5.0;
pub const RADIO_SIZE: f32 = 12.0;
pub const RADIO_DOT: f32 = 4.0;

pub const TEXTBOX_HEIGHT: f32 = 21.0;
pub const TEXTBOX_PADDING_X: f32 = 3.0;
pub const COMBO_HEIGHT: f32 = 21.0;
pub const COMBO_BUTTON_WIDTH: f32 = 16.0;

pub const LIST_ITEM_HEIGHT: f32 = 15.0;
pub const LIST_PADDING: f32 = 2.0;
pub const MENU_ITEM_HEIGHT: f32 = 18.0;
pub const MENU_ITEM_PADDING_X: f32 = 16.0;
pub const MENU_CHECK_WIDTH: f32 = 16.0;

/// TabItem slot height (border 2 + 11px text line). Classic.Avalonia
/// TabItem: Padding 6,0,6,0, BorderThickness 2, BorderStyle TabTop.
pub const TAB_HEIGHT: f32 = 18.0;
pub const TAB_PADDING_X: f32 = 6.0;
pub const TAB_BORDER: f32 = 2.0;
/// Selected tab expands by margin -2,-2,-2,-1: 2px up/left/right into
/// the header margin and neighbours, 1px down over the page top edge.
pub const TAB_SELECTED_EXPAND: f32 = 2.0;
pub const TAB_SELECTED_EXTRA_HEIGHT: f32 = 3.0;
/// Header panel margin 2,2,2,0 around the tab strip.
pub const TAB_HEADER_MARGIN: f32 = 2.0;
/// Content page: BorderStyle Raised, BorderThickness 3, Padding 2.
pub const TAB_PAGE_BORDER: f32 = 3.0;
pub const TAB_PAGE_PADDING: f32 = 2.0;
/// Focus dotted rect margin 4,4,4,2 inside the selected tab.
pub const TAB_FOCUS_MARGIN_X: f32 = 4.0;
pub const TAB_FOCUS_MARGIN_TOP: f32 = 4.0;
pub const TAB_FOCUS_MARGIN_BOTTOM: f32 = 2.0;

pub const GROUPBOX_PADDING: f32 = 10.0;
pub const GROUPBOX_LABEL_INSET: f32 = 8.0;

pub const TOOLBAR_BUTTON_PADDING_X: f32 = 6.0;
pub const TOOLBAR_BUTTON_HEIGHT: f32 = 22.0;
pub const TOOLBAR_PADDING: f32 = 2.0;
pub const TOOLBAR_SEPARATOR_WIDTH: f32 = 6.0;

pub const STATUS_PANEL_PADDING_X: f32 = 5.0;
pub const STATUS_PANEL_HEIGHT: f32 = 18.0;
pub const STATUS_PANEL_GAP: f32 = 2.0;

pub const PROGRESS_HEIGHT: f32 = 16.0;
pub const PROGRESS_BLOCK_WIDTH: f32 = 10.0;
pub const PROGRESS_BLOCK_GAP: f32 = 2.0;

pub const FIELD_ROW_GAP: f32 = 6.0;
pub const DIALOG_PADDING: f32 = 10.0;
pub const DIALOG_BUTTON_GAP: f32 = 6.0;
