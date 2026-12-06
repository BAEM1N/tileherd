//! 아직 구현하지 않은 플랫폼(macOS, Linux). 설정 창과 CLI의 설정 기능은 쓸 수 있다.
//! 구현 계획은 docs/PLATFORMS.md

use super::DaemonMsg;
use crate::core::{MonId, MonitorInfo, Rect, WinId, WindowInfo};

pub const SUPPORTED: bool = false;

pub fn app_windows() -> Vec<WindowInfo> {
    Vec::new()
}
pub fn info(_: WinId) -> Option<WindowInfo> {
    None
}
pub fn monitors() -> Vec<MonitorInfo> {
    Vec::new()
}
pub fn monitor_info(id: MonId) -> MonitorInfo {
    MonitorInfo { id, area: Rect::default(), work: Rect::default() }
}
pub fn monitor_of(_: WinId) -> MonId {
    0
}
pub fn monitor_at(_: i32, _: i32) -> MonId {
    0
}
pub fn visual_rect(_: WinId) -> Rect {
    Rect::default()
}
pub fn place(_: WinId, _: Rect) {}
pub fn foreground() -> WinId {
    0
}
pub fn cursor() -> (i32, i32) {
    (0, 0)
}
pub fn notify_daemon(_: DaemonMsg) {}
pub fn daemon_running() -> bool {
    false
}
pub fn startup_enabled() -> bool {
    false
}
pub fn set_startup(_: bool) {}
pub fn attach_console() {}

pub fn run_daemon() {
    eprintln!(
        "이 운영체제의 창 배치는 아직 지원하지 않습니다. 설정 창(tileherd settings)은 쓸 수 있습니다.\n계획: docs/PLATFORMS.md"
    );
}
pub fn hotkey_free(_: &crate::core::hotkey::Combo) -> Option<bool> {
    None
}
