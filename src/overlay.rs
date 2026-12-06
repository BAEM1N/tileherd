//! 칸 번호를 잠깐 보여 주는 반투명 화면

use crate::win::{self, wide};
use std::cell::RefCell;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

// 똑청 디자인 시스템 강조색 #1C3C83, 다크 강조 #9DB8FF (COLORREF는 0x00BBGGRR)
const KEY: u32 = 0x00FF00FF;
const FILL: u32 = 0x00833C1C;
const LINE: u32 = 0x00FFB89D;
const TEXT: u32 = 0x00FFFFFF;
const HIDE_TIMER: usize = 7;

pub struct Label {
    pub rect: RECT,
    pub big: String,
    pub small: String,
}

thread_local! {
    static LABELS: RefCell<Vec<Label>> = const { RefCell::new(Vec::new()) };
    static ORIGIN: RefCell<(i32, i32)> = const { RefCell::new((0, 0)) };
}

pub fn create() -> HWND {
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let class = wide("winpane_overlay");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(proc_);
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide("winpane").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            inst,
            std::ptr::null(),
        );
        SetLayeredWindowAttributes(hwnd, KEY, 215, LWA_ALPHA | LWA_COLORKEY);
        hwnd
    }
}

/// 칸들을 `ms` 밀리초 동안 보여 준다.
pub fn show(hwnd: HWND, labels: Vec<Label>, ms: u32) {
    let ms_all = win::monitors();
    if ms_all.is_empty() {
        return;
    }
    let l = ms_all.iter().map(|m| m.area.left).min().unwrap();
    let t = ms_all.iter().map(|m| m.area.top).min().unwrap();
    let r = ms_all.iter().map(|m| m.area.right).max().unwrap();
    let b = ms_all.iter().map(|m| m.area.bottom).max().unwrap();
    ORIGIN.with(|o| *o.borrow_mut() = (l, t));
    LABELS.with(|v| *v.borrow_mut() = labels);
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, l, t, r - l, b - t, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        InvalidateRect(hwnd, std::ptr::null(), 1);
        UpdateWindow(hwnd);
        SetTimer(hwnd, HIDE_TIMER, ms, None);
    }
}

fn font(height: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -height, 0, 0, 0, weight, 0, 0, 0,
            DEFAULT_CHARSET as _, OUT_DEFAULT_PRECIS as _, CLIP_DEFAULT_PRECIS as _, CLEARTYPE_QUALITY as _,
            0, wide("IBM Plex Sans KR").as_ptr(),
        )
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let key = CreateSolidBrush(KEY);
    FillRect(hdc, &client, key);
    DeleteObject(key as _);

    let fill = CreateSolidBrush(FILL);
    let line = CreateSolidBrush(LINE);
    let (ox, oy) = ORIGIN.with(|o| *o.borrow());
    SetBkMode(hdc, TRANSPARENT as _);
    SetTextColor(hdc, TEXT);
    LABELS.with(|v| {
        for lab in v.borrow().iter() {
            let r = RECT {
                left: lab.rect.left - ox,
                top: lab.rect.top - oy,
                right: lab.rect.right - ox,
                bottom: lab.rect.bottom - oy,
            };
            FillRect(hdc, &r, fill);
            for i in 0..3 {
                let fr = RECT { left: r.left + i, top: r.top + i, right: r.right - i, bottom: r.bottom - i };
                FrameRect(hdc, &fr, line);
            }
            let h = (r.bottom - r.top).min(r.right - r.left);
            let big_font = font((h / 3).clamp(24, 160), 700);
            let old = SelectObject(hdc, big_font as _);
            let mut big = wide(&lab.big);
            let mut rr = r;
            DrawTextW(hdc, big.as_mut_ptr(), -1, &mut rr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            SelectObject(hdc, old);
            DeleteObject(big_font as _);
            if !lab.small.is_empty() {
                let small_font = font((h / 14).clamp(14, 28), 500);
                let old = SelectObject(hdc, small_font as _);
                let mut small = wide(&lab.small);
                let mut sr = RECT { left: r.left + 16, top: r.top + 12, right: r.right - 16, bottom: r.top + 60 };
                DrawTextW(hdc, small.as_mut_ptr(), -1, &mut sr, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
                SelectObject(hdc, old);
                DeleteObject(small_font as _);
            }
        }
    });
    DeleteObject(fill as _);
    DeleteObject(line as _);
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_TIMER if wp == HIDE_TIMER => {
            KillTimer(hwnd, HIDE_TIMER);
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
