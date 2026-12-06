//! Windows: Win32 창·모니터 다루기

mod daemon;
pub mod font;
mod hotkeys;
mod overlay;

pub use daemon::run_daemon;

use super::DaemonMsg;
use crate::core::{MonId, MonitorInfo, Rect, WinId, WindowInfo};
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const SUPPORTED: bool = true;

/// 상주 프로그램 메시지 창의 클래스 이름
pub(crate) const MSG_CLASS: &str = "tileherd_msg";
pub(crate) const WM_RELOAD: u32 = WM_APP + 3;
pub(crate) const WM_SUSPEND: u32 = WM_APP + 4;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn hwnd(id: WinId) -> HWND {
    id as HWND
}

fn rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right, r.bottom)
}

fn text_of(h: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(h);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

fn class_of(h: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 256];
        let n = GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

fn exe_of(h: HWND) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == 0 {
            return String::new();
        }
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(p);
        if ok == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }
}

fn is_cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    let hr = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED as _, &mut v as *mut u32 as *mut c_void, 4) };
    hr == 0 && v != 0
}

/// 작업 표시줄에 뜨는 보통 창인지
fn is_app_window(h: HWND) -> bool {
    unsafe {
        if IsWindowVisible(h) == 0 || !GetWindow(h, GW_OWNER).is_null() {
            return false;
        }
        if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0 {
            return false;
        }
    }
    !is_cloaked(h)
}

pub fn info(id: WinId) -> Option<WindowInfo> {
    let h = hwnd(id);
    if h.is_null() || !is_app_window(h) {
        return None;
    }
    let title = text_of(h);
    if title.is_empty() {
        return None;
    }
    Some(WindowInfo {
        id,
        title,
        class: class_of(h),
        exe: exe_of(h),
        minimized: unsafe { IsIconic(h) != 0 },
        monitor: unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) } as MonId,
    })
}

unsafe extern "system" fn enum_cb(h: HWND, lp: LPARAM) -> BOOL {
    (*(lp as *mut Vec<WinId>)).push(h as WinId);
    1
}

/// 위에 있는 창부터 차례로
pub fn app_windows() -> Vec<WindowInfo> {
    let mut hs: Vec<WinId> = Vec::new();
    unsafe { EnumWindows(Some(enum_cb), &mut hs as *mut _ as LPARAM) };
    hs.into_iter().filter_map(info).collect()
}

unsafe extern "system" fn mon_cb(h: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
    (*(lp as *mut Vec<MonId>)).push(h as MonId);
    1
}

pub fn monitor_info(id: MonId) -> MonitorInfo {
    let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    unsafe { GetMonitorInfoW(id as HMONITOR, &mut mi) };
    MonitorInfo { id, area: rect(mi.rcMonitor), work: rect(mi.rcWork) }
}

/// 왼쪽 모니터부터
pub fn monitors() -> Vec<MonitorInfo> {
    let mut hs: Vec<MonId> = Vec::new();
    unsafe { EnumDisplayMonitors(null_mut(), std::ptr::null(), Some(mon_cb), &mut hs as *mut _ as LPARAM) };
    let mut ms: Vec<MonitorInfo> = hs.into_iter().map(monitor_info).collect();
    ms.sort_by_key(|m| (m.area.left, m.area.top));
    ms
}

pub fn monitor_of(id: WinId) -> MonId {
    unsafe { MonitorFromWindow(hwnd(id), MONITOR_DEFAULTTONEAREST) as MonId }
}

pub fn monitor_at(x: i32, y: i32) -> MonId {
    unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) as MonId }
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

pub fn foreground() -> WinId {
    unsafe { GetForegroundWindow() as WinId }
}

fn window_rect(h: HWND) -> RECT {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(h, &mut r) };
    r
}

fn frame_rect(h: HWND) -> RECT {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let hr = unsafe {
        DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS as _,
            &mut r as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        )
    };
    if hr != 0 {
        window_rect(h)
    } else {
        r
    }
}

/// 눈에 보이는 테두리 기준 사각형(그림자 제외)
pub fn visual_rect(id: WinId) -> Rect {
    rect(frame_rect(hwnd(id)))
}

/// 창의 보이는 테두리가 `target`에 맞도록 옮긴다. 최대화·최소화는 풀린다.
pub fn place(id: WinId, target: Rect) {
    let h = hwnd(id);
    unsafe {
        if IsZoomed(h) != 0 || IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        // 모니터 DPI가 바뀌면 첫 이동 뒤 테두리 두께가 달라질 수 있어 두 번 맞춘다.
        for _ in 0..2 {
            let wr = window_rect(h);
            let fr = frame_rect(h);
            let (l, t) = (fr.left - wr.left, fr.top - wr.top);
            let (r, b) = (wr.right - fr.right, wr.bottom - fr.bottom);
            SetWindowPos(
                h,
                null_mut(),
                target.left - l,
                target.top - t,
                target.width() + l + r,
                target.height() + t + b,
                flags,
            );
        }
    }
}

pub fn daemon_running() -> bool {
    unsafe { !FindWindowW(wide(MSG_CLASS).as_ptr(), std::ptr::null()).is_null() }
}

pub fn notify_daemon(msg: DaemonMsg) {
    unsafe {
        let h = FindWindowW(wide(MSG_CLASS).as_ptr(), std::ptr::null());
        if h.is_null() {
            return;
        }
        match msg {
            DaemonMsg::Reload => PostMessageW(h, WM_RELOAD, 0, 0),
            DaemonMsg::SuspendHotkeys => PostMessageW(h, WM_SUSPEND, 1, 0),
            DaemonMsg::ResumeHotkeys => PostMessageW(h, WM_SUSPEND, 0, 0),
        };
    }
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

fn reg(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg.exe")
        .args(args)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn startup_enabled() -> bool {
    reg(&["query", RUN_KEY, "/v", "tileherd"])
}

pub fn set_startup(on: bool) {
    if !on {
        reg(&["delete", RUN_KEY, "/v", "tileherd", "/f"]);
    } else if let Ok(exe) = std::env::current_exe() {
        let val = format!("\"{}\"", exe.display());
        reg(&["add", RUN_KEY, "/v", "tileherd", "/t", "REG_SZ", "/d", &val, "/f"]);
    }
}

/// GUI 실행 파일이라 콘솔이 없다. 터미널에서 실행했으면 그 콘솔에 붙는다.
pub fn attach_console() {
    use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
        // 좌표를 물리 픽셀로 다룬다.
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// 이 조합을 지금 등록할 수 있는지(다른 프로그램·Windows가 쓰고 있으면 false).
/// 상주 프로그램이 자기 단축키를 잡고 있으면 그것도 '사용 중'으로 나오므로 부르기 전에 잠시 풀어 둔다.
pub fn hotkey_free(c: &crate::core::hotkey::Combo) -> Option<bool> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
    let vk = hotkeys::vk(&c.key)?;
    const ID: i32 = 0xBF00;
    unsafe {
        if RegisterHotKey(null_mut(), ID, hotkeys::mods(c), vk as u32) != 0 {
            UnregisterHotKey(null_mut(), ID);
            Some(true)
        } else {
            Some(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::core::hotkey::Combo;

    /// 실제 데스크톱이 필요해 CI에서는 건너뛴다: cargo test -- --ignored
    #[test]
    #[ignore]
    fn detects_reserved_and_free_keys() {
        assert_eq!(super::hotkey_free(&Combo::parse("win+l").unwrap()), Some(false));
        assert_eq!(super::hotkey_free(&Combo::parse("ctrl+alt+shift+f11").unwrap()), Some(true));
    }
}
