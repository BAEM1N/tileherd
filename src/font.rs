//! Windows Terminal 창마다 칸 폭에 맞춰 글꼴 크기를 바꾼다.
//! 터미널 기본 단축키(Ctrl+0 초기화, Ctrl+= 키우기, Ctrl+- 줄이기)를 그 창에 보낸다.

use crate::config::TermFont;
use std::collections::HashMap;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// 터미널 settings.json의 profiles.defaults.font.size
pub fn terminal_base_size() -> Option<i32> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let pkgs = std::path::Path::new(&local).join("Packages");
    for e in std::fs::read_dir(pkgs).ok()?.flatten() {
        if !e.file_name().to_string_lossy().starts_with("Microsoft.WindowsTerminal") {
            continue;
        }
        let text = std::fs::read_to_string(e.path().join("LocalState").join("settings.json")).ok()?;
        let rest = &text[text.find("\"defaults\"")?..];
        let rest = &rest[rest.find("\"size\"")? + 6..];
        let num: String = rest
            .trim_start_matches(|c: char| c == ':' || c.is_whitespace())
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        return num.parse::<f64>().ok().map(|v| v.round() as i32);
    }
    None
}

/// 칸 폭 `width`(px)에 `columns`글자가 들어가는 글꼴 크기(pt)
pub fn target_size(f: &TermFont, hwnd: HWND, width: i32) -> i32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as f64;
    // 고정폭 글꼴 한 글자 폭 ≈ 0.6em, 안쪽 여백·스크롤바 ≈ 32px(96dpi 기준)
    let usable = width as f64 - 32.0 * dpi / 96.0;
    let pt = usable * 72.0 / (dpi * 0.6 * f.columns.max(20) as f64);
    (pt.floor() as i32).clamp(f.min, f.max)
}

pub struct FontState {
    /// 창별로 마지막에 맞춘 크기
    applied: HashMap<isize, i32>,
    /// 다음에 맞출 크기
    pending: Vec<(HWND, i32)>,
}

impl FontState {
    pub fn new() -> Self {
        FontState { applied: HashMap::new(), pending: Vec::new() }
    }

    /// 정렬 결과를 받아 바꿀 창을 모아 둔다. 바꿀 것이 있으면 true.
    pub fn plan(&mut self, f: &TermFont, offset: i32, placed: &[(HWND, String, RECT)]) -> bool {
        let alive: Vec<isize> = placed.iter().map(|p| p.0 as isize).collect();
        self.applied.retain(|k, _| alive.contains(k));
        self.pending.clear();
        if !f.enabled {
            return false;
        }
        for (h, exe, r) in placed {
            if !exe.eq_ignore_ascii_case(&f.exe) {
                continue;
            }
            let want = (target_size(f, *h, r.right - r.left) + offset).clamp(6, 40);
            let have = self.applied.get(&(*h as isize)).copied();
            if have != Some(want) {
                self.pending.push((*h, want));
            }
        }
        !self.pending.is_empty()
    }

    /// 수식키를 누르고 있으면 false(나중에 다시)
    pub fn ready() -> bool {
        [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .iter()
            .all(|vk| unsafe { GetAsyncKeyState(*vk as i32) } as u16 & 0x8000 == 0)
    }

    pub fn apply(&mut self, base: i32) {
        if self.pending.is_empty() {
            return;
        }
        let back = unsafe { GetForegroundWindow() };
        for (h, want) in std::mem::take(&mut self.pending) {
            if !focus(h) {
                continue;
            }
            let k = h as isize;
            let from = match self.applied.get(&k) {
                Some(v) => *v,
                None => {
                    chord(VK_0);
                    base
                }
            };
            let d = want - from;
            let vk = if d > 0 { VK_OEM_PLUS } else { VK_OEM_MINUS };
            for _ in 0..d.abs() {
                chord(vk);
            }
            self.applied.insert(k, want);
        }
        if !back.is_null() {
            focus(back);
        }
    }
}

fn focus(h: HWND) -> bool {
    unsafe {
        if GetForegroundWindow() == h {
            return true;
        }
        let fg = GetForegroundWindow();
        let ft = GetWindowThreadProcessId(fg, null_mut());
        let me = GetCurrentThreadId();
        let attached = ft != 0 && ft != me && AttachThreadInput(me, ft, 1) != 0;
        SetForegroundWindow(h);
        if attached {
            AttachThreadInput(me, ft, 0);
        }
        for _ in 0..10 {
            if GetForegroundWindow() == h {
                std::thread::sleep(std::time::Duration::from_millis(30));
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        false
    }
}

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 },
        },
    }
}

/// Ctrl + vk
fn chord(vk: VIRTUAL_KEY) {
    let seq = [key(VK_CONTROL, false), key(vk, false), key(vk, true), key(VK_CONTROL, true)];
    unsafe { SendInput(seq.len() as u32, seq.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    std::thread::sleep(std::time::Duration::from_millis(20));
}

fn offset_path() -> std::path::PathBuf {
    crate::config::dir().join("font_offset.txt")
}

/// 단축키로 조정한 일괄 증감값(pt)
pub fn load_offset() -> i32 {
    std::fs::read_to_string(offset_path()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

pub fn save_offset(v: i32) {
    let _ = std::fs::write(offset_path(), v.to_string());
}
