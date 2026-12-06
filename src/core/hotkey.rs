//! 동작과 단축키 조합

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Arrange,
    NextLayout,
    PrevLayout,
    /// 0부터 센 칸 번호
    ToZone(usize),
    SwapNext,
    SwapPrev,
    SwapMaster,
    NextMonitor,
    Release,
    ShowZones,
    ToggleAuto,
    FontUp,
    FontDown,
    FontReset,
    Reload,
    OpenSettings,
}

/// 설정 파일 키, 화면 이름, 기본 키(수식키 뒤에 붙는 부분)
pub struct ActionDef {
    pub action: Action,
    pub id: &'static str,
    pub label: &'static str,
    pub key: &'static str,
    pub shift: bool,
}

const fn def(action: Action, id: &'static str, label: &'static str, key: &'static str) -> ActionDef {
    ActionDef { action, id, label, key, shift: false }
}

pub const ACTIONS: &[ActionDef] = &[
    def(Action::Arrange, "arrange", "지금 정렬", "A"),
    def(Action::NextLayout, "next_layout", "다음 레이아웃", "L"),
    ActionDef { action: Action::PrevLayout, id: "prev_layout", label: "이전 레이아웃", key: "L", shift: true },
    def(Action::SwapNext, "swap_next", "다음 칸과 자리 바꾸기", "Right"),
    def(Action::SwapPrev, "swap_prev", "이전 칸과 자리 바꾸기", "Left"),
    def(Action::SwapMaster, "swap_master", "1번 칸(주 화면)으로", "Enter"),
    def(Action::NextMonitor, "next_monitor", "다음 모니터로", "M"),
    def(Action::Release, "release", "관리에서 빼기", "X"),
    def(Action::ShowZones, "show_zones", "칸 번호 보기", "Space"),
    def(Action::ToggleAuto, "toggle_auto", "자동 정렬 켜기/끄기", "T"),
    def(Action::FontUp, "font_up", "터미널 글꼴 키우기", "="),
    def(Action::FontDown, "font_down", "터미널 글꼴 줄이기", "-"),
    def(Action::FontReset, "font_reset", "터미널 글꼴 원래대로", "0"),
    def(Action::Reload, "reload", "설정 다시 읽기", "R"),
    def(Action::OpenSettings, "open_settings", "설정 창 열기", "S"),
    def(Action::ToZone(0), "zone_1", "1번 칸으로", "1"),
    def(Action::ToZone(1), "zone_2", "2번 칸으로", "2"),
    def(Action::ToZone(2), "zone_3", "3번 칸으로", "3"),
    def(Action::ToZone(3), "zone_4", "4번 칸으로", "4"),
    def(Action::ToZone(4), "zone_5", "5번 칸으로", "5"),
    def(Action::ToZone(5), "zone_6", "6번 칸으로", "6"),
    def(Action::ToZone(6), "zone_7", "7번 칸으로", "7"),
    def(Action::ToZone(7), "zone_8", "8번 칸으로", "8"),
    def(Action::ToZone(8), "zone_9", "9번 칸으로", "9"),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Windows 키, macOS에서는 Command
    pub win: bool,
    pub key: String,
}

/// 쓸 수 있는 키 이름
pub const KEYS: &[&str] = &[
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V",
    "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "Left", "Right", "Up", "Down", "Enter",
    "Space", "Tab", "Backspace", "Delete", "Insert", "Home", "End", "PageUp", "PageDown", "Escape", "=", "-", "[",
    "]", ";", "'", ",", ".", "/", "\\", "`", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11",
    "F12",
];

pub fn normalize_key(k: &str) -> Option<String> {
    let k = k.trim();
    let alias = match k.to_lowercase().as_str() {
        "return" => "Enter",
        "esc" => "Escape",
        "del" => "Delete",
        "ins" => "Insert",
        "pgup" => "PageUp",
        "pgdn" => "PageDown",
        "plus" | "equal" | "equals" => "=",
        "minus" => "-",
        "comma" => ",",
        "period" => ".",
        "slash" => "/",
        "backslash" => "\\",
        "backtick" => "`",
        "quote" => "'",
        "semicolon" => ";",
        "openbracket" => "[",
        "closebracket" => "]",
        "arrowleft" => "Left",
        "arrowright" => "Right",
        "arrowup" => "Up",
        "arrowdown" => "Down",
        _ => "",
    };
    if !alias.is_empty() {
        return Some(alias.to_string());
    }
    KEYS.iter().find(|n| n.eq_ignore_ascii_case(k)).map(|n| n.to_string())
}

impl Combo {
    /// "ctrl+alt+a", "Ctrl+Alt+Shift+Left", "win+=" 같은 글을 읽는다. 빈 글은 None(끔).
    pub fn parse(s: &str) -> Option<Combo> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        // 마지막 '+'가 키 자체일 수 있다("ctrl+alt++"는 쓰지 않고 "=" 사용)
        let parts: Vec<&str> = s.split('+').collect();
        let (mods, key) = parts.split_at(parts.len() - 1);
        let mut c = Combo { key: normalize_key(key[0])?, ..Default::default() };
        for m in mods {
            match m.trim().to_lowercase().as_str() {
                "ctrl" | "control" => c.ctrl = true,
                "alt" | "option" | "opt" => c.alt = true,
                "shift" => c.shift = true,
                "win" | "super" | "meta" | "cmd" | "command" => c.win = true,
                _ => return None,
            }
        }
        Some(c)
    }

}

/// 화면에 보일 수식키 이름: Windows 키는 macOS에서 Command, Linux에서 Super
#[cfg(target_os = "macos")]
pub const WIN_NAME: &str = "Cmd";
#[cfg(target_os = "macos")]
pub const ALT_NAME: &str = "Option";
#[cfg(windows)]
pub const WIN_NAME: &str = "Win";
#[cfg(not(any(windows, target_os = "macos")))]
pub const WIN_NAME: &str = "Super";
#[cfg(not(target_os = "macos"))]
pub const ALT_NAME: &str = "Alt";

impl std::fmt::Display for Combo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push(ALT_NAME);
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.win {
            parts.push(WIN_NAME);
        }
        parts.push(&self.key);
        write!(f, "{}", parts.join("+"))
    }
}

/// 수식키 조합(예: "ctrl+alt")으로 만든 기본 단축키
pub fn defaults(modifier: &str) -> BTreeMap<String, String> {
    ACTIONS
        .iter()
        .map(|d| {
            let shift = if d.shift { "+shift" } else { "" };
            (d.id.to_string(), format!("{modifier}{shift}+{}", d.key).to_lowercase())
        })
        .collect()
}

/// 기본값 위에 사용자가 고친 것을 덮어쓴 실제 단축키 목록(꺼진 것 제외)
pub fn effective(modifier: &str, user: &BTreeMap<String, String>) -> Vec<(Action, Combo)> {
    let mut map = defaults(modifier);
    for (k, v) in user {
        map.insert(k.clone(), v.clone());
    }
    ACTIONS
        .iter()
        .filter_map(|d| map.get(d.id).and_then(|s| Combo::parse(s)).map(|c| (d.action, c)))
        .collect()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_print() {
        let c = Combo::parse("ctrl+alt+shift+left").unwrap();
        assert!(c.ctrl && c.alt && c.shift && !c.win);
        assert_eq!(c.to_string(), format!("Ctrl+{ALT_NAME}+Shift+Left"));
        assert_eq!(Combo::parse("Ctrl+Alt+=").unwrap().key, "=");
        assert_eq!(Combo::parse("cmd+opt+plus").unwrap().to_string(), format!("{ALT_NAME}+{WIN_NAME}+="));
        assert!(Combo::parse("").is_none());
        assert!(Combo::parse("hyper+a").is_none());
    }

    #[test]
    fn user_overrides_and_disables() {
        let mut u = BTreeMap::new();
        u.insert("arrange".to_string(), "win+shift+a".to_string());
        u.insert("release".to_string(), String::new());
        let e = effective("ctrl+alt", &u);
        let arrange = e.iter().find(|(a, _)| *a == Action::Arrange).unwrap();
        assert!(arrange.1.win && arrange.1.shift && !arrange.1.ctrl);
        assert!(!e.iter().any(|(a, _)| *a == Action::Release));
        let prev = e.iter().find(|(a, _)| *a == Action::PrevLayout).unwrap();
        assert!(prev.1.shift && prev.1.ctrl);
    }
}

/// 동작마다 지금 정해진 조합(꺼짐은 None). ACTIONS 순서.
pub fn assigned(modifier: &str, user: &BTreeMap<String, String>) -> Vec<(&'static str, Option<Combo>)> {
    let defaults = defaults(modifier);
    ACTIONS
        .iter()
        .map(|d| {
            let s = user.get(d.id).or_else(|| defaults.get(d.id)).cloned().unwrap_or_default();
            (d.id, Combo::parse(&s))
        })
        .collect()
}

/// 같은 조합을 둘 이상이 쓰는 동작 id 묶음
pub fn duplicates(list: &[(&'static str, Option<Combo>)]) -> Vec<Vec<&'static str>> {
    let mut out: Vec<Vec<&'static str>> = Vec::new();
    for (i, (_, a)) in list.iter().enumerate() {
        let Some(a) = a else { continue };
        if list[..i].iter().any(|(_, b)| b.as_ref() == Some(a)) {
            continue;
        }
        let same: Vec<&'static str> = list.iter().filter(|(_, b)| b.as_ref() == Some(a)).map(|(id, _)| *id).collect();
        if same.len() > 1 {
            out.push(same);
        }
    }
    out
}

pub fn label(id: &str) -> &'static str {
    ACTIONS.iter().find(|d| d.id == id).map(|d| d.label).unwrap_or("")
}

#[cfg(test)]
mod dup_tests {
    use super::*;

    #[test]
    fn finds_duplicates_once() {
        let mut u = BTreeMap::new();
        u.insert("release".to_string(), "ctrl+alt+a".to_string());
        u.insert("reload".to_string(), "ctrl+alt+a".to_string());
        let list = assigned("ctrl+alt", &u);
        let d = duplicates(&list);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0], vec!["arrange", "release", "reload"]);
        assert!(duplicates(&assigned("ctrl+alt", &BTreeMap::new())).is_empty());
    }
}
