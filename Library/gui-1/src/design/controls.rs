// WinUI 3's sizes for each control, from the theme resources and templates in
// https://github.com/microsoft/microsoft-ui-xaml.
//
// XAML lays a line of 14-pixel text out 19 pixels tall, not the type ramp's 20,
// which is how ButtonPadding makes a 32-pixel button.

use crate::design::tokens::Curve;
use crate::drawing::geometry::Insets;

pub const BUTTON_PADDING: Insets = Insets::new(11.0, 5.0, 11.0, 6.0);
pub const BUTTON_BORDER: f32 = 1.0;
pub const BUTTON_ICON_GAP: f32 = 8.0;
pub const BUTTON_ICON_ONLY_WIDTH: f32 = 32.0;
pub const DROP_DOWN_CHEVRON_SIZE: f32 = 8.0;
pub const DROP_DOWN_CHEVRON_GAP: f32 = 8.0;

pub const HYPERLINK_PADDING: Insets = BUTTON_PADDING;

pub const CHECK_BOX_SIZE: f32 = 20.0;
pub const CHECK_BOX_GLYPH_SIZE: f32 = 12.0;
pub const CHECK_BOX_PADDING: Insets = Insets::new(8.0, 5.0, 0.0, 0.0);

pub const RADIO_BUTTON_SIZE: f32 = 20.0;
pub const RADIO_BUTTON_GLYPH: f32 = 12.0;
pub const RADIO_BUTTON_GLYPH_POINTER_OVER: f32 = 14.0;
pub const RADIO_BUTTON_GLYPH_PRESSED: f32 = 10.0;
pub const RADIO_BUTTON_GLYPH_DISABLED: f32 = 14.0;
pub const RADIO_BUTTON_PADDING: Insets = Insets::new(8.0, 6.0, 0.0, 0.0);

pub const TOGGLE_SWITCH_WIDTH: f32 = 40.0;
pub const TOGGLE_SWITCH_HEIGHT: f32 = 20.0;
pub const TOGGLE_SWITCH_KNOB: f32 = 12.0;
pub const TOGGLE_SWITCH_KNOB_POINTER_OVER: f32 = 14.0;
pub const TOGGLE_SWITCH_KNOB_PRESSED_WIDTH: f32 = 17.0;
pub const TOGGLE_SWITCH_KNOB_PRESSED_HEIGHT: f32 = 14.0;
pub const TOGGLE_SWITCH_KNOB_PRESSED_MARGIN: f32 = 3.0;
pub const TOGGLE_SWITCH_KNOB_TRAVEL: f32 = 20.0;
pub const TOGGLE_SWITCH_CONTENT_GAP: f32 = 12.0;

pub const SLIDER_HEIGHT: f32 = 32.0;
pub const SLIDER_TRACK_HEIGHT: f32 = 4.0;
pub const SLIDER_TRACK_RADIUS: f32 = 2.0;
pub const SLIDER_THUMB_SIZE: f32 = 18.0;
pub const SLIDER_THUMB_OVERHANG: f32 = 2.0;
pub const SLIDER_THUMB_RADIUS: f32 = 10.0;
pub const SLIDER_INNER_THUMB_SIZE: f32 = 12.0;
pub const SLIDER_INNER_THUMB_SCALE: f32 = 0.86;
pub const SLIDER_INNER_THUMB_SCALE_POINTER_OVER: f32 = 1.167;
pub const SLIDER_INNER_THUMB_SCALE_PRESSED: f32 = 0.71;
pub const SLIDER_INNER_THUMB_SCALE_DISABLED: f32 = 1.167;
pub const SLIDER_HEADER_GAP: f32 = 4.0;
pub const SLIDER_TOOLTIP_PADDING: Insets = Insets::new(8.0, 3.0, 8.0, 5.0);
pub const SLIDER_TOOLTIP_FONT_SIZE: f32 = 15.0;

pub const COMBO_BOX_PADDING: Insets = Insets::new(12.0, 5.0, 0.0, 7.0);
pub const COMBO_BOX_CHEVRON_COLUMN: f32 = 38.0;
pub const COMBO_BOX_CHEVRON_SIZE: f32 = 12.0;
pub const COMBO_BOX_CHEVRON_MARGIN: f32 = 14.0;
pub const COMBO_BOX_MIN_WIDTH: f32 = 64.0;
pub const COMBO_BOX_POPUP_PADDING: Insets = Insets::new(0.0, 4.0, 0.0, 4.0);
pub const COMBO_BOX_POPUP_MIN_WIDTH: f32 = 80.0;
pub const COMBO_BOX_POPUP_MAX_ITEMS: usize = 15;
pub const COMBO_BOX_ITEM_PADDING: Insets = Insets::new(11.0, 5.0, 11.0, 7.0);
pub const COMBO_BOX_ITEM_MARGIN: Insets = Insets::new(5.0, 2.0, 5.0, 2.0);
pub const COMBO_BOX_ITEM_RADIUS: f32 = 3.0;
pub const COMBO_BOX_ITEM_HEIGHT: f32 = 32.0;

pub const SELECTION_PILL_THICKNESS: f32 = 3.0;
pub const SELECTION_PILL_LENGTH: f32 = 16.0;
pub const SELECTION_PILL_PRESSED_LENGTH: f32 = 10.0;

pub const TEXT_BOX_PADDING: Insets = Insets::new(10.0, 5.0, 6.0, 6.0);
pub const TEXT_BOX_HEADER_GAP: f32 = 8.0;
pub const TEXT_BOX_BUTTON_WIDTH: f32 = 30.0;
pub const TEXT_BOX_BUTTON_MARGIN: Insets = Insets::new(0.0, 4.0, 4.0, 4.0);
pub const TEXT_BOX_BUTTON_GLYPH: f32 = 12.0;
pub const TEXT_BOX_CARET_WIDTH: f32 = 1.0;
pub const TEXT_BOX_QUERY_BUTTON_WIDTH: f32 = 32.0;

pub const NUMBER_BOX_SPIN_COLUMN: f32 = 72.0;
pub const NUMBER_BOX_SPIN_GLYPH: f32 = 12.0;

pub const LIST_ITEM_HEIGHT: f32 = 40.0;
pub const LIST_ITEM_PADDING: Insets = Insets::new(16.0, 0.0, 12.0, 0.0);
pub const LIST_ITEM_BACKPLATE_MARGIN: Insets = Insets::new(4.0, 2.0, 4.0, 2.0);
pub const LIST_ITEM_RADIUS: f32 = 4.0;

pub const SELECTOR_BAR_PADDING: Insets = Insets::new(0.0, 4.0, 0.0, 4.0);
pub const SELECTOR_BAR_ITEM_PADDING: Insets = Insets::new(12.0, 10.0, 12.0, 7.0);
pub const SELECTOR_BAR_PILL_WIDTH: f32 = 16.0;
pub const SELECTOR_BAR_PILL_HEIGHT: f32 = 3.0;

pub const INFO_BAR_MIN_HEIGHT: f32 = 48.0;
pub const INFO_BAR_PADDING_LEFT: f32 = 16.0;
pub const INFO_BAR_ICON_SIZE: f32 = 16.0;
pub const INFO_BAR_ICON_MARGIN: Insets = Insets::new(0.0, 16.0, 14.0, 16.0);
pub const INFO_BAR_TEXT_TOP: f32 = 14.0;
pub const INFO_BAR_MESSAGE_GAP: f32 = 12.0;
pub const INFO_BAR_WRAPPED_MESSAGE_GAP: f32 = 4.0;
pub const INFO_BAR_WRAPPED_BOTTOM: f32 = 18.0;
pub const INFO_BAR_PANEL_MARGIN_RIGHT: f32 = 16.0;
pub const INFO_BAR_CLOSE_BUTTON_SIZE: f32 = 38.0;
pub const INFO_BAR_CLOSE_BUTTON_MARGIN: f32 = 5.0;

pub const INFO_BADGE_HEIGHT: f32 = 16.0;
pub const INFO_BADGE_FONT_SIZE: f32 = 11.0;
pub const INFO_BADGE_TEXT_MARGIN: Insets = Insets::new(4.0, 0.0, 4.0, 2.0);
pub const INFO_BADGE_DOT: f32 = 6.0;

// TOOLTIP_OFFSET is how far it is from the pointer, WinUI's
// DEFAULT_MOUSE_OFFSET.
pub const TOOLTIP_PADDING: Insets = Insets::new(9.0, 6.0, 9.0, 8.0);
pub const TOOLTIP_MAX_WIDTH: f32 = 320.0;
pub const TOOLTIP_OFFSET: f32 = 20.0;

pub const PROGRESS_BAR_TRACK_HEIGHT: f32 = 1.0;
pub const PROGRESS_BAR_TRACK_RADIUS: f32 = 0.5;
pub const PROGRESS_BAR_HEIGHT: f32 = 3.0;
pub const PROGRESS_BAR_RADIUS: f32 = 1.5;
pub const PROGRESS_BAR_CURVE: Curve = Curve(0.4, 0.0, 0.6, 1.0);
// The radius and the stroke are parts of the size.
pub const PROGRESS_RING_SIZE: f32 = 32.0;
pub const PROGRESS_RING_RADIUS: f32 = 0.4375;
pub const PROGRESS_RING_STROKE: f32 = 0.09375;
pub const PROGRESS_RING_CURVE: Curve = Curve(0.167, 0.167, 0.833, 0.833);

// The delays are in seconds.
pub const SCROLL_BAR_SIZE: f32 = 12.0;
pub const SCROLL_BAR_THUMB_EXPANDED: f32 = 6.0;
pub const SCROLL_BAR_THUMB_COLLAPSED: f32 = 2.0;
pub const SCROLL_BAR_THUMB_OFFSET: f32 = 2.0;
pub const SCROLL_BAR_MIN_THUMB: f32 = 30.0;
pub const SCROLL_BAR_RADIUS: f32 = 3.0;
pub const SCROLL_BAR_EXPAND_DELAY: f64 = 0.4;
pub const SCROLL_BAR_CONTRACT_DELAY: f64 = 0.5;
pub const SCROLL_VIEWER_BAR_MARGIN: f32 = 1.0;

// MENU_ITEM_PLACEHOLDER is the text's indent after an icon or a check.
pub const MENU_FLYOUT_PADDING: Insets = Insets::new(0.0, 2.0, 0.0, 2.0);
pub const MENU_FLYOUT_MIN_WIDTH: f32 = 96.0;
pub const MENU_ITEM_PADDING: Insets = Insets::new(11.0, 8.0, 11.0, 9.0);
pub const MENU_ITEM_MARGIN: Insets = Insets::new(4.0, 2.0, 4.0, 2.0);
pub const MENU_ITEM_HEIGHT: f32 = 36.0;
pub const MENU_ITEM_ICON_SIZE: f32 = 16.0;
pub const MENU_ITEM_PLACEHOLDER: f32 = 28.0;
pub const MENU_ITEM_ACCELERATOR_GAP: f32 = 24.0;
pub const MENU_ITEM_CHECK_GLYPH: f32 = 12.0;
pub const MENU_ITEM_CHEVRON_SIZE: f32 = 12.0;
pub const MENU_SEPARATOR_HEIGHT: f32 = 3.0;
pub const MENU_BAR_HEIGHT: f32 = 40.0;
pub const MENU_BAR_ITEM_MARGIN: Insets = Insets::all(4.0);
pub const MENU_BAR_ITEM_PADDING: Insets = Insets::new(10.0, 4.0, 10.0, 4.0);

pub const DIALOG_MIN_WIDTH: f32 = 320.0;
pub const DIALOG_MAX_WIDTH: f32 = 548.0;
pub const DIALOG_MIN_HEIGHT: f32 = 184.0;
pub const DIALOG_PADDING: f32 = 24.0;
pub const DIALOG_TITLE_GAP: f32 = 12.0;
pub const DIALOG_BUTTON_GAP: f32 = 8.0;

pub const EXPANDER_HEADER_PADDING_LEFT: f32 = 16.0;
pub const EXPANDER_CHEVRON_BUTTON: f32 = 32.0;
pub const EXPANDER_CHEVRON_MARGIN: Insets = Insets::new(20.0, 0.0, 8.0, 0.0);
pub const EXPANDER_CHEVRON_GLYPH: f32 = 12.0;
pub const EXPANDER_CONTENT_PADDING: f32 = 16.0;

pub const COLOR_SLIDER_HEIGHT: f32 = 12.0;
pub const COLOR_SLIDER_RADIUS: f32 = 6.0;
pub const COLOR_SLIDER_INNER_THUMB: f32 = 10.0;
pub const COLOR_SPECTRUM_RING: f32 = 16.0;
