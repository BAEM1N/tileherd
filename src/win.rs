//! Win32 창·모니터 다루기

use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[derive(Clone, Debug)]
pub struct Win {
    pub hwnd: HWND,
    pub title: String,
    pub class: String,
    pub exe: String,
    pub minimized: bool,
    pub monitor: HMONITOR,
}

#[derive(Clone, Copy)]
pub struct Monitor {
    pub handle: HMONITOR,
    pub area: RECT,
    pub work: RECT,
}

fn text_of(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

fn class_of(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 256];
        let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

fn exe_of(hwnd: HWND) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return String::new();
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut v = 0u32;
    let hr = unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as _, &mut v as *mut u32 as *mut c_void, 4)
    };
    hr == 0 && v != 0
}

/// 작업 표시줄에 뜨는 보통 창인지
fn is_app_window(hwnd: HWND) -> bool {
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return false;
        }
        if !GetWindow(hwnd, GW_OWNER).is_null() {
            return false;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW != 0 {
            return false;
        }
    }
    !is_cloaked(hwnd)
}

pub fn info(hwnd: HWND) -> Option<Win> {
    if hwnd.is_null() || !is_app_window(hwnd) {
        return None;
    }
    let title = text_of(hwnd);
    if title.is_empty() {
        return None;
    }
    Some(Win {
        hwnd,
        title,
        class: class_of(hwnd),
        exe: exe_of(hwnd),
        minimized: unsafe { IsIconic(hwnd) != 0 },
        monitor: unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) },
    })
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
    let v = &mut *(lp as *mut Vec<HWND>);
    v.push(hwnd);
    1
}

/// 위에 있는 창부터 차례로
pub fn app_windows() -> Vec<Win> {
    let mut hs: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(enum_cb), &mut hs as *mut _ as LPARAM) };
    hs.into_iter().filter_map(info).collect()
}

unsafe extern "system" fn mon_cb(h: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
    let v = &mut *(lp as *mut Vec<HMONITOR>);
    v.push(h);
    1
}

pub fn monitor_info(h: HMONITOR) -> Monitor {
    let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    unsafe { GetMonitorInfoW(h, &mut mi) };
    Monitor { handle: h, area: mi.rcMonitor, work: mi.rcWork }
}

/// 왼쪽 모니터부터
pub fn monitors() -> Vec<Monitor> {
    let mut hs: Vec<HMONITOR> = Vec::new();
    unsafe { EnumDisplayMonitors(null_mut(), std::ptr::null(), Some(mon_cb), &mut hs as *mut _ as LPARAM) };
    let mut ms: Vec<Monitor> = hs.into_iter().map(monitor_info).collect();
    ms.sort_by_key(|m| (m.area.left, m.area.top));
    ms
}

pub fn monitor_at_cursor() -> HMONITOR {
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
        MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST)
    }
}

pub fn cursor() -> POINT {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    p
}

pub fn foreground() -> HWND {
    unsafe { GetForegroundWindow() }
}

pub fn window_rect(hwnd: HWND) -> RECT {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(hwnd, &mut r) };
    r
}

/// 눈에 보이는 테두리 기준 사각형(그림자 제외)
pub fn visual_rect(hwnd: HWND) -> RECT {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as _,
            &mut r as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        )
    };
    if hr != 0 {
        return window_rect(hwnd);
    }
    r
}

/// 창의 보이는 테두리가 `target`에 맞도록 옮긴다. 최대화·최소화는 풀린다.
pub fn place(hwnd: HWND, target: RECT) {
    unsafe {
        if IsZoomed(hwnd) != 0 || IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        // 모니터 DPI가 바뀌면 첫 이동 뒤 테두리 두께가 달라질 수 있어 두 번 맞춘다.
        for _ in 0..2 {
            let wr = window_rect(hwnd);
            let fr = visual_rect(hwnd);
            let (l, t) = (fr.left - wr.left, fr.top - wr.top);
            let (r, b) = (wr.right - fr.right, wr.bottom - fr.bottom);
            SetWindowPos(
                hwnd,
                null_mut(),
                target.left - l,
                target.top - t,
                (target.right - target.left) + l + r,
                (target.bottom - target.top) + t + b,
                flags,
            );
        }
    }
}

pub fn center(r: &RECT) -> (i32, i32) {
    ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
}

pub fn contains(r: &RECT, p: POINT) -> bool {
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}
