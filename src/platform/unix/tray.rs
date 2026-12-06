//! 트레이(macOS 메뉴 막대, Linux StatusNotifierItem) 메뉴

use crate::core::hotkey::{Action, Combo};
use tray_icon::menu::{CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub struct State {
    pub layouts: Vec<String>,
    pub current: usize,
    pub auto: bool,
    pub startup: bool,
    pub keys: Vec<(Action, Combo)>,
    /// 권한이 없어 창을 못 옮기는 상태(macOS 손쉬운 사용)
    pub permission_missing: bool,
}

pub enum Cmd {
    Run(Action),
    Layout(usize),
    Startup,
    Permission,
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
}

fn label(s: &State, text: &str, a: Action) -> String {
    match s.keys.iter().find(|(x, _)| *x == a) {
        Some((_, c)) => format!("{text}    {c}"),
        None => text.to_string(),
    }
}

fn build(s: &State) -> Menu {
    let menu = Menu::new();
    let item = |id: &str, text: String| MenuItem::with_id(id, text, true, None);
    let sep = PredefinedMenuItem::separator();

    let layout_items: Vec<CheckMenuItem> = s
        .layouts
        .iter()
        .enumerate()
        .map(|(i, n)| CheckMenuItem::with_id(format!("layout:{i}"), n, true, i == s.current, None))
        .collect();
    let refs: Vec<&dyn IsMenuItem> = layout_items.iter().map(|i| i as &dyn IsMenuItem).collect();
    let sub = Submenu::with_items("레이아웃", true, &refs).expect("submenu");

    let mut items: Vec<Box<dyn IsMenuItem>> = Vec::new();
    if s.permission_missing {
        items.push(Box::new(item("permission", "⚠ 손쉬운 사용 권한 주기…".into())));
        items.push(Box::new(PredefinedMenuItem::separator()));
    }
    items.push(Box::new(item("arrange", label(s, "지금 정렬", Action::Arrange))));
    items.push(Box::new(sub));
    items.push(Box::new(CheckMenuItem::with_id("auto", label(s, "자동 정렬", Action::ToggleAuto), true, s.auto, None)));
    items.push(Box::new(sep));
    items.push(Box::new(item("settings", label(s, "설정…", Action::OpenSettings))));
    items.push(Box::new(item("reload", label(s, "설정 다시 읽기", Action::Reload))));
    items.push(Box::new(CheckMenuItem::with_id("startup", "로그인할 때 실행", true, s.startup, None)));
    items.push(Box::new(PredefinedMenuItem::separator()));
    items.push(Box::new(item("quit", "종료".into())));
    for i in &items {
        let _ = menu.append(i.as_ref());
    }
    menu
}

fn icon() -> Icon {
    const S: usize = 32;
    // macOS는 메뉴 막대 색에 맞추는 template(검정+투명), Linux는 강조색
    let rgb = if cfg!(target_os = "macos") { [0, 0, 0] } else { [0x9D, 0xB8, 0xFF] };
    Icon::from_rgba(super::icon_rgba(S, rgb), S as u32, S as u32).expect("icon")
}

impl Tray {
    pub fn new(s: &State) -> Result<Tray, String> {
        let b = TrayIconBuilder::new().with_menu(Box::new(build(s)));
        #[cfg(target_os = "macos")]
        let b = b.with_icon_templated(icon());
        #[cfg(not(target_os = "macos"))]
        let b = b.with_icon(icon());
        let icon = b
            .with_tooltip("tileherd")
            .with_title(if cfg!(target_os = "macos") { "" } else { "tileherd" })
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Tray { icon })
    }

    pub fn update(&self, s: &State) {
        self.icon.set_menu(Some(Box::new(build(s))));
    }
}

pub fn poll() -> Vec<Cmd> {
    let mut out = Vec::new();
    while let Ok(e) = MenuEvent::receiver().try_recv() {
        let id = e.id().0.as_str();
        let cmd = match id {
            "arrange" => Cmd::Run(Action::Arrange),
            "auto" => Cmd::Run(Action::ToggleAuto),
            "settings" => Cmd::Run(Action::OpenSettings),
            "reload" => Cmd::Run(Action::Reload),
            "startup" => Cmd::Startup,
            "permission" => Cmd::Permission,
            "quit" => Cmd::Quit,
            _ => match id.strip_prefix("layout:").and_then(|n| n.parse().ok()) {
                Some(n) => Cmd::Layout(n),
                None => continue,
            },
        };
        out.push(cmd);
    }
    out
}
