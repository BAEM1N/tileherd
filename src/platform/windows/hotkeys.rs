//! 단축키 조합 → Win32 RegisterHotKey 인자

use crate::core::hotkey::Combo;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub fn vk(key: &str) -> Option<u16> {
    let k = key.as_bytes();
    if k.len() == 1 && (k[0].is_ascii_uppercase() || k[0].is_ascii_digit()) {
        return Some(k[0] as u16);
    }
    if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
        if (1..=24).contains(&n) {
            return Some(VK_F1 + n - 1);
        }
    }
    Some(match key {
        "Left" => VK_LEFT,
        "Right" => VK_RIGHT,
        "Up" => VK_UP,
        "Down" => VK_DOWN,
        "Enter" => VK_RETURN,
        "Space" => VK_SPACE,
        "Tab" => VK_TAB,
        "Backspace" => VK_BACK,
        "Delete" => VK_DELETE,
        "Insert" => VK_INSERT,
        "Home" => VK_HOME,
        "End" => VK_END,
        "PageUp" => VK_PRIOR,
        "PageDown" => VK_NEXT,
        "Escape" => VK_ESCAPE,
        "=" => VK_OEM_PLUS,
        "-" => VK_OEM_MINUS,
        "[" => VK_OEM_4,
        "]" => VK_OEM_6,
        ";" => VK_OEM_1,
        "'" => VK_OEM_7,
        "," => VK_OEM_COMMA,
        "." => VK_OEM_PERIOD,
        "/" => VK_OEM_2,
        "\\" => VK_OEM_5,
        "`" => VK_OEM_3,
        _ => return None,
    })
}

pub fn mods(c: &Combo) -> HOT_KEY_MODIFIERS {
    let mut m = MOD_NOREPEAT;
    if c.ctrl {
        m |= MOD_CONTROL;
    }
    if c.alt {
        m |= MOD_ALT;
    }
    if c.shift {
        m |= MOD_SHIFT;
    }
    if c.win {
        m |= MOD_WIN;
    }
    m
}
