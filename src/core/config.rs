use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// 기본 설정 틀. @APPS@ 자리에 운영체제별 앱이 들어간다.
const DEFAULT_TEMPLATE: &str = r#"# tileherd 설정 — 설정 창(트레이 메뉴 '설정…')에서 고쳐도 되고 이 파일을 직접 고쳐도 된다.
# 직접 고친 뒤에는 트레이 메뉴의 '설정 다시 읽기' 또는 Ctrl+Alt+R

# 창 사이와 화면 가장자리 간격(px)
gap = 8

# 처음 쓸 레이아웃 이름 (아래 [[layouts]]의 name)
default_layout = "자동"

# 기본 단축키의 수식키 조합: ctrl, alt, shift, win을 +로 잇는다
modifier = "ctrl+alt"

# 관리 대상 창이 열리거나 닫히거나 최소화되면 남은 창을 다시 채운다
auto_arrange = true

# 최소화된 창도 배치에 넣을지(넣으면 복원된다)
include_minimized = false

# Windows Terminal 글꼴을 칸 폭에 맞춰 창마다 바꾼다
[terminal_font]
enabled = true
columns = 65   # 칸 폭에 들어갈 글자 수 (줄이면 글꼴이 커진다)
min = 10
max = 16       # 보통 터미널 기본 크기와 같게
# base = 16    # 터미널 기본 크기. 비우면 터미널 설정에서 읽는다

# 단축키를 바꾸려면 여기에 적는다. 빈 글("")은 끈다. 적지 않은 동작은 modifier + 기본 키.
[hotkeys]
# arrange = "ctrl+alt+a"
# swap_next = "ctrl+alt+right"

# 관리 대상 앱. exe는 실행 파일 이름(대소문자 무시), title은 창 제목에 들어간 글자.
# 둘 다 적으면 둘 다 맞아야 한다. zone = 번호(1부터)를 적으면 그 칸에 고정한다.
@APPS@
# 레이아웃
#  auto = true          창 개수에 맞춰 줄과 칸을 정한다 (세로 모니터는 가로세로를 바꾼다)
#  grid = [열, 행]      같은 크기 칸
#  zones = [[x, y, 너비, 높이], ...]   화면 대비 비율(0~1)로 직접 나눈다
[[layouts]]
name = "자동"
auto = true

[[layouts]]
name = "3열"
grid = [3, 1]

[[layouts]]
name = "2x2"
grid = [2, 2]

[[layouts]]
name = "3x2"
grid = [3, 2]

[[layouts]]
name = "주 화면 + 오른쪽 2"
zones = [[0, 0, 0.5, 1], [0.5, 0, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]]

[[layouts]]
name = "주 화면 + 오른쪽 4"
zones = [[0, 0, 0.5, 1], [0.5, 0, 0.25, 0.5], [0.75, 0, 0.25, 0.5], [0.5, 0.5, 0.25, 0.5], [0.75, 0.5, 0.25, 0.5]]

[[layouts]]
name = "가운데 넓게"
zones = [[0, 0, 0.25, 1], [0.25, 0, 0.5, 1], [0.75, 0, 0.25, 1]]
"#;

/// 운영체제마다 처음 관리할 앱(실행 파일 이름)
#[cfg(windows)]
const DEFAULT_APPS: &[&str] = &["WindowsTerminal.exe", "pwsh.exe", "powershell.exe", "claude.exe", "ChatGPT.exe", "Gemini.exe", "Codex.exe"];
#[cfg(target_os = "macos")]
const DEFAULT_APPS: &[&str] = &["Terminal", "iTerm2", "ghostty", "wezterm-gui", "kitty", "alacritty", "Warp", "Claude", "ChatGPT", "Codex"];
#[cfg(not(any(windows, target_os = "macos")))]
const DEFAULT_APPS: &[&str] = &[
    "gnome-terminal-server", "ptyxis", "konsole", "kitty", "alacritty", "wezterm-gui", "ghostty", "xfce4-terminal", "tilix", "warp",
];

/// 처음 실행할 때 설정 폴더에 써 두는 기본 설정
pub fn default_text() -> String {
    let apps: String = DEFAULT_APPS.iter().map(|e| format!("[[apps]]\nexe = \"{e}\"\n\n")).collect();
    DEFAULT_TEMPLATE.replace("@APPS@", &apps)
}

/// 직렬화할 때 값 → 표 순서가 되도록 필드 순서를 지킨다.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub gap: i32,
    pub default_layout: String,
    pub modifier: String,
    pub auto_arrange: bool,
    pub include_minimized: bool,
    pub terminal_font: TermFont,
    pub hotkeys: BTreeMap<String, String>,
    pub apps: Vec<AppRule>,
    pub layouts: Vec<Layout>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            gap: 8,
            default_layout: "자동".into(),
            modifier: "ctrl+alt".into(),
            auto_arrange: true,
            include_minimized: false,
            terminal_font: TermFont::default(),
            hotkeys: BTreeMap::new(),
            apps: Vec::new(),
            layouts: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct TermFont {
    pub enabled: bool,
    pub exe: String,
    pub columns: i32,
    pub min: i32,
    pub max: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<i32>,
}

impl Default for TermFont {
    fn default() -> Self {
        TermFont { enabled: true, exe: "WindowsTerminal.exe".into(), columns: 65, min: 10, max: 16, base: None }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct AppRule {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// 1부터 세는 고정 칸 번호
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone: Option<usize>,
}

impl AppRule {
    pub fn matches(&self, exe: &str, title: &str, class: &str) -> bool {
        let set = |o: &Option<String>| o.as_deref().is_some_and(|s| !s.is_empty());
        if !set(&self.exe) && !set(&self.title) && !set(&self.class) {
            return false;
        }
        if let Some(e) = self.exe.as_deref().filter(|s| !s.is_empty()) {
            if !e.eq_ignore_ascii_case(exe) {
                return false;
            }
        }
        if let Some(t) = self.title.as_deref().filter(|s| !s.is_empty()) {
            if !title.to_lowercase().contains(&t.to_lowercase()) {
                return false;
            }
        }
        if let Some(c) = self.class.as_deref().filter(|s| !s.is_empty()) {
            if !c.eq_ignore_ascii_case(class) {
                return false;
            }
        }
        true
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Layout {
    pub name: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<[usize; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zones: Option<Vec<[f64; 4]>>,
}

pub fn dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.unwrap_or_else(|| PathBuf::from(".")).join("tileherd")
}

pub fn path() -> PathBuf {
    dir().join("config.toml")
}

fn fix(mut cfg: Config) -> Config {
    if cfg.layouts.is_empty() {
        cfg.layouts.push(Layout { name: "자동".into(), auto: true, ..Default::default() });
    }
    cfg.gap = cfg.gap.clamp(0, 200);
    cfg
}

pub fn parse(text: &str) -> Result<Config, String> {
    toml::from_str::<Config>(text).map(fix).map_err(|e| e.to_string())
}

/// 설정을 읽는다. 파일이 없으면 기본 설정을 만든다.
pub fn load() -> Result<Config, String> {
    let p = path();
    if !p.exists() {
        std::fs::create_dir_all(dir()).map_err(|e| format!("설정 폴더를 만들 수 없음: {e}"))?;
        std::fs::write(&p, default_text()).map_err(|e| format!("기본 설정을 쓸 수 없음: {e}"))?;
    }
    let text = std::fs::read_to_string(&p).map_err(|e| format!("{} 읽기 실패: {e}", p.display()))?;
    parse(&text).map_err(|e| format!("{} 형식 오류: {e}", p.display()))
}

/// 설정 창에서 저장. 주석은 맨 위 안내만 남는다.
pub fn save(cfg: &Config) -> Result<(), String> {
    let body = toml::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let text = format!(
        "# tileherd 설정 — 설정 창에서 저장함. 항목 설명은 README 참고.\n# 단축키의 빈 글(\"\")은 그 동작을 끈다.\n\n{body}"
    );
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    let tmp = path().with_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path()).map_err(|e| e.to_string())
}

pub fn default_config() -> Config {
    parse(&default_text()).expect("기본 설정은 항상 읽힌다")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_parses_and_roundtrips() {
        let c = default_config();
        assert!(c.apps.len() >= 5);
        assert_eq!(c.layouts[0].name, "자동");
        let text = toml::to_string_pretty(&c).unwrap();
        let back = parse(&text).unwrap();
        assert_eq!(back.layouts, c.layouts);
        assert_eq!(back.apps, c.apps);
        assert_eq!(back.terminal_font.columns, 65);
    }
}
