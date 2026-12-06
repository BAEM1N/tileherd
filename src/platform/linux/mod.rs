//! Linux(X11): EWMH로 창 목록을 읽고 창 관리자에게 옮겨 달라고 부탁한다.
//! Wayland 세션은 다른 앱 창을 옮기는 공통 방법이 없어 아직 지원하지 않는다(docs/PLATFORMS.md).

use crate::core::engine::Label;
use crate::core::{MonId, MonitorInfo, Rect, WinId, WindowInfo};
use std::sync::OnceLock;
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, Window,
};
use x11rb::rust_connection::RustConnection;

pub const SUPPORTED: bool = true;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_ACTIVE_WINDOW,
        _NET_WM_NAME,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_NORMAL,
        _NET_FRAME_EXTENTS,
        _GTK_FRAME_EXTENTS,
        _NET_WORKAREA,
        _NET_CURRENT_DESKTOP,
        _NET_MOVERESIZE_WINDOW,
        _NET_SUPPORTING_WM_CHECK,
        UTF8_STRING,
    }
}

struct X {
    conn: RustConnection,
    root: Window,
    a: Atoms,
    screen: (u16, u16),
}

static XC: OnceLock<Option<X>> = OnceLock::new();

fn x() -> Option<&'static X> {
    XC.get_or_init(|| {
        let (conn, n) = x11rb::connect(None).ok()?;
        let s = &conn.setup().roots[n];
        let (root, screen) = (s.root, (s.width_in_pixels, s.height_in_pixels));
        let a = Atoms::new(&conn).ok()?.reply().ok()?;
        Some(X { conn, root, a, screen })
    })
    .as_ref()
}

impl X {
    fn prop32(&self, w: Window, atom: Atom) -> Vec<u32> {
        self.conn
            .get_property(false, w, atom, AtomEnum::ANY, 0, 4096)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect()))
            .unwrap_or_default()
    }

    fn prop_bytes(&self, w: Window, atom: Atom) -> Vec<u8> {
        self.conn
            .get_property(false, w, atom, AtomEnum::ANY, 0, 4096)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.value)
            .unwrap_or_default()
    }

    fn send(&self, w: Window, ty: Atom, data: [u32; 5]) {
        let ev = ClientMessageEvent::new(32, w, ty, data);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let _ = self.conn.send_event(false, self.root, mask, ev);
    }

    /// 창 관리자가 덧붙인 테두리(왼, 오, 위, 아래)에서 GTK 그림자 여백을 뺀 값
    fn extents(&self, w: Window) -> [i32; 4] {
        let f = self.prop32(w, self.a._NET_FRAME_EXTENTS);
        let g = self.prop32(w, self.a._GTK_FRAME_EXTENTS);
        let at = |v: &Vec<u32>, i: usize| v.get(i).copied().unwrap_or(0) as i32;
        [0, 1, 2, 3].map(|i| at(&f, i) - at(&g, i))
    }

    fn client_rect(&self, w: Window) -> Option<Rect> {
        let g = self.conn.get_geometry(w).ok()?.reply().ok()?;
        let t = self.conn.translate_coordinates(w, self.root, 0, 0).ok()?.reply().ok()?;
        let (l, tp) = (t.dst_x as i32, t.dst_y as i32);
        Some(Rect::new(l, tp, l + g.width as i32, tp + g.height as i32))
    }
}

pub(crate) fn init() -> Result<Vec<String>, String> {
    let wayland = std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v == "wayland");
    let Some(x) = x() else {
        return Err(if wayland {
            "Wayland 세션에서는 아직 창을 옮길 수 없습니다. 로그인 화면에서 X11(Xorg) 세션을 고르세요.".into()
        } else {
            "X 서버(DISPLAY)에 연결할 수 없습니다.".into()
        });
    };
    let mut warn = Vec::new();
    if wayland {
        warn.push("Wayland 세션입니다. XWayland 창만 보이고 대부분의 창은 옮길 수 없습니다. X11 세션을 권합니다.".into());
    }
    if x.prop32(x.root, x.a._NET_SUPPORTING_WM_CHECK).is_empty() {
        warn.push("EWMH를 지원하는 창 관리자를 찾지 못했습니다.".into());
    }
    Ok(warn)
}

pub(crate) fn pump(d: Duration) {
    std::thread::sleep(d);
}

pub(crate) fn request_permission(_prompt: bool) -> bool {
    true
}

pub(crate) fn show_zones(_: &[Label], _: u32) {}

fn stacking(x: &X) -> Vec<Window> {
    let mut list = x.prop32(x.root, x.a._NET_CLIENT_LIST_STACKING);
    if list.is_empty() {
        list = x.prop32(x.root, x.a._NET_CLIENT_LIST);
    }
    list.reverse(); // 위에 있는 창부터
    list
}

fn is_app_window(x: &X, w: Window) -> bool {
    let types = x.prop32(w, x.a._NET_WM_WINDOW_TYPE);
    if !types.is_empty() && !types.contains(&x.a._NET_WM_WINDOW_TYPE_NORMAL) {
        return false;
    }
    !x.prop32(w, x.a._NET_WM_STATE).contains(&x.a._NET_WM_STATE_SKIP_TASKBAR)
}

pub fn app_windows() -> Vec<WindowInfo> {
    let Some(x) = x() else { return Vec::new() };
    let me = std::process::id();
    stacking(x)
        .into_iter()
        .filter(|w| is_app_window(x, *w))
        .filter(|w| x.prop32(*w, x.a._NET_WM_PID).first() != Some(&me))
        .filter_map(|w| info(w as WinId))
        .collect()
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim_end_matches('\0').to_string()
}

pub fn info(id: WinId) -> Option<WindowInfo> {
    let x = x()?;
    let w = id as Window;
    let mut title = text(x.prop_bytes(w, x.a._NET_WM_NAME));
    if title.is_empty() {
        title = text(x.prop_bytes(w, AtomEnum::WM_NAME.into()));
    }
    let class_raw = x.prop_bytes(w, AtomEnum::WM_CLASS.into());
    let mut parts = class_raw.split(|b| *b == 0).map(|s| String::from_utf8_lossy(s).to_string());
    let instance = parts.next().unwrap_or_default();
    let class = parts.next().filter(|s| !s.is_empty()).unwrap_or_else(|| instance.clone());
    let exe = x
        .prop32(w, x.a._NET_WM_PID)
        .first()
        .and_then(|pid| std::fs::read_link(format!("/proc/{pid}/exe")).ok())
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or(instance);
    let minimized = x.prop32(w, x.a._NET_WM_STATE).contains(&x.a._NET_WM_STATE_HIDDEN);
    Some(WindowInfo { id, title, class, exe, minimized, monitor: monitor_of(id) })
}

/// 왼쪽 모니터부터
pub fn monitors() -> Vec<MonitorInfo> {
    let Some(x) = x() else { return Vec::new() };
    let mut areas: Vec<(MonId, Rect)> = x
        .conn
        .randr_get_monitors(x.root, true)
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| {
            r.monitors
                .iter()
                .map(|m| {
                    let (l, t) = (m.x as i32, m.y as i32);
                    (m.name as MonId, Rect::new(l, t, l + m.width as i32, t + m.height as i32))
                })
                .collect()
        })
        .unwrap_or_default();
    if areas.is_empty() {
        areas.push((1, Rect::new(0, 0, x.screen.0 as i32, x.screen.1 as i32)));
    }
    // _NET_WORKAREA는 데스크톱 전체에 하나뿐이라 모니터마다 겹치는 부분만 쓴다.
    let desk = x.prop32(x.root, x.a._NET_CURRENT_DESKTOP).first().copied().unwrap_or(0) as usize;
    let wa = x.prop32(x.root, x.a._NET_WORKAREA);
    let work_all = wa.get(desk * 4..desk * 4 + 4).map(|v| {
        let (l, t) = (v[0] as i32, v[1] as i32);
        Rect::new(l, t, l + v[2] as i32, t + v[3] as i32)
    });
    let mut ms: Vec<MonitorInfo> = areas
        .into_iter()
        .map(|(id, area)| {
            let work = work_all
                .map(|w| {
                    Rect::new(area.left.max(w.left), area.top.max(w.top), area.right.min(w.right), area.bottom.min(w.bottom))
                })
                .filter(|r| r.width() > area.width() / 2 && r.height() > area.height() / 2)
                .unwrap_or(area);
            MonitorInfo { id, area, work }
        })
        .collect();
    ms.sort_by_key(|m| (m.area.left, m.area.top));
    ms
}

pub fn monitor_info(id: MonId) -> MonitorInfo {
    let ms = monitors();
    ms.iter().find(|m| m.id == id).or(ms.first()).cloned().unwrap_or(MonitorInfo {
        id,
        area: Rect::default(),
        work: Rect::default(),
    })
}

pub fn monitor_at(px: i32, py: i32) -> MonId {
    let ms = monitors();
    ms.iter()
        .find(|m| m.area.contains(px, py))
        .or_else(|| {
            ms.iter().min_by_key(|m| {
                let (cx, cy) = m.area.center();
                (cx - px).abs() + (cy - py).abs()
            })
        })
        .map(|m| m.id)
        .unwrap_or(0)
}

pub fn monitor_of(id: WinId) -> MonId {
    let (cx, cy) = visual_rect(id).center();
    monitor_at(cx, cy)
}

pub fn visual_rect(id: WinId) -> Rect {
    let Some(x) = x() else { return Rect::default() };
    let w = id as Window;
    let Some(c) = x.client_rect(w) else { return Rect::default() };
    let [l, r, t, b] = x.extents(w);
    Rect::new(c.left - l, c.top - t, c.right + r, c.bottom + b)
}

/// 보이는 테두리가 `target`에 맞도록 창 관리자에게 옮겨 달라고 한다. 최대화·최소화는 푼다.
pub fn place(id: WinId, target: Rect) {
    let Some(x) = x() else { return };
    let w = id as Window;
    let a = &x.a;
    let state = x.prop32(w, a._NET_WM_STATE);
    if state.contains(&a._NET_WM_STATE_FULLSCREEN) {
        return;
    }
    if state.contains(&a._NET_WM_STATE_HIDDEN) {
        x.send(w, a._NET_ACTIVE_WINDOW, [2, 0, 0, 0, 0]);
    }
    if state.contains(&a._NET_WM_STATE_MAXIMIZED_VERT) || state.contains(&a._NET_WM_STATE_MAXIMIZED_HORZ) {
        // 0 = 끄기, 2 = 창 관리자 바깥(pager)에서 온 요청
        x.send(w, a._NET_WM_STATE, [0, a._NET_WM_STATE_MAXIMIZED_VERT, a._NET_WM_STATE_MAXIMIZED_HORZ, 2, 0]);
    }
    let [l, r, t, b] = x.extents(w);
    let cw = (target.width() - l - r).max(50);
    let ch = (target.height() - t - b).max(50);
    // StaticGravity(10): x, y는 안쪽(client) 창의 위치. 1<<8..1<<11 = x, y, 너비, 높이 지정, 2<<12 = pager 요청
    let flags = 10 | (0xF << 8) | (2 << 12);
    x.send(w, a._NET_MOVERESIZE_WINDOW, [flags, (target.left + l) as u32, (target.top + t) as u32, cw as u32, ch as u32]);
    let _ = x.conn.flush();
}

pub fn foreground() -> WinId {
    x().and_then(|x| x.prop32(x.root, x.a._NET_ACTIVE_WINDOW).first().copied()).unwrap_or(0) as WinId
}

pub fn cursor() -> (i32, i32) {
    x().and_then(|x| x.conn.query_pointer(x.root).ok()?.reply().ok())
        .map(|p| (p.root_x as i32, p.root_y as i32))
        .unwrap_or((0, 0))
}

/// 창이 열리고 닫히거나, 최소화되거나, 다른 모니터로 갔는지 싸게 알아보는 값
pub(crate) fn change_token() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for w in app_windows() {
        (w.id, w.minimized, w.monitor).hash(&mut h);
    }
    for m in monitors() {
        (m.work.left, m.work.top, m.work.right, m.work.bottom).hash(&mut h);
    }
    h.finish()
}

fn autostart_file() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| ".".into());
    base.join("autostart/tileherd.desktop")
}

pub fn startup_enabled() -> bool {
    autostart_file().exists()
}

pub fn set_startup(on: bool) {
    let f = autostart_file();
    if !on {
        let _ = std::fs::remove_file(f);
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    // AppImage로 실행했으면 마운트 경로 대신 AppImage 파일을 적는다.
    let exe = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from).unwrap_or(exe);
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=tileherd\nComment=Auto-arrange terminal and AI app windows\nExec=\"{}\"\nIcon=tileherd\nX-GNOME-Autostart-enabled=true\nNoDisplay=true\n",
        exe.display()
    );
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(f, text);
}

pub fn attach_console() {}

pub fn hotkey_free(_: &crate::core::hotkey::Combo) -> Option<bool> {
    None
}
