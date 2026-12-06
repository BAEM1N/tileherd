//! Windows 상주 실행: 메시지 창, 트레이, 전역 단축키, 창 사건 감시

use super::{font, hotkeys, overlay, wide, MSG_CLASS, WM_RELOAD, WM_SUSPEND};
use crate::core::config::{self, Config};
use crate::core::engine::{Effect, Engine};
use crate::core::hotkey::{self, Action, Combo};
use std::cell::RefCell;
use std::io::Write as _;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
const WM_DRAGGED: u32 = WM_APP + 2;
const TIMER_CHANGED: usize = 1;
const TIMER_FONT: usize = 2;
const EVENT_SYSTEM_MOVESIZEEND: u32 = 0x000B;

struct Daemon {
    engine: Engine,
    keys: Vec<(Action, Combo)>,
    registered: usize,
    overlay: HWND,
    msg_hwnd: HWND,
    fonts: font::FontState,
    font_base: i32,
    taskbar_created: u32,
}

thread_local! {
    static D: RefCell<Option<Daemon>> = const { RefCell::new(None) };
    static MSG_HWND: RefCell<HWND> = const { RefCell::new(null_mut()) };
}

pub fn log(msg: &str) {
    eprintln!("{msg}");
    let p = config::dir().join("tileherd.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{msg}");
    }
}

fn error_box(msg: &str) {
    log(msg);
    unsafe { MessageBoxW(null_mut(), wide(msg).as_ptr(), wide("tileherd").as_ptr(), MB_OK | MB_ICONWARNING) };
}

fn with(f: impl FnOnce(&mut Daemon)) {
    D.with(|d| {
        if let Ok(mut g) = d.try_borrow_mut() {
            if let Some(d) = g.as_mut() {
                f(d);
            }
        }
    });
}

fn font_base(cfg: &Config) -> i32 {
    cfg.terminal_font.base.or_else(font::terminal_base_size).unwrap_or(12)
}

impl Daemon {
    fn register_hotkeys(&mut self) {
        self.keys = hotkey::effective(&self.engine.cfg.modifier, &self.engine.cfg.hotkeys);
        let mut failed = Vec::new();
        let mut dup = Vec::new();
        for (i, (_, c)) in self.keys.iter().enumerate() {
            if self.keys[..i].iter().any(|(_, p)| p == c) {
                dup.push(c.to_string());
                continue;
            }
            let ok = hotkeys::vk(&c.key)
                .map(|vk| unsafe { RegisterHotKey(self.msg_hwnd, i as i32 + 1, hotkeys::mods(c), vk as u32) } != 0)
                .unwrap_or(false);
            if !ok {
                failed.push(c.to_string());
            }
        }
        self.registered = self.keys.len();
        if !failed.is_empty() {
            log(&format!("다른 프로그램이 쓰고 있어 등록하지 못한 단축키: {}", failed.join(", ")));
        }
        if !dup.is_empty() {
            log(&format!("두 동작에 겹쳐 앞 동작에만 등록한 단축키: {}", dup.join(", ")));
        }
    }

    fn unregister_hotkeys(&mut self) {
        for i in 0..self.registered {
            unsafe { UnregisterHotKey(self.msg_hwnd, i as i32 + 1) };
        }
        self.registered = 0;
    }

    fn apply(&mut self, fx: Vec<Effect>) {
        for e in fx {
            match e {
                Effect::Placed(p) => {
                    let f = &self.engine.cfg.terminal_font;
                    if self.fonts.plan(f, self.engine.font_offset, &p) {
                        unsafe { SetTimer(self.msg_hwnd, TIMER_FONT, 150, None) };
                    }
                }
                Effect::ShowZones(ms) => {
                    let labels = self.engine.zone_labels();
                    overlay::show(self.overlay, labels, ms);
                }
                Effect::Reload => self.reload(),
                Effect::OpenSettings => open_settings(),
            }
        }
    }

    fn run(&mut self, a: Action) {
        let fx = self.engine.run(a);
        self.apply(fx);
    }

    fn reload(&mut self) {
        match config::load() {
            Ok(cfg) => {
                self.font_base = font_base(&cfg);
                self.engine.set_config(cfg);
                self.unregister_hotkeys();
                self.register_hotkeys();
                let fx = vec![self.engine.arrange(), Effect::ShowZones(900)];
                self.apply(fx);
            }
            Err(e) => error_box(&e),
        }
    }
}

fn open_settings() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg("settings").spawn();
    }
}

/// 트레이 아이콘: 네 칸 격자
fn make_icon() -> HICON {
    const S: usize = 32;
    let mut xor = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let edge = |v: usize| !(2..=29).contains(&v) || (15..=16).contains(&v);
            if !(edge(x) || edge(y)) {
                let i = (y * S + x) * 4;
                // BGRA, #9DB8FF
                xor[i..i + 4].copy_from_slice(&[0xFF, 0xB8, 0x9D, 0xFF]);
            }
        }
    }
    let and = [0u8; S * S / 8];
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
            let tip = wide("tileherd · 클릭하면 정렬");
            nid.szTip[..tip.len()].copy_from_slice(&tip);
            Shell_NotifyIconW(NIM_ADD, &nid);
        } else {
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }
}

fn tray_menu(hwnd: HWND) {
    let Some((layouts, current, auto, keys)) = D.with(|d| {
        d.borrow().as_ref().map(|d| {
            (
                d.engine.cfg.layouts.iter().map(|l| l.name.clone()).collect::<Vec<_>>(),
                d.engine.layout,
                d.engine.auto,
                d.keys.clone(),
            )
        })
    }) else {
        return;
    };
    let key_of = |a: Action| keys.iter().find(|(x, _)| *x == a).map(|(_, c)| format!("\t{c}")).unwrap_or_default();
    unsafe {
        let menu = CreatePopupMenu();
        let sub = CreatePopupMenu();
        for (i, name) in layouts.iter().enumerate() {
            let flags = MF_STRING | if i == current { MF_CHECKED } else { 0 };
            AppendMenuW(sub, flags, 100 + i, wide(name).as_ptr());
        }
        let item = |id: usize, text: String, checked: bool| {
            AppendMenuW(menu, MF_STRING | if checked { MF_CHECKED } else { 0 }, id, wide(&text).as_ptr());
        };
        let sep = || AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        item(1, format!("지금 정렬{}", key_of(Action::Arrange)), false);
        AppendMenuW(menu, MF_POPUP, sub as usize, wide("레이아웃").as_ptr());
        item(2, format!("칸 번호 보기{}", key_of(Action::ShowZones)), false);
        item(3, format!("자동 정렬{}", key_of(Action::ToggleAuto)), auto);
        sep();
        item(10, format!("터미널 글꼴 키우기{}", key_of(Action::FontUp)), false);
        item(11, format!("터미널 글꼴 줄이기{}", key_of(Action::FontDown)), false);
        item(12, format!("터미널 글꼴 원래대로{}", key_of(Action::FontReset)), false);
        sep();
        item(4, format!("설정…{}", key_of(Action::OpenSettings)), false);
        item(5, format!("설정 다시 읽기{}", key_of(Action::Reload)), false);
        item(6, "Windows 시작 시 실행".into(), super::startup_enabled());
        sep();
        item(9, "종료".into(), false);

        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, std::ptr::null()) as usize;
        DestroyMenu(menu);
        let action = match cmd {
            1 => Some(Action::Arrange),
            2 => Some(Action::ShowZones),
            3 => Some(Action::ToggleAuto),
            4 => Some(Action::OpenSettings),
            5 => Some(Action::Reload),
            10 => Some(Action::FontUp),
            11 => Some(Action::FontDown),
            12 => Some(Action::FontReset),
            6 => {
                super::set_startup(!super::startup_enabled());
                None
            }
            9 => {
                PostQuitMessage(0);
                None
            }
            n if n >= 100 && n < 100 + layouts.len() => {
                with(|d| {
                    d.engine.layout = n - 100;
                    let fx = vec![d.engine.arrange(), Effect::ShowZones(900)];
                    d.apply(fx);
                });
                None
            }
            _ => None,
        };
        if let Some(a) = action {
            with(|d| d.run(a));
        }
    }
}

unsafe extern "system" fn msg_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            with(|d| {
                if let Some(a) = d.keys.get(wp.wrapping_sub(1)).map(|k| k.0) {
                    d.run(a);
                }
            });
            0
        }
        WM_TIMER if wp == TIMER_CHANGED => {
            KillTimer(hwnd, TIMER_CHANGED);
            with(|d| {
                if let Some(e) = d.engine.on_changed() {
                    d.apply(vec![e]);
                }
            });
            0
        }
        WM_TIMER if wp == TIMER_FONT => {
            // 단축키를 아직 누르고 있으면 손을 뗄 때까지 기다린다.
            if font::FontState::ready() {
                KillTimer(hwnd, TIMER_FONT);
                with(|d| {
                    let base = d.font_base;
                    d.fonts.apply(base);
                });
            }
            0
        }
        WM_DRAGGED => {
            with(|d| {
                if let Some(e) = d.engine.on_dragged(wp as isize) {
                    d.apply(vec![e]);
                }
            });
            0
        }
        WM_RELOAD => {
            with(|d| d.reload());
            0
        }
        WM_SUSPEND => {
            with(|d| if wp == 1 { d.unregister_hotkeys() } else if d.registered == 0 { d.register_hotkeys() });
            0
        }
        WM_TRAY => {
            match lp as u32 {
                WM_LBUTTONUP => with(|d| d.run(Action::Arrange)),
                WM_RBUTTONUP | WM_CONTEXTMENU => tray_menu(hwnd),
                _ => {}
            }
            0
        }
        _ => {
            // 탐색기가 다시 시작되면 트레이 아이콘을 다시 단다.
            let tc = D.with(|d| d.try_borrow().ok().and_then(|g| g.as_ref().map(|d| d.taskbar_created)));
            if tc == Some(msg) && msg != 0 {
                tray(hwnd, true);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
    }
}

unsafe extern "system" fn win_event(_: HWINEVENTHOOK, event: u32, hwnd: HWND, id_object: i32, id_child: i32, _: u32, _: u32) {
    if id_object != OBJID_WINDOW || id_child != 0 || hwnd.is_null() {
        return;
    }
    let target = MSG_HWND.with(|m| *m.borrow());
    if event == EVENT_SYSTEM_MOVESIZEEND {
        PostMessageW(target, WM_DRAGGED, hwnd as usize, 0);
    } else {
        // 여러 사건이 몰려도 한 번만 처리하도록 잠시 기다린다.
        SetTimer(target, TIMER_CHANGED, 300, None);
    }
}

pub fn run_daemon() {
    let _mutex = unsafe { CreateMutexW(std::ptr::null(), 1, wide("Local\\tileherd-single").as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        eprintln!("tileherd이 이미 실행 중입니다. 트레이 아이콘을 확인하세요.");
        return;
    }
    let cfg = config::load().unwrap_or_else(|e| {
        error_box(&e);
        config::default_config()
    });
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let class = wide(MSG_CLASS);
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(msg_proc);
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let msg_hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW, class.as_ptr(), wide("tileherd").as_ptr(), WS_POPUP,
            0, 0, 0, 0, null_mut(), null_mut(), inst, std::ptr::null(),
        );
        MSG_HWND.with(|m| *m.borrow_mut() = msg_hwnd);
        let overlay = overlay::create();

        let mut engine = Engine::new(cfg);
        engine.own = vec![msg_hwnd as isize, overlay as isize];
        let mut d = Daemon {
            font_base: font_base(&engine.cfg),
            engine,
            keys: Vec::new(),
            registered: 0,
            overlay,
            msg_hwnd,
            fonts: font::FontState::new(),
            taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        };
        d.register_hotkeys();
        tray(msg_hwnd, true);

        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        for (lo, hi) in [(0x8001, 0x8003), (0x8017, 0x8018), (0x0016, 0x0017), (0x000B, 0x000B)] {
            SetWinEventHook(lo, hi, null_mut(), Some(win_event), 0, 0, flags);
        }
        if d.engine.auto {
            let fx = vec![d.engine.arrange()];
            d.apply(fx);
        }
        D.with(|x| *x.borrow_mut() = Some(d));

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        with(|d| d.unregister_hotkeys());
        tray(msg_hwnd, false);
    }
}
