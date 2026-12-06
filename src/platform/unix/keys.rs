//! tileherd 단축키 → global-hotkey

use crate::core::hotkey::Combo;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};

fn code(key: &str) -> Option<Code> {
    use Code::*;
    let c = match key {
        "A" => KeyA, "B" => KeyB, "C" => KeyC, "D" => KeyD, "E" => KeyE, "F" => KeyF, "G" => KeyG,
        "H" => KeyH, "I" => KeyI, "J" => KeyJ, "K" => KeyK, "L" => KeyL, "M" => KeyM, "N" => KeyN,
        "O" => KeyO, "P" => KeyP, "Q" => KeyQ, "R" => KeyR, "S" => KeyS, "T" => KeyT, "U" => KeyU,
        "V" => KeyV, "W" => KeyW, "X" => KeyX, "Y" => KeyY, "Z" => KeyZ,
        "0" => Digit0, "1" => Digit1, "2" => Digit2, "3" => Digit3, "4" => Digit4,
        "5" => Digit5, "6" => Digit6, "7" => Digit7, "8" => Digit8, "9" => Digit9,
        "Left" => ArrowLeft, "Right" => ArrowRight, "Up" => ArrowUp, "Down" => ArrowDown,
        "Enter" => Enter, "Space" => Space, "Tab" => Tab, "Backspace" => Backspace,
        "Delete" => Delete, "Insert" => Insert, "Home" => Home, "End" => End,
        "PageUp" => PageUp, "PageDown" => PageDown, "Escape" => Escape,
        "=" => Equal, "-" => Minus, "[" => BracketLeft, "]" => BracketRight, ";" => Semicolon,
        "'" => Quote, "," => Comma, "." => Period, "/" => Slash, "\\" => Backslash, "`" => Backquote,
        "F1" => F1, "F2" => F2, "F3" => F3, "F4" => F4, "F5" => F5, "F6" => F6,
        "F7" => F7, "F8" => F8, "F9" => F9, "F10" => F10, "F11" => F11, "F12" => F12,
        _ => return None,
    };
    Some(c)
}

pub fn hotkey(c: &Combo) -> Option<HotKey> {
    let mut m = Modifiers::empty();
    if c.ctrl {
        m |= Modifiers::CONTROL;
    }
    if c.alt {
        m |= Modifiers::ALT;
    }
    if c.shift {
        m |= Modifiers::SHIFT;
    }
    if c.win {
        m |= Modifiers::META;
    }
    Some(HotKey::new(Some(m), code(&c.key)?))
}

#[cfg(test)]
mod tests {
    use crate::core::hotkey::KEYS;

    #[test]
    fn every_key_maps() {
        for k in KEYS {
            assert!(super::code(k).is_some(), "{k}");
        }
    }
}
