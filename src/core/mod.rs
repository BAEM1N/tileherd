//! 운영체제와 무관한 부분: 설정, 레이아웃 계산, 배치 순서, 단축키 정의

pub mod config;
pub mod engine;
pub mod hotkey;
pub mod layout;

/// 화면 좌표 사각형(물리 픽셀)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    pub fn center(&self) -> (i32, i32) {
        ((self.left + self.right) / 2, (self.top + self.bottom) / 2)
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// 창 식별자(Windows는 HWND, macOS는 CGWindowID, X11은 Window)
pub type WinId = isize;
/// 모니터 식별자
pub type MonId = isize;

#[derive(Clone, Debug)]
pub struct WindowInfo {
    pub id: WinId,
    pub title: String,
    pub class: String,
    /// 실행 파일 이름(Windows는 xxx.exe, macOS는 앱 이름, 리눅스는 프로세스 이름)
    pub exe: String,
    pub minimized: bool,
    pub monitor: MonId,
}

#[derive(Clone, Copy, Debug)]
pub struct MonitorInfo {
    pub id: MonId,
    pub area: Rect,
    pub work: Rect,
}
