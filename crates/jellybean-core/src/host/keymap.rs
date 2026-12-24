//! QEMU's keymaps (`share/qemu/keymaps/<layout>`): which key, with which modifiers, types each
//! X11 keysym on a keyboard layout. The console uses them to type characters on the guest's
//! layout: QEMU's own keysym lookup picks the key but never adds the Shift or AltGr the
//! character needs, so the console presses those itself.

use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;

use super::keysym_names::{KEYSYM_NAMES, XT_CODES};
use crate::config::KEYBOARD_LAYOUTS;
use crate::{Error, Result};

/// One way to type a keysym: a key and the modifiers held with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct KeymapEntry {
    pub keysym: u32,
    /// The Unicode character the keysym stands for, if any.
    pub char: Option<u32>,
    /// The key, as a browser key code (`KeyboardEvent.code`, e.g. `KeyQ`).
    pub code: String,
    pub shift: bool,
    pub altgr: bool,
}

/// The keysym and Unicode character of an X11 keysym name as QEMU's keymaps spell it: a name
/// from keysymdef.h, `U20AC` (Unicode) or `0x1000020ac`.
fn keysym_value(name: &str) -> Option<(u32, Option<u32>)> {
    let unicode = |keysym: u32| (keysym, Some(keysym & 0xff_ffff));
    if let Some(hex) = name.strip_prefix("0x") {
        let keysym = u32::from_str_radix(hex, 16).ok()?;
        return Some(if keysym & 0xff00_0000 == 0x0100_0000 {
            unicode(keysym)
        } else {
            (keysym, None)
        });
    }
    if let Some(hex) = name.strip_prefix('U').filter(|h| h.len() >= 4) {
        if let Ok(u) = u32::from_str_radix(hex, 16) {
            return Some(unicode(0x0100_0000 | u));
        }
    }
    let i = KEYSYM_NAMES.binary_search_by(|(n, ..)| n.cmp(&name)).ok()?;
    let (_, keysym, char) = KEYSYM_NAMES[i];
    Some((keysym, (char != 0).then_some(char)))
}

/// The browser key code of QEMU's keymap number: numbers with the high bit set are the XT
/// scancodes with the `0xe0` prefix.
fn key_code(number: u32) -> Option<&'static str> {
    let scancode = match number {
        0x01..=0x7f => number,
        0x80..=0xff => 0xe000 | (number & 0x7f),
        _ => return None,
    };
    let i = XT_CODES.binary_search_by(|(s, _)| s.cmp(&scancode)).ok()?;
    Some(XT_CODES[i].1)
}

/// Parses a keymap file. `include` reads an included keymap by name (older keymaps use it).
/// Entries needing Ctrl or Num Lock, and keysyms with no known value, are left out.
pub fn parse_keymap(text: &str, include: &dyn Fn(&str) -> Option<String>) -> Vec<KeymapEntry> {
    let mut out = Vec::new();
    parse_into(text, include, &mut out, 0);
    out
}

fn parse_into(
    text: &str,
    include: &dyn Fn(&str) -> Option<String>,
    out: &mut Vec<KeymapEntry>,
    depth: u8,
) {
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else { continue };
        if name.starts_with('#') || name == "map" {
            continue;
        }
        if name == "include" {
            if let (Some(file), true) = (words.next(), depth < 4) {
                if let Some(t) = include(file) {
                    parse_into(&t, include, out, depth + 1);
                }
            }
            continue;
        }
        let Some(number) = words
            .next()
            .and_then(|n| u32::from_str_radix(n.trim_start_matches("0x"), 16).ok())
        else {
            continue;
        };
        let mods: Vec<&str> = words.collect();
        let has = |m: &str| mods.contains(&m);
        if has("ctrl") || has("numlock") || has("inhibit") {
            continue;
        }
        let (Some((keysym, char)), Some(code)) = (keysym_value(name), key_code(number)) else {
            continue;
        };
        let entry = KeymapEntry {
            keysym,
            char,
            code: code.to_string(),
            shift: has("shift"),
            altgr: has("altgr"),
        };
        if has("addupper") {
            if let Some((keysym, char)) = keysym_value(&name.to_uppercase()) {
                let upper = KeymapEntry {
                    keysym,
                    char,
                    shift: true,
                    ..entry.clone()
                };
                out.push(entry);
                out.push(upper);
                continue;
            }
        }
        out.push(entry);
    }
}

/// Reads the keymap for `layout` (one of [`KEYBOARD_LAYOUTS`]) from the first of `share_dirs`
/// that has it.
pub fn load_keymap(share_dirs: &[PathBuf], layout: &str) -> Result<Vec<KeymapEntry>> {
    if !KEYBOARD_LAYOUTS.iter().any(|(name, _)| *name == layout) {
        return Err(Error::InvalidConfig(format!(
            "Unknown keyboard layout “{layout}”."
        )));
    }
    let dir = share_dirs
        .iter()
        .map(|d| d.join("keymaps"))
        .find(|d| d.join(layout).is_file())
        .ok_or_else(|| {
            Error::NotFound(format!(
                "QEMU's keymap for “{layout}” is missing (share/qemu/keymaps)."
            ))
        })?;
    let read = |name: &str| read_in(&dir, name);
    let text = read(layout)
        .ok_or_else(|| Error::NotFound(format!("QEMU's keymap for “{layout}” can't be read.")))?;
    Ok(parse_keymap(&text, &read))
}

/// Reads keymap `name` in `dir`; names with a path in them are refused.
fn read_in(dir: &Path, name: &str) -> Option<String> {
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return None;
    }
    std::fs::read_to_string(dir.join(name)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn names_are_sorted_for_binary_search() {
        assert!(KEYSYM_NAMES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(XT_CODES.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(keysym_value("at"), Some((0x40, Some(0x40))));
        assert_eq!(keysym_value("lstroke"), Some((0x1b3, Some(0x142))));
        assert_eq!(keysym_value("Shift_L"), Some((0xffe1, None)));
        assert_eq!(keysym_value("U20AC"), Some((0x10020ac, Some(0x20ac))));
        assert_eq!(keysym_value("0x0100002b"), Some((0x100002b, Some(0x2b))));
        assert_eq!(keysym_value("NoSuchKey"), None);
        assert_eq!(key_code(0x10), Some("KeyQ"));
        assert_eq!(key_code(0xb8), Some("AltRight"));
        assert_eq!(key_code(0x100), None);
    }

    #[test]
    fn parses_keys_modifiers_and_extended_scancodes() {
        let text = "# comment\nmap 0x407\nq 0x10\nQ 0x10 shift\nat 0x10 altgr\n\
                    Alt_R 0xb8\nKP_1 0x4f numlock\nx 0x2d ctrl\nSunFront 0x65\n";
        let map = parse_keymap(text, &none);
        let e = |keysym, char, code: &str, shift, altgr| KeymapEntry {
            keysym,
            char,
            code: code.into(),
            shift,
            altgr,
        };
        assert_eq!(
            map,
            vec![
                e(0x71, Some(0x71), "KeyQ", false, false),
                e(0x51, Some(0x51), "KeyQ", true, false),
                e(0x40, Some(0x40), "KeyQ", false, true),
                e(0xffea, None, "AltRight", false, false),
            ]
        );
    }

    #[test]
    fn addupper_adds_the_shifted_capital_and_include_is_followed() {
        let common = "Return 0x1c\n".to_string();
        let map = parse_keymap("include common\na 0x1e addupper\n", &|n: &str| {
            (n == "common").then(|| common.clone())
        });
        let keysyms: Vec<(u32, bool)> = map.iter().map(|e| (e.keysym, e.shift)).collect();
        assert_eq!(keysyms, vec![(0xff0d, false), (0x61, false), (0x41, true)]);
    }

    #[test]
    fn refuses_unknown_layouts_and_paths() {
        assert!(load_keymap(&[], "../../etc/passwd").is_err());
        assert!(load_keymap(&[], "de").is_err(), "no share dir");
        assert_eq!(read_in(Path::new("/"), "../x"), None);
    }

    #[test]
    fn reads_a_layout_from_a_share_dir() {
        let share = tempfile::tempdir().unwrap();
        std::fs::create_dir(share.path().join("keymaps")).unwrap();
        std::fs::write(share.path().join("keymaps/de"), "at 0x10 altgr\n").unwrap();
        let map = load_keymap(&[PathBuf::from("/nonexistent"), share.path().into()], "de").unwrap();
        assert_eq!(map.len(), 1);
        assert!(map[0].altgr);
    }

    /// QEMU's own keymaps, when Homebrew's QEMU is installed: every layout parses, and the
    /// German one types `@` with AltGr+Q.
    #[test]
    fn real_keymaps_parse() {
        let share = PathBuf::from("/opt/homebrew/share/qemu");
        if !share.join("keymaps/de").is_file() {
            return;
        }
        for (layout, _) in KEYBOARD_LAYOUTS {
            let map = load_keymap(std::slice::from_ref(&share), layout).unwrap();
            assert!(
                map.iter().any(|e| e.keysym == 0xff0d),
                "{layout} has no Return"
            );
        }
        let de = load_keymap(&[share], "de").unwrap();
        let at = de.iter().find(|e| e.keysym == 0x40).unwrap();
        assert_eq!(
            (at.code.as_str(), at.shift, at.altgr),
            ("KeyQ", false, true)
        );
        let pl = load_keymap(&[PathBuf::from("/opt/homebrew/share/qemu")], "pl").unwrap();
        assert!(
            pl.iter().any(|e| e.char == Some(0x142) && e.altgr),
            "ł is AltGr+L"
        );
    }
}
