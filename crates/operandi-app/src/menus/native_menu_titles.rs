//! #88: native menu entries show their shortcut the Mac way (Apple's
//! menu guidelines): right-aligned at a common tab stop, in the secondary
//! label colour, without brackets. The shortcut is drawn as part of the
//! entry's title rather than as an AppKit key equivalent, so remappable
//! chords stay in Operandi's focus-aware input map (app_menu.rs).
use objc2::ClassType;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAttributedStringNSStringDrawing, NSColor, NSFont, NSFontAttributeName,
    NSForegroundColorAttributeName, NSMenuItem, NSMutableParagraphStyle,
    NSParagraphStyleAttributeName, NSTextAlignment, NSTextTab,
};
use objc2_foundation::{NSArray, NSDictionary, NSMutableAttributedString, NSRange, NSString};

/// Room between the longest label and the shortcut column, in points.
const GAP: f64 = 28.;

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text` in the menu font.
fn in_menu_font(text: &str) -> Retained<NSMutableAttributedString> {
    let mut string = NSMutableAttributedString::initWithString(
        NSMutableAttributedString::alloc(),
        &NSString::from_str(text),
    );
    // SAFETY: main-thread AppKit font lookup; the attribute key is AppKit's
    // own static and the range covers the whole string.
    unsafe {
        let font = NSFont::menuFontOfSize(0.);
        let value: &AnyObject = &font;
        string.addAttribute_value_range(
            NSFontAttributeName,
            value,
            NSRange::new(0, utf16_len(text)),
        );
    }
    string
}

/// How wide `text` is in the menu font, in points.
pub(super) fn width(text: &str) -> f64 {
    // SAFETY: measuring an owned attributed string on the main thread.
    unsafe { in_menu_font(text).size().width }
}

/// Where a menu's shortcut column ends: past its widest label by `GAP`
/// plus its widest shortcut. `rows` are each entry's (label, shortcut).
pub(super) fn tab_stop<'a>(rows: impl Iterator<Item = (&'a str, &'a str)>) -> f64 {
    let (mut label, mut shortcut) = (0f64, 0f64);
    for (l, s) in rows {
        label = label.max(width(l));
        if !s.is_empty() {
            shortcut = shortcut.max(width(s));
        }
    }
    label + GAP + shortcut
}

/// Sets `native`'s title to `label`, with `shortcut` right-aligned at
/// `tab` when there is one. Greyed entries are drawn greyed by hand: an
/// attributed title keeps its colours when the item is disabled.
pub(super) fn set_title(native: &NSMenuItem, label: &str, shortcut: &str, tab: f64, enabled: bool) {
    // SAFETY: main-thread retained NSMenuItem; owned attributed string,
    // paragraph style and colours; AppKit's static attribute keys; ranges
    // are in UTF-16 units within the string.
    unsafe {
        native.setTitle(&NSString::from_str(label));
        if shortcut.is_empty() {
            native.setAttributedTitle(None);
            return;
        }
        let text = format!("{label}\t{shortcut}");
        let mut string = in_menu_font(&text);
        let all = NSRange::new(0, utf16_len(&text));
        let style = NSMutableParagraphStyle::new();
        let stop = NSTextTab::initWithTextAlignment_location_options(
            NSTextTab::alloc(),
            NSTextAlignment::Right,
            tab,
            &NSDictionary::new(),
        );
        style.setTabStops(Some(&NSArray::from_vec(vec![stop])));
        let value: &AnyObject = &style;
        string.addAttribute_value_range(NSParagraphStyleAttributeName, value, all);
        let label_range = NSRange::new(0, utf16_len(label));
        let shortcut_range = NSRange::new(utf16_len(label) + 1, utf16_len(shortcut));
        let (label_colour, shortcut_colour) = if enabled {
            (NSColor::labelColor(), NSColor::secondaryLabelColor())
        } else {
            (
                NSColor::disabledControlTextColor(),
                NSColor::tertiaryLabelColor(),
            )
        };
        let value: &AnyObject = &label_colour;
        string.addAttribute_value_range(NSForegroundColorAttributeName, value, label_range);
        let value: &AnyObject = &shortcut_colour;
        string.addAttribute_value_range(NSForegroundColorAttributeName, value, shortcut_range);
        native.setAttributedTitle(Some(&string));
    }
}
