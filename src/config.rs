use serde::Deserialize;
use std::path::PathBuf;

/// 처음 실행할 때 설정 폴더에 써 두는 기본 설정.
pub const DEFAULT_CONFIG: &str = r#"# winpane 설정
# 바꾼 뒤 트레이 메뉴의 '설정 다시 읽기' 또는 Ctrl+Alt+R

# 창 사이와 화면 가장자리 간격(px)
gap = 8

# 처음 쓸 레이아웃 이름 (아래 [[layouts]]의 name)
default_layout = "자동"

# 단축키 조합: ctrl, alt, shift, win을 +로 잇는다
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

# 관리 대상 앱. exe는 실행 파일 이름(대소문자 무시), title은 창 제목에 들어간 글자.
# 둘 다 적으면 둘 다 맞아야 한다. zone = 번호(1부터)를 적으면 그 칸에 고정한다.
# 어떤 이름인지 모르면 터미널에서  winpane list
[[apps]]
exe = "WindowsTerminal.exe"

[[apps]]
exe = "pwsh.exe"

[[apps]]
exe = "powershell.exe"

[[apps]]
exe = "claude.exe"

[[apps]]
exe = "ChatGPT.exe"

[[apps]]
exe = "Gemini.exe"

[[apps]]
exe = "Codex.exe"

# 브라우저로 여는 경우 예시
# [[apps]]
# exe = "chrome.exe"
# title = "Gemini"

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

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub gap: i32,
    pub default_layout: String,
    pub modifier: String,
    pub auto_arrange: bool,
    pub include_minimized: bool,
    pub terminal_font: TermFont,
    pub apps: Vec<AppRule>,
    pub layouts: Vec<Layout>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct TermFont {
    pub enabled: bool,
    pub exe: String,
    pub columns: i32,
    pub min: i32,
    pub max: i32,
    pub base: Option<i32>,
}

impl Default for TermFont {
    fn default() -> Self {
        TermFont { enabled: true, exe: "WindowsTerminal.exe".into(), columns: 65, min: 10, max: 16, base: None }
    }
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
            apps: Vec::new(),
            layouts: Vec::new(),
        }
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AppRule {
    pub exe: Option<String>,
    pub title: Option<String>,
    pub class: Option<String>,
    /// 1부터 세는 고정 칸 번호
    pub zone: Option<usize>,
}

impl AppRule {
    pub fn matches(&self, exe: &str, title: &str, class: &str) -> bool {
        if self.exe.is_none() && self.title.is_none() && self.class.is_none() {
            return false;
        }
        if let Some(e) = &self.exe {
            if !e.eq_ignore_ascii_case(exe) {
                return false;
            }
        }
        if let Some(t) = &self.title {
            if !title.to_lowercase().contains(&t.to_lowercase()) {
                return false;
            }
        }
        if let Some(c) = &self.class {
            if !c.eq_ignore_ascii_case(class) {
                return false;
            }
        }
        true
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Layout {
    pub name: String,
    pub auto: bool,
    pub grid: Option<[usize; 2]>,
    pub zones: Option<Vec<[f64; 4]>>,
}

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("winpane")
}

pub fn path() -> PathBuf {
    dir().join("config.toml")
}

/// 설정을 읽는다. 파일이 없으면 기본 설정을 만든다.
pub fn load() -> Result<Config, String> {
    let p = path();
    if !p.exists() {
        std::fs::create_dir_all(dir()).map_err(|e| format!("설정 폴더를 만들 수 없음: {e}"))?;
        std::fs::write(&p, DEFAULT_CONFIG).map_err(|e| format!("기본 설정을 쓸 수 없음: {e}"))?;
    }
    let text = std::fs::read_to_string(&p).map_err(|e| format!("{} 읽기 실패: {e}", p.display()))?;
    let mut cfg: Config = toml::from_str(&text).map_err(|e| format!("{} 형식 오류: {e}", p.display()))?;
    if cfg.layouts.is_empty() {
        cfg.layouts.push(Layout { name: "자동".into(), auto: true, ..Default::default() });
    }
    cfg.gap = cfg.gap.clamp(0, 200);
    Ok(cfg)
}
