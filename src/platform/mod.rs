//! 운영체제별 창 다루기. 모든 플랫폼이 같은 함수 이름을 내놓는다.
//!
//! | 함수 | 하는 일 |
//! |---|---|
//! | `app_windows()` | 작업 표시줄(Dock)에 뜨는 보통 창 목록(위에 있는 것부터) |
//! | `info(id)` | 창 하나의 정보 |
//! | `monitors()`, `monitor_info(id)`, `monitor_of(win)`, `monitor_at(x, y)` | 모니터 |
//! | `visual_rect(id)`, `place(id, rect)` | 보이는 테두리 기준 위치 읽기·옮기기 |
//! | `foreground()`, `cursor()` | 앞에 있는 창, 마우스 위치 |
//! | `run_daemon()` | 상주 실행(단축키, 트레이, 창 사건 감시) |
//! | `notify_daemon(msg)` | 설정 창이 상주 프로그램에 알림 |
//!
//! macOS·Linux는 상주 루프(`unix`)를 함께 쓰고 창 다루기만 따로 한다.

#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use self::macos::*;

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(all(unix, not(target_os = "macos")))]
pub use self::linux::*;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use self::unix::{daemon_running, notify_daemon, run_daemon};

#[cfg(not(any(windows, unix)))]
mod unsupported;
#[cfg(not(any(windows, unix)))]
pub use self::unsupported::*;

/// 설정 창 → 상주 프로그램 알림
#[derive(Clone, Copy, Debug)]
pub enum DaemonMsg {
    Reload,
    SuspendHotkeys,
    ResumeHotkeys,
}
