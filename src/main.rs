#![windows_subsystem = "windows"]
//! winpane: 코딩 에이전트 터미널과 AI 데스크톱 앱 창을 자체 분할 레이아웃으로 배치한다.

mod config;
mod font;
mod layout;
mod overlay;
mod win;

use config::Config;
use std::cell::RefCell;
use std::collections::HashSet;
use std::io::Write as _;
use std::ptr::null_mut;
use win::{wide, Win};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::HMONITOR;
use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
const WM_DRAGGED: u32 = WM_APP + 2;
const TIMER_CHANGED: usize = 1;
const TIMER_FONT: usize = 2;

#[derive(Clone, Copy, Debug)]
enum Action {
    Arrange,
    NextLayout,
    PrevLayout,
    ToZone(usize),
    SwapNext,
    SwapPrev,
    SwapMaster,
    NextMonitor,
    Release,
    ShowZones,
    FontUp,
    FontDown,
    FontReset,
    ToggleAuto,
    Reload,
    OpenConfig,
    ToggleStartup,
    Quit,
}

struct App {
    cfg: Config,
    layout: usize,
    /// 배치 순서(=칸 순서). HWND를 정수로 담는다.
    order: Vec<isize>,
    /// 단축키로 직접 끌어들인 창
    adopted: HashSet<isize>,
    /// 관리에서 뺀 창
    released: HashSet<isize>,
    auto: bool,
    last_sig: Vec<(isize, isize)>,
    overlay: HWND,
    msg_hwnd: HWND,
    fonts: font::FontState,
    font_base: i32,
    font_offset: i32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static MSG_HWND: RefCell<HWND> = const { RefCell::new(null_mut()) };
}

fn log(msg: &str) {
    eprintln!("{msg}");
    let p = config::dir().join("winpane.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{msg}");
    }
}

fn key(h: HWND) -> isize {
    h as isize
}

impl App {
    fn new(cfg: Config) -> App {
        let layout = cfg.layouts.iter().position(|l| l.name == cfg.default_layout).unwrap_or(0);
        let auto = cfg.auto_arrange;
        let font_base = cfg.terminal_font.base.or_else(font::terminal_base_size).unwrap_or(12);
        App {
            cfg,
            layout,
            order: Vec::new(),
            adopted: HashSet::new(),
            released: HashSet::new(),
            auto,
            last_sig: Vec::new(),
            overlay: null_mut(),
            msg_hwnd: null_mut(),
            fonts: font::FontState::new(),
            font_base,
            font_offset: font::load_offset(),
        }
    }

    fn pin_of(&self, w: &Win) -> Option<usize> {
        self.cfg
            .apps
            .iter()
            .find(|r| r.matches(&w.exe, &w.title, &w.class))
            .and_then(|r| r.zone)
            .and_then(|z| z.checked_sub(1))
    }

    fn is_managed(&self, w: &Win) -> bool {
        let k = key(w.hwnd);
        if self.released.contains(&k) {
            return false;
        }
        if w.minimized && !self.cfg.include_minimized {
            return false;
        }
        self.adopted.contains(&k) || self.cfg.apps.iter().any(|r| r.matches(&w.exe, &w.title, &w.class))
    }

    /// 관리 대상 창을 배치 순서대로. 처음 보는 창은 화면 위치 순으로 뒤에 붙인다.
    fn managed(&mut self) -> Vec<Win> {
        let wins: Vec<Win> = win::app_windows().into_iter().filter(|w| self.is_managed(w)).collect();
        let alive: HashSet<isize> = wins.iter().map(|w| key(w.hwnd)).collect();
        self.order.retain(|k| alive.contains(k));
        self.adopted.retain(|k| alive.contains(k));
        let known: HashSet<isize> = self.order.iter().copied().collect();
        let mut fresh: Vec<&Win> = wins.iter().filter(|w| !known.contains(&key(w.hwnd))).collect();
        fresh.sort_by_key(|w| {
            let (x, y) = win::center(&win::visual_rect(w.hwnd));
            (y / 200, x)
        });
        self.order.extend(fresh.iter().map(|w| key(w.hwnd)));
        let mut out = wins;
        out.sort_by_key(|w| self.order.iter().position(|k| *k == key(w.hwnd)).unwrap_or(usize::MAX));
        out
    }

    fn layout(&self) -> &config::Layout {
        &self.cfg.layouts[self.layout.min(self.cfg.layouts.len() - 1)]
    }

    fn zones_for(&self, mon: HMONITOR, n: usize) -> Vec<RECT> {
        let m = win::monitor_info(mon);
        layout::zones(self.layout(), m.work, n, self.cfg.gap)
    }

    fn signature(wins: &[Win]) -> Vec<(isize, isize)> {
        let mut s: Vec<(isize, isize)> = wins.iter().map(|w| (key(w.hwnd), w.monitor as isize)).collect();
        s.sort();
        s
    }

    /// 모든 모니터에서 관리 대상 창을 칸에 맞춘다.
    fn arrange(&mut self) {
        let wins = self.managed();
        let mut placed = Vec::new();
        for m in win::monitors() {
            let on: Vec<&Win> = wins.iter().filter(|w| w.monitor == m.handle).collect();
            if on.is_empty() {
                continue;
            }
            let zones = self.zones_for(m.handle, on.len());
            let pins: Vec<Option<usize>> = on.iter().map(|w| self.pin_of(w)).collect();
            let slots = layout::assign(&pins, zones.len());
            for (w, z) in on.iter().zip(slots) {
                win::place(w.hwnd, zones[z]);
                placed.push((w.hwnd, w.exe.clone(), zones[z]));
            }
        }
        self.last_sig = App::signature(&self.managed());
        if self.fonts.plan(&self.cfg.terminal_font, self.font_offset, &placed) && !self.msg_hwnd.is_null() {
            unsafe { SetTimer(self.msg_hwnd, TIMER_FONT, 150, None) };
        }
    }

    /// 모니터 `mon`에 있는 관리 창들 (배치 순서)
    fn on_monitor(&mut self, mon: HMONITOR) -> Vec<isize> {
        self.managed().into_iter().filter(|w| w.monitor == mon).map(|w| key(w.hwnd)).collect()
    }

    /// 창 `h`를 그 모니터 안에서 `idx`번째 칸으로 옮긴다(그 칸의 창과 자리를 바꾼다).
    fn move_to_index(&mut self, h: isize, idx: usize) {
        let mon = unsafe { windows_sys::Win32::Graphics::Gdi::MonitorFromWindow(h as HWND, 2) };
        let list = self.on_monitor(mon);
        let Some(cur) = list.iter().position(|k| *k == h) else { return };
        let idx = idx.min(list.len() - 1);
        if idx == cur {
            return;
        }
        let other = list[idx];
        let a = self.order.iter().position(|k| *k == h).unwrap();
        let b = self.order.iter().position(|k| *k == other).unwrap();
        self.order.swap(a, b);
    }

    /// 지금 앞에 있는 창. 관리 대상이 아니면 끌어들인다.
    fn take_foreground(&mut self) -> Option<Win> {
        let w = win::info(win::foreground())?;
        if w.hwnd == self.overlay || w.hwnd == self.msg_hwnd {
            return None;
        }
        let k = key(w.hwnd);
        self.released.remove(&k);
        if !self.is_managed(&w) {
            self.adopted.insert(k);
        }
        Some(w)
    }

    fn show_zones(&mut self, ms: u32) {
        let wins = self.managed();
        let mut labels = Vec::new();
        let name = self.layout().name.clone();
        for m in win::monitors() {
            let on: Vec<&Win> = wins.iter().filter(|w| w.monitor == m.handle).collect();
            let zones = self.zones_for(m.handle, on.len().max(1));
            let pins: Vec<Option<usize>> = on.iter().map(|w| self.pin_of(w)).collect();
            let slots = layout::assign(&pins, zones.len());
            for (i, z) in zones.iter().enumerate() {
                let who = on.iter().zip(&slots).find(|(_, s)| **s == i).map(|(w, _)| w.exe.trim_end_matches(".exe"));
                let small = match (i, who) {
                    (0, Some(e)) => format!("{name} · {e}"),
                    (0, None) => name.clone(),
                    (_, Some(e)) => e.to_string(),
                    _ => String::new(),
                };
                labels.push(overlay::Label { rect: *z, big: (i + 1).to_string(), small });
            }
        }
        overlay::show(self.overlay, labels, ms);
    }

    fn run(&mut self, a: Action) {
        match a {
            Action::Arrange => self.arrange(),
            Action::NextLayout | Action::PrevLayout => {
                let n = self.cfg.layouts.len();
                self.layout = if matches!(a, Action::NextLayout) { (self.layout + 1) % n } else { (self.layout + n - 1) % n };
                self.arrange();
                self.show_zones(900);
            }
            Action::ToZone(z) => {
                if let Some(w) = self.take_foreground() {
                    let mon = w.monitor;
                    let n = self.on_monitor(mon).len();
                    let zones = self.zones_for(mon, n.max(z + 1));
                    if self.layout().auto || z < zones.len() {
                        self.move_to_index(key(w.hwnd), z);
                        self.arrange();
                    }
                }
            }
            Action::SwapNext | Action::SwapPrev | Action::SwapMaster => {
                if let Some(w) = self.take_foreground() {
                    let h = key(w.hwnd);
                    let list = self.on_monitor(w.monitor);
                    let n = list.len();
                    if let Some(i) = list.iter().position(|k| *k == h) {
                        let t = match a {
                            Action::SwapNext => (i + 1) % n,
                            Action::SwapPrev => (i + n - 1) % n,
                            _ => 0,
                        };
                        self.move_to_index(h, t);
                        self.arrange();
                    }
                }
            }
            Action::NextMonitor => {
                if let Some(w) = self.take_foreground() {
                    let ms = win::monitors();
                    if ms.len() > 1 {
                        let i = ms.iter().position(|m| m.handle == w.monitor).unwrap_or(0);
                        let (from, to) = (ms[i].work, ms[(i + 1) % ms.len()].work);
                        let r = win::visual_rect(w.hwnd);
                        let fx = |x: i32| to.left + ((x - from.left) as f64 * (to.right - to.left) as f64 / (from.right - from.left) as f64) as i32;
                        let fy = |y: i32| to.top + ((y - from.top) as f64 * (to.bottom - to.top) as f64 / (from.bottom - from.top) as f64) as i32;
                        win::place(w.hwnd, RECT { left: fx(r.left), top: fy(r.top), right: fx(r.right), bottom: fy(r.bottom) });
                        self.arrange();
                    }
                }
            }
            Action::Release => {
                if let Some(w) = win::info(win::foreground()) {
                    let k = key(w.hwnd);
                    self.adopted.remove(&k);
                    self.released.insert(k);
                    self.arrange();
                }
            }
            Action::ShowZones => self.show_zones(1500),
            Action::FontUp | Action::FontDown | Action::FontReset => {
                self.font_offset = match a {
                    Action::FontUp => (self.font_offset + 1).min(20),
                    Action::FontDown => (self.font_offset - 1).max(-10),
                    _ => 0,
                };
                font::save_offset(self.font_offset);
                self.arrange();
            }
            Action::ToggleAuto => {
                self.auto = !self.auto;
                if self.auto {
                    self.arrange();
                }
            }
            Action::Reload => match config::load() {
                Ok(cfg) => {
                    let name = self.layout().name.clone();
                    self.layout = cfg.layouts.iter().position(|l| l.name == name).unwrap_or(0);
                    if let Some(b) = cfg.terminal_font.base.or_else(font::terminal_base_size) {
                        self.font_base = b;
                    }
                    self.cfg = cfg;
                    self.unregister_hotkeys();
                    self.register_hotkeys();
                    self.arrange();
                    self.show_zones(900);
                }
                Err(e) => error_box(&e),
            },
            Action::OpenConfig => {
                let _ = std::process::Command::new("notepad.exe").arg(config::path()).spawn();
            }
            Action::ToggleStartup => toggle_startup(),
            Action::Quit => unsafe { PostQuitMessage(0) },
        }
    }

    /// 창이 열리거나 닫혔을 때
    fn on_changed(&mut self) {
        if !self.auto {
            return;
        }
        let wins = self.managed();
        let sig = App::signature(&wins);
        if sig != self.last_sig {
            self.arrange();
        }
    }

    /// 사용자가 관리 창을 끌어 놓았을 때: 놓은 자리의 칸으로 옮긴다.
    fn on_dragged(&mut self, h: HWND) {
        let Some(w) = win::info(h) else { return };
        if !self.is_managed(&w) {
            return;
        }
        let p: POINT = win::cursor();
        let mon = win::monitor_at_cursor();
        let n = self.on_monitor(mon).len();
        let zones = self.zones_for(mon, n.max(1));
        if let Some(i) = zones.iter().position(|z| win::contains(z, p)) {
            self.move_to_index(key(h), i);
        }
        self.arrange();
    }

    fn mods(&self) -> HOT_KEY_MODIFIERS {
        let mut m = MOD_NOREPEAT;
        for part in self.cfg.modifier.to_lowercase().split('+') {
            m |= match part.trim() {
                "ctrl" | "control" => MOD_CONTROL,
                "alt" => MOD_ALT,
                "shift" => MOD_SHIFT,
                "win" => MOD_WIN,
                _ => 0,
            };
        }
        m
    }

    fn hotkeys(&self) -> Vec<(HOT_KEY_MODIFIERS, u16, Action, &'static str)> {
        let m = self.mods();
        let mut v = vec![
            (m, b'A' as u16, Action::Arrange, "A"),
            (m, b'L' as u16, Action::NextLayout, "L"),
            (m | MOD_SHIFT, b'L' as u16, Action::PrevLayout, "Shift+L"),
            (m, VK_RIGHT, Action::SwapNext, "→"),
            (m, VK_LEFT, Action::SwapPrev, "←"),
            (m, VK_RETURN, Action::SwapMaster, "Enter"),
            (m, b'M' as u16, Action::NextMonitor, "M"),
            (m, b'X' as u16, Action::Release, "X"),
            (m, VK_SPACE, Action::ShowZones, "Space"),
            (m, b'T' as u16, Action::ToggleAuto, "T"),
            (m, VK_OEM_PLUS, Action::FontUp, "="),
            (m, VK_OEM_MINUS, Action::FontDown, "-"),
            (m, b'0' as u16, Action::FontReset, "0"),
            (m, b'R' as u16, Action::Reload, "R"),
        ];
        for d in 1..=9u16 {
            v.push((m, b'0' as u16 + d, Action::ToZone(d as usize - 1), ""));
        }
        v
    }

    fn register_hotkeys(&self) {
        let mut failed = Vec::new();
        for (i, (m, vk, _, name)) in self.hotkeys().iter().enumerate() {
            if unsafe { RegisterHotKey(self.msg_hwnd, i as i32 + 1, *m, *vk as u32) } == 0 {
                failed.push(if name.is_empty() { format!("{}", (*vk as u8) as char) } else { name.to_string() });
            }
        }
        if !failed.is_empty() {
            log(&format!("다른 프로그램이 쓰고 있어 등록하지 못한 단축키: {}", failed.join(", ")));
        }
    }

    fn unregister_hotkeys(&self) {
        for i in 0..self.hotkeys().len() {
            unsafe { UnregisterHotKey(self.msg_hwnd, i as i32 + 1) };
        }
    }
}

fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|a| {
        if let Ok(mut g) = a.try_borrow_mut() {
            if let Some(app) = g.as_mut() {
                f(app);
            }
        }
    });
}

fn error_box(msg: &str) {
    log(msg);
    unsafe {
        MessageBoxW(null_mut(), wide(msg).as_ptr(), wide("winpane").as_ptr(), MB_OK | MB_ICONWARNING);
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

fn startup_enabled() -> bool {
    reg(&["query", RUN_KEY, "/v", "winpane"])
}

fn toggle_startup() {
    if startup_enabled() {
        reg(&["delete", RUN_KEY, "/v", "winpane", "/f"]);
    } else if let Ok(exe) = std::env::current_exe() {
        let val = format!("\"{}\"", exe.display());
        reg(&["add", RUN_KEY, "/v", "winpane", "/t", "REG_SZ", "/d", &val, "/f"]);
    }
}

/// 트레이 아이콘: 네 칸 격자
fn make_icon() -> HICON {
    const S: usize = 32;
    let mut xor = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let edge = |v: usize| v < 2 || v > 29 || (15..=16).contains(&v);
            if !(edge(x) || edge(y)) {
                let i = (y * S + x) * 4;
                // BGRA, #9DB8FF
                xor[i..i + 4].copy_from_slice(&[0xFF, 0xB8, 0x9D, 0xFF]);
            }
        }
    }
    let and = vec![0u8; S * S / 8];
    unsafe { CreateIcon(GetModuleHandleW(std::ptr::null()), S as i32, S as i32, 1, 32, and.as_ptr(), xor.as_ptr()) }
}

fn tray(hwnd: HWND, add: bool) {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        if add {
            nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY;
            nid.hIcon = make_icon();
            let tip = wide("winpane · 클릭하면 정렬");
            nid.szTip[..tip.len()].copy_from_slice(&tip);
            Shell_NotifyIconW(NIM_ADD, &nid);
        } else {
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }
}

fn tray_menu(hwnd: HWND) {
    let (layouts, current, auto, mods) = APP.with(|a| {
        let g = a.borrow();
        let app = g.as_ref().unwrap();
        (
            app.cfg.layouts.iter().map(|l| l.name.clone()).collect::<Vec<_>>(),
            app.layout,
            app.auto,
            app.cfg.modifier.clone(),
        )
    });
    let m = mods.split('+').map(|s| {
        let mut c = s.trim().chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }).collect::<Vec<_>>().join("+");
    unsafe {
        let menu = CreatePopupMenu();
        let sub = CreatePopupMenu();
        for (i, name) in layouts.iter().enumerate() {
            let flags = MF_STRING | if i == current { MF_CHECKED } else { 0 };
            AppendMenuW(sub, flags, 100 + i, wide(name).as_ptr());
        }
        let item = |menu: HMENU, id: usize, text: String, checked: bool| {
            AppendMenuW(menu, MF_STRING | if checked { MF_CHECKED } else { 0 }, id, wide(&text).as_ptr());
        };
        item(menu, 1, format!("지금 정렬\t{m}+A"), false);
        AppendMenuW(menu, MF_POPUP, sub as usize, wide("레이아웃").as_ptr());
        item(menu, 2, format!("칸 번호 보기\t{m}+Space"), false);
        item(menu, 3, format!("자동 정렬\t{m}+T"), auto);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        item(menu, 10, format!("터미널 글꼴 키우기\t{m}+="), false);
        item(menu, 11, format!("터미널 글꼴 줄이기\t{m}+-"), false);
        item(menu, 12, format!("터미널 글꼴 원래대로\t{m}+0"), false);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        item(menu, 4, "설정 열기".into(), false);
        item(menu, 5, format!("설정 다시 읽기\t{m}+R"), false);
        item(menu, 6, "Windows 시작 시 실행".into(), startup_enabled());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        item(menu, 9, "종료".into(), false);

        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, std::ptr::null()) as usize;
        DestroyMenu(menu);
        let action = match cmd {
            1 => Some(Action::Arrange),
            2 => Some(Action::ShowZones),
            3 => Some(Action::ToggleAuto),
            4 => Some(Action::OpenConfig),
            5 => Some(Action::Reload),
            6 => Some(Action::ToggleStartup),
            9 => Some(Action::Quit),
            10 => Some(Action::FontUp),
            11 => Some(Action::FontDown),
            12 => Some(Action::FontReset),
            n if n >= 100 && n < 100 + layouts.len() => {
                with_app(|app| {
                    app.layout = n - 100;
                    app.arrange();
                    app.show_zones(900);
                });
                None
            }
            _ => None,
        };
        if let Some(a) = action {
            with_app(|app| app.run(a));
        }
    }
}

unsafe extern "system" fn msg_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            let id = wp as usize;
            with_app(|app| {
                let action = app.hotkeys().get(id.wrapping_sub(1)).map(|h| h.2);
                if let Some(a) = action {
                    app.run(a);
                }
            });
            0
        }
        WM_TIMER if wp == TIMER_CHANGED => {
            KillTimer(hwnd, TIMER_CHANGED);
            with_app(|app| app.on_changed());
            0
        }
        WM_TIMER if wp == TIMER_FONT => {
            // 단축키를 아직 누르고 있으면 손을 뗄 때까지 기다린다.
            if font::FontState::ready() {
                KillTimer(hwnd, TIMER_FONT);
                with_app(|app| {
                    let base = app.font_base;
                    app.fonts.apply(base);
                });
            }
            0
        }
        WM_DRAGGED => {
            with_app(|app| app.on_dragged(wp as HWND));
            0
        }
        WM_TRAY => {
            match lp as u32 {
                WM_LBUTTONUP => with_app(|app| app.run(Action::Arrange)),
                WM_RBUTTONUP | WM_CONTEXTMENU => tray_menu(hwnd),
                _ => {}
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

const EVENT_SYSTEM_MOVESIZEEND_: u32 = 0x000B;

unsafe extern "system" fn win_event(_: HWINEVENTHOOK, event: u32, hwnd: HWND, id_object: i32, id_child: i32, _: u32, _: u32) {
    if id_object != OBJID_WINDOW || id_child != 0 || hwnd.is_null() {
        return;
    }
    let target = MSG_HWND.with(|m| *m.borrow());
    if event == EVENT_SYSTEM_MOVESIZEEND_ {
        PostMessageW(target, WM_DRAGGED, hwnd as usize, 0);
    } else {
        // 여러 사건이 몰려도 한 번만 처리하도록 잠시 기다린다.
        SetTimer(target, TIMER_CHANGED, 300, None);
    }
}

fn run_daemon() {
    let _mutex = unsafe { CreateMutexW(std::ptr::null(), 1, wide("Local\\winpane-single").as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        eprintln!("winpane이 이미 실행 중입니다. 트레이 아이콘을 확인하세요.");
        return;
    }
    let cfg = match config::load() {
        Ok(c) => c,
        Err(e) => {
            error_box(&e);
            Config { layouts: vec![config::Layout { name: "자동".into(), auto: true, ..Default::default() }], ..Default::default() }
        }
    };
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let class = wide("winpane_msg");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(msg_proc);
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let msg_hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW, class.as_ptr(), wide("winpane").as_ptr(), WS_POPUP,
            0, 0, 0, 0, null_mut(), null_mut(), inst, std::ptr::null(),
        );
        MSG_HWND.with(|m| *m.borrow_mut() = msg_hwnd);

        let mut app = App::new(cfg);
        app.msg_hwnd = msg_hwnd;
        app.overlay = overlay::create();
        app.register_hotkeys();
        tray(msg_hwnd, true);

        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        for (lo, hi) in [(0x8001, 0x8003), (0x8017, 0x8018), (0x0016, 0x0017), (0x000B, 0x000B)] {
            SetWinEventHook(lo, hi, null_mut(), Some(win_event), 0, 0, flags);
        }
        if app.auto {
            app.arrange();
        }
        APP.with(|a| *a.borrow_mut() = Some(app));

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|a| {
            if let Some(app) = a.borrow().as_ref() {
                app.unregister_hotkeys();
            }
        });
        tray(msg_hwnd, false);
    }
}

fn cmd_list() {
    let cfg = config::load().unwrap_or_default();
    let app = App::new(cfg);
    println!("{:<4} {:<26} {:<30} 제목", "관리", "실행 파일", "클래스");
    for w in win::app_windows() {
        let mark = if app.is_managed(&w) { "●" } else if w.minimized { "_" } else { "" };
        let title: String = w.title.chars().take(60).collect();
        println!("{:<4} {:<26} {:<30} {}", mark, w.exe, w.class, title);
    }
    println!("\n설정 파일: {}", config::path().display());
}

fn cmd_arrange(name: Option<&str>) {
    let cfg = match config::load() {
        Ok(c) => c,
        Err(e) => return eprintln!("{e}"),
    };
    let mut app = App::new(cfg);
    if let Some(n) = name {
        match app.cfg.layouts.iter().position(|l| l.name == n) {
            Some(i) => app.layout = i,
            None => {
                let names: Vec<_> = app.cfg.layouts.iter().map(|l| l.name.as_str()).collect();
                return eprintln!("'{n}' 레이아웃이 없습니다. 있는 것: {}", names.join(", "));
            }
        }
    }
    app.arrange();
    println!("'{}' 레이아웃으로 {}개 창을 배치했습니다.", app.layout().name, app.order.len());
}

fn main() {
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("run") => run_daemon(),
        Some("list") => cmd_list(),
        Some("arrange") => cmd_arrange(args.get(1).map(String::as_str)),
        Some("config") => println!("{}", config::path().display()),
        _ => println!(
            "winpane — 창 자동 분할 배치\n\n  winpane            트레이에 상주하며 단축키·자동 정렬\n  winpane list       열린 창의 실행 파일·클래스·제목 (설정 작성용)\n  winpane arrange [레이아웃]  한 번만 정렬\n  winpane config     설정 파일 경로"
        ),
    }
}
