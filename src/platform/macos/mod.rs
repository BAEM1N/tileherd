//! macOS: 손쉬운 사용(Accessibility, AX) API로 다른 앱 창을 읽고 옮긴다.
//! 처음 실행하면 시스템 설정 → 개인정보 보호 및 보안 → 손쉬운 사용에서 tileherd를 켜야 한다.
//!
//! 좌표는 AX와 같은 '주 화면 왼쪽 위가 원점, 아래로 +y'인 포인트 단위로 통일한다.

use crate::core::engine::Label;
use crate::core::{MonId, MonitorInfo, Rect, WinId, WindowInfo};
use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEventMask, NSRunningApplication, NSScreen, NSWorkspace};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::time::Duration;

pub const SUPPORTED: bool = true;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

type AXError = i32;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(e: CFTypeRef, attr: CFStringRef, value: *mut CFTypeRef) -> AXError;
    fn AXUIElementSetAttributeValue(e: CFTypeRef, attr: CFStringRef, value: CFTypeRef) -> AXError;
    fn AXUIElementSetMessagingTimeout(e: CFTypeRef, seconds: f32) -> AXError;
    fn AXValueCreate(ty: u32, value: *const c_void) -> CFTypeRef;
    fn AXValueGetValue(v: CFTypeRef, ty: u32, out: *mut c_void) -> bool;
    /// 비공개 함수지만 AX 창 ↔ CGWindowID를 잇는 유일한 방법(AeroSpace, Rectangle, yabai도 쓴다)
    fn _AXUIElementGetWindow(e: CFTypeRef, wid: *mut u32) -> AXError;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> CFArrayRef;
    fn CGEventCreate(source: *const c_void) -> CFTypeRef;
    fn CGEventGetLocation(event: CFTypeRef) -> CGPoint;
    fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> CGRect;
}

const AX_POINT: u32 = 1;
const AX_SIZE: u32 = 2;
const ON_SCREEN_ONLY: u32 = 1;
const EXCLUDE_DESKTOP: u32 = 16;

struct Win {
    el: CFType,
    exe: String,
    class: String,
}

thread_local! {
    static CACHE: RefCell<HashMap<u32, Win>> = RefCell::new(HashMap::new());
}

fn ax_get(el: &CFType, attr: &str) -> Option<CFType> {
    let mut v: CFTypeRef = std::ptr::null();
    let name = CFString::new(attr);
    let err = unsafe { AXUIElementCopyAttributeValue(el.as_CFTypeRef(), name.as_concrete_TypeRef(), &mut v) };
    (err == 0 && !v.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(v) })
}

fn ax_set(el: &CFType, attr: &str, v: &CFType) -> bool {
    let name = CFString::new(attr);
    unsafe { AXUIElementSetAttributeValue(el.as_CFTypeRef(), name.as_concrete_TypeRef(), v.as_CFTypeRef()) == 0 }
}

fn ax_string(el: &CFType, attr: &str) -> String {
    ax_get(el, attr).and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string()).unwrap_or_default()
}

fn ax_bool(el: &CFType, attr: &str) -> bool {
    ax_get(el, attr).and_then(|v| v.downcast::<CFBoolean>()).map(bool::from).unwrap_or(false)
}

fn ax_value<T: Default>(el: &CFType, attr: &str, ty: u32) -> Option<T> {
    let v = ax_get(el, attr)?;
    let mut out = T::default();
    unsafe { AXValueGetValue(v.as_CFTypeRef(), ty, &mut out as *mut T as *mut c_void) }.then_some(out)
}

fn ax_make<T>(ty: u32, v: &T) -> CFType {
    unsafe { CFType::wrap_under_create_rule(AXValueCreate(ty, v as *const T as *const c_void)) }
}

fn app_element(pid: i32) -> CFType {
    let el = unsafe { CFType::wrap_under_create_rule(AXUIElementCreateApplication(pid)) };
    // 응답하지 않는 앱 때문에 오래 멈추지 않게
    unsafe { AXUIElementSetMessagingTimeout(el.as_CFTypeRef(), 0.3) };
    el
}

fn window_id(el: &CFType) -> Option<u32> {
    let mut wid = 0u32;
    (unsafe { _AXUIElementGetWindow(el.as_CFTypeRef(), &mut wid) } == 0 && wid != 0).then_some(wid)
}

fn app_names(app: &NSRunningApplication) -> (i32, String, String) {
    let pid = app.processIdentifier();
    let exe = app
        .executableURL()
        .and_then(|u| u.lastPathComponent())
        .map(|s| s.to_string())
        .or_else(|| app.localizedName().map(|s| s.to_string()))
        .unwrap_or_default();
    let class = app.bundleIdentifier().map(|s| s.to_string()).unwrap_or_default();
    (pid, exe, class)
}

fn regular_apps() -> Vec<Retained<NSRunningApplication>> {
    let ws = NSWorkspace::sharedWorkspace();
    ws.runningApplications()
        .iter()
        .filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular)
        .collect()
}

fn dict_num(d: &CFDictionary<CFString, CFType>, key: &'static str) -> Option<i64> {
    d.find(CFString::from_static_string(key)).and_then(|v| v.downcast::<CFNumber>()).and_then(|n| n.to_i64())
}

/// 화면에 보이는 보통 창(layer 0)을 앞에서부터: (창 번호, pid, 대략의 위치)
fn on_screen() -> Vec<(u32, i64, [i64; 4])> {
    let raw = unsafe { CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, 0) };
    if raw.is_null() {
        return Vec::new();
    }
    let arr: CFArray<CFDictionary<CFString, CFType>> = unsafe { CFArray::wrap_under_create_rule(raw) };
    let mut out = Vec::new();
    for d in arr.iter() {
        if dict_num(&d, "kCGWindowLayer") != Some(0) {
            continue;
        }
        let Some(n) = dict_num(&d, "kCGWindowNumber") else { continue };
        let pid = dict_num(&d, "kCGWindowOwnerPID").unwrap_or(0);
        let b = d
            .find(CFString::from_static_string("kCGWindowBounds"))
            .and_then(|v| v.downcast::<CFDictionary>())
            .map(|bd| {
                let bd: CFDictionary<CFString, CFType> = unsafe { CFDictionary::wrap_under_get_rule(bd.as_concrete_TypeRef()) };
                ["X", "Y", "Width", "Height"].map(|k| {
                    bd.find(CFString::new(k)).and_then(|v| v.downcast::<CFNumber>()).and_then(|n| n.to_f64()).unwrap_or(0.0) as i64
                })
            })
            .unwrap_or_default();
        out.push((n as u32, pid, b));
    }
    out
}

pub(crate) fn init() -> Result<Vec<String>, String> {
    let mtm = MainThreadMarker::new().ok_or("메인 스레드에서 실행해야 합니다.")?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.finishLaunching();
    let mut warn = Vec::new();
    let key = CFString::from_static_string("AXTrustedCheckOptionPrompt");
    let opts = CFDictionary::from_CFType_pairs(&[(key.as_CFType(), CFBoolean::true_value().as_CFType())]);
    if !unsafe { AXIsProcessTrustedWithOptions(opts.as_concrete_TypeRef()) } {
        warn.push(
            "손쉬운 사용 권한이 필요합니다: 시스템 설정 → 개인정보 보호 및 보안 → 손쉬운 사용에서 tileherd를 켜세요.".into(),
        );
    }
    Ok(warn)
}

/// 메인 스레드 이벤트(메뉴 막대, 전역 단축키)를 `d` 동안 처리한다.
pub(crate) fn pump(d: Duration) {
    let Some(mtm) = MainThreadMarker::new() else {
        std::thread::sleep(d);
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let until = NSDate::dateWithTimeIntervalSinceNow(d.as_secs_f64());
    loop {
        let ev = unsafe {
            app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&until), NSDefaultRunLoopMode, true)
        };
        match ev {
            Some(e) => app.sendEvent(&e),
            None => break,
        }
    }
}

/// 권한이 있으면 true. `open`이면 시스템 설정의 손쉬운 사용 화면을 연다.
pub(crate) fn request_permission(open: bool) -> bool {
    let ok = unsafe { AXIsProcessTrusted() };
    if !ok && open {
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn();
    }
    ok
}

pub(crate) fn show_zones(_: &[Label], _: u32) {}

pub fn app_windows() -> Vec<WindowInfo> {
    let z: HashMap<u32, usize> = on_screen().iter().enumerate().map(|(i, w)| (w.0, i)).collect();
    let me = std::process::id() as i32;
    let mut cache = HashMap::new();
    let mut out: Vec<(usize, WindowInfo)> = Vec::new();
    for app in regular_apps() {
        let (pid, exe, class) = app_names(&app);
        if pid == me || pid <= 0 {
            continue;
        }
        let ax = app_element(pid);
        let Some(list) = ax_get(&ax, "AXWindows").and_then(|v| v.downcast::<CFArray>()) else { continue };
        for item in list.iter() {
            let el = unsafe { CFType::wrap_under_get_rule(*item as CFTypeRef) };
            if ax_string(&el, "AXSubrole") != "AXStandardWindow" {
                continue;
            }
            let Some(wid) = window_id(&el) else { continue };
            let minimized = ax_bool(&el, "AXMinimized");
            let title = ax_string(&el, "AXTitle");
            let rect = rect_of(&el);
            let (cx, cy) = rect.center();
            let info = WindowInfo {
                id: wid as WinId,
                title,
                class: class.clone(),
                exe: exe.clone(),
                minimized,
                monitor: monitor_at(cx, cy),
            };
            out.push((z.get(&wid).copied().unwrap_or(usize::MAX), info));
            cache.insert(wid, Win { el, exe: exe.clone(), class: class.clone() });
        }
    }
    CACHE.with(|c| *c.borrow_mut() = cache);
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, w)| w).collect()
}

fn with_win<T>(id: WinId, f: impl FnOnce(&Win) -> T) -> Option<T> {
    let wid = id as u32;
    if !CACHE.with(|c| c.borrow().contains_key(&wid)) {
        app_windows();
    }
    CACHE.with(|c| c.borrow().get(&wid).map(f))
}

fn rect_of(el: &CFType) -> Rect {
    let p: CGPoint = ax_value(el, "AXPosition", AX_POINT).unwrap_or_default();
    let s: CGSize = ax_value(el, "AXSize", AX_SIZE).unwrap_or_default();
    Rect::new(p.x as i32, p.y as i32, (p.x + s.width) as i32, (p.y + s.height) as i32)
}

pub fn info(id: WinId) -> Option<WindowInfo> {
    with_win(id, |w| {
        let rect = rect_of(&w.el);
        let (cx, cy) = rect.center();
        WindowInfo {
            id,
            title: ax_string(&w.el, "AXTitle"),
            class: w.class.clone(),
            exe: w.exe.clone(),
            minimized: ax_bool(&w.el, "AXMinimized"),
            monitor: monitor_at(cx, cy),
        }
    })
}

fn flip(r: CGRect, primary_h: f64) -> Rect {
    let top = primary_h - (r.origin.y + r.size.height);
    Rect::new(r.origin.x as i32, top as i32, (r.origin.x + r.size.width) as i32, (top + r.size.height) as i32)
}

fn mon_id(r: &Rect) -> MonId {
    (((r.left as i64 & 0xFFFF) << 16) | (r.top as i64 & 0xFFFF)) as MonId + 1
}

/// 왼쪽 모니터부터. work는 메뉴 막대와 Dock을 뺀 영역.
pub fn monitors() -> Vec<MonitorInfo> {
    let mut ms: Vec<MonitorInfo> = match MainThreadMarker::new() {
        Some(mtm) => {
            let screens = NSScreen::screens(mtm);
            let Some(primary) = screens.firstObject() else { return Vec::new() };
            let h0 = primary.frame().size.height;
            let cg = |r: objc2_foundation::NSRect| CGRect {
                origin: CGPoint { x: r.origin.x, y: r.origin.y },
                size: CGSize { width: r.size.width, height: r.size.height },
            };
            screens
                .iter()
                .map(|s| {
                    let area = flip(cg(s.frame()), h0);
                    MonitorInfo { id: mon_id(&area), area, work: flip(cg(s.visibleFrame()), h0) }
                })
                .collect()
        }
        // 메인 스레드가 아니면 CoreGraphics로(작업 영역은 알 수 없다)
        None => {
            let mut ids = [0u32; 16];
            let mut n = 0u32;
            unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n) };
            ids[..n as usize]
                .iter()
                .map(|d| {
                    let b = unsafe { CGDisplayBounds(*d) };
                    let area = Rect::new(
                        b.origin.x as i32,
                        b.origin.y as i32,
                        (b.origin.x + b.size.width) as i32,
                        (b.origin.y + b.size.height) as i32,
                    );
                    MonitorInfo { id: mon_id(&area), area, work: area }
                })
                .collect()
        }
    };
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
    with_win(id, |w| rect_of(&w.el)).unwrap_or_default()
}

/// 창을 `target`에 맞춘다. 최소화는 풀고, 전체 화면 창은 건드리지 않는다.
pub fn place(id: WinId, target: Rect) {
    with_win(id, |w| {
        if ax_bool(&w.el, "AXFullScreen") {
            return;
        }
        if ax_bool(&w.el, "AXMinimized") {
            ax_set(&w.el, "AXMinimized", &CFBoolean::false_value().as_CFType());
        }
        let pos = CGPoint { x: target.left as f64, y: target.top as f64 };
        let size = CGSize { width: target.width() as f64, height: target.height() as f64 };
        // 화면 경계에 걸려 크기가 잘리지 않도록 크기 → 위치 → 크기 순서로 맞춘다(Rectangle과 같은 방식).
        ax_set(&w.el, "AXSize", &ax_make(AX_SIZE, &size));
        ax_set(&w.el, "AXPosition", &ax_make(AX_POINT, &pos));
        ax_set(&w.el, "AXSize", &ax_make(AX_SIZE, &size));
    });
}

pub fn foreground() -> WinId {
    let ws = NSWorkspace::sharedWorkspace();
    let Some(app) = ws.frontmostApplication() else { return 0 };
    let (pid, exe, class) = app_names(&app);
    let Some(el) = ax_get(&app_element(pid), "AXFocusedWindow") else { return 0 };
    let Some(wid) = window_id(&el) else { return 0 };
    CACHE.with(|c| c.borrow_mut().insert(wid, Win { el, exe, class }));
    wid as WinId
}

pub fn cursor() -> (i32, i32) {
    unsafe {
        let ev = CGEventCreate(std::ptr::null());
        if ev.is_null() {
            return (0, 0);
        }
        let ev = CFType::wrap_under_create_rule(ev);
        let p = CGEventGetLocation(ev.as_CFTypeRef());
        (p.x as i32, p.y as i32)
    }
}

/// 창이 열리고 닫히거나, 최소화되거나, 옮겨졌는지 싸게 알아보는 값(AX를 부르지 않는다)
pub(crate) fn change_token() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (n, pid, b) in on_screen() {
        (n, pid, b.map(|v| v / 40)).hash(&mut h);
    }
    for m in monitors() {
        (m.work.left, m.work.top, m.work.right, m.work.bottom).hash(&mut h);
    }
    h.finish()
}

const AGENT: &str = "io.github.baem1n.tileherd";

fn agent_file() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| ".".into());
    home.join(format!("Library/LaunchAgents/{AGENT}.plist"))
}

pub fn startup_enabled() -> bool {
    agent_file().exists()
}

pub fn set_startup(on: bool) {
    let f = agent_file();
    if !on {
        let _ = std::fs::remove_file(f);
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let esc = exe.display().to_string().replace('&', "&amp;").replace('<', "&lt;");
    let text = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{AGENT}</string>
  <key>ProgramArguments</key><array><string>{esc}</string></array>
  <key>RunAtLoad</key><true/>
  <key>LimitLoadToSessionType</key><string>Aqua</string>
  <key>ProcessType</key><string>Interactive</string>
</dict>
</plist>
"#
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
