//! #88: how a menu entry shows its shortcut. On a Mac, the way Apple's
//! menu guidelines write it (⌃⌥⇧⌘ then the key, no "+", no brackets);
//! elsewhere the input map's own text ("Ctrl+Shift+S"). Menu titles carry
//! it after a tab ("Undo\t⌘Z"): the native menu right-aligns it in the
//! secondary label colour, the in-window menu as a button's shortcut text
//! (UIC-22: a shortcut sits at the entry's right end).
use crate::input;

/// The separator between an entry's label and its shortcut in a title.
pub(crate) const SEPARATOR: char = '\t';

/// `title`'s label and shortcut ("" when it has none).
pub(crate) fn split(title: &str) -> (&str, &str) {
    title.split_once(SEPARATOR).unwrap_or((title, ""))
}

/// The shortcut text for input-map binding `binding` on this platform,
/// or "" for an empty binding.
pub(crate) fn chord_text(binding: &str) -> String {
    chord_text_on(binding, cfg!(target_os = "macos"))
}

/// `chord_text` for a Mac (`mac`) or another system.
pub(crate) fn chord_text_on(binding: &str, mac: bool) -> String {
    let binding = binding.trim();
    if binding.is_empty() {
        return String::new();
    }
    if !mac {
        return input::display_chord(binding);
    }
    let mut parts: Vec<&str> = binding.split('+').collect();
    // "Shift++" style bindings name the plus key itself.
    let key = if binding.ends_with("++") {
        parts.truncate(parts.len().saturating_sub(2));
        "+"
    } else {
        parts.pop().unwrap_or_default()
    };
    let has = |names: &[&str]| {
        parts
            .iter()
            .any(|p| names.iter().any(|n| p.eq_ignore_ascii_case(n)))
    };
    // Apple's order: Control, Option, Shift, Command.
    let mut out = String::new();
    if has(&["Ctrl", "Control"]) {
        out.push('⌃');
    }
    if has(&["Alt", "Option", "Opt"]) {
        out.push('⌥');
    }
    if has(&["Shift"]) {
        out.push('⇧');
    }
    if has(&["Cmd", "Command"]) {
        out.push('⌘');
    }
    out.push_str(&mac_key(key));
    out
}

/// A key's name as a Mac menu writes it.
fn mac_key(key: &str) -> String {
    let named = match key.to_ascii_lowercase().as_str() {
        "tab" => "⇥",
        "enter" | "return" => "↩",
        "escape" | "esc" => "⎋",
        "backspace" => "⌫",
        "delete" => "⌦",
        "space" => "Space",
        "arrowup" | "up" => "↑",
        "arrowdown" | "down" => "↓",
        "arrowleft" | "left" => "←",
        "arrowright" | "right" => "→",
        "home" => "↖",
        "end" => "↘",
        "pageup" => "⇞",
        "pagedown" => "⇟",
        _ => "",
    };
    if !named.is_empty() {
        return named.to_owned();
    }
    if let Some(rest) = key.strip_prefix("Numpad") {
        return format!("Keypad {rest}");
    }
    if key.chars().count() == 1 {
        return key.to_uppercase();
    }
    key.to_owned()
}

/// A native key equivalent's text (`keyEquivalent` "s", "S" for
/// Shift+Cmd+S) as a shortcut, for the in-window menus, where AppKit
/// doesn't draw it.
pub(crate) fn key_equivalent_text(key: &str) -> String {
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return String::new();
    };
    let shift = c.is_uppercase();
    let binding = format!(
        "{}Cmd+{}",
        if shift { "Shift+" } else { "" },
        c.to_ascii_uppercase()
    );
    chord_text(&binding)
}

impl crate::Operandi {
    /// What a menu title adds for input-map action `name`: the separator
    /// and its shortcut text, or "" when it has no binding.
    pub(crate) fn menu_shortcut(&self, name: &str) -> String {
        match self.bindings.get(name).map(|b| chord_text(b)) {
            Some(text) if !text.is_empty() => format!("{SEPARATOR}{text}"),
            _ => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_shortcuts_read_as_apple_writes_them() {
        let mac = |b: &str| chord_text_on(b, true);
        assert_eq!(mac("Cmd+Z"), "⌘Z");
        assert_eq!(mac("Shift+Cmd+Z"), "⇧⌘Z");
        assert_eq!(mac("Cmd+Shift+S"), "⇧⌘S");
        assert_eq!(mac("Alt+Shift+E"), "⌥⇧E");
        assert_eq!(mac("Ctrl+E"), "⌃E");
        assert_eq!(mac("Cmd+,"), "⌘,");
        assert_eq!(mac("W"), "W");
        assert_eq!(mac("Shift+Tab"), "⇧⇥");
        assert_eq!(mac("F6"), "F6");
        assert_eq!(mac("Numpad1"), "Keypad 1");
        assert_eq!(mac("Alt+Shift+Space"), "⌥⇧Space");
        assert_eq!(mac(""), "");
    }

    #[test]
    fn titles_split_at_the_tab() {
        assert_eq!(split("Undo\t⌘Z"), ("Undo", "⌘Z"));
        assert_eq!(split("Save"), ("Save", ""));
    }

    #[test]
    fn other_systems_keep_the_input_maps_text_without_brackets() {
        let text = chord_text_on("Shift+Cmd+Z", false);
        assert!(!text.contains('[') && !text.contains(']'), "{text}");
        assert!(text.contains('Z'));
    }
}
