//! 똑청 디자인 시스템(DDOK Base) 다크 테마 토큰을 egui에 입힌다.

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const BG: Color32 = hex(0x07090E);
pub const PANEL: Color32 = hex(0x0D1017);
pub const PANEL2: Color32 = hex(0x151A25);
pub const LINE: Color32 = hex(0x1F2533);
pub const LINE2: Color32 = hex(0x2E3648);
pub const LINE_STRONG: Color32 = hex(0x677089);
pub const TEXT: Color32 = hex(0xECEFF5);
pub const MUTED: Color32 = hex(0x98A1B5);
pub const ACCENT: Color32 = hex(0x9DB8FF);
pub const ACCENT_FILL: Color32 = hex(0x7FA0FA);
pub const WARN: Color32 = hex(0xFFB454);
pub const WARN_BG: Color32 = hex(0x2A2015);
pub const ON_ACCENT: Color32 = hex(0x07090E);
/// 목록 행에 올렸을 때(panel과 panel-2 사이)
pub const HOVER: Color32 = hex(0x11151E);
/// 작은 레이아웃 그림의 보조 칸
pub const ACCENT_DIM: Color32 = hex(0x4B5F94);
pub const OK: Color32 = hex(0x6FD3A2);

/// 한글이 나오는 시스템 글꼴을 찾는다. IBM Plex Sans KR을 먼저 쓴다.
fn korean_font() -> Option<Vec<u8>> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(std::path::Path::new(&l).join("Microsoft/Windows/Fonts"));
        }
        dirs.push("C:/Windows/Fonts".into());
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(h) = std::env::var_os("HOME") {
            dirs.push(std::path::Path::new(&h).join("Library/Fonts"));
        }
        dirs.push("/Library/Fonts".into());
        dirs.push("/System/Library/Fonts".into());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(h) = std::env::var_os("HOME") {
            dirs.push(std::path::Path::new(&h).join(".local/share/fonts"));
        }
        dirs.push("/usr/share/fonts".into());
    }
    let wanted = [
        "IBMPlexSansKR-Regular.ttf",
        "IBMPlexSansKR-Regular.otf",
        "malgun.ttf",
        "AppleSDGothicNeo.ttc",
        "NotoSansCJK-Regular.ttc",
        "NotoSansKR-Regular.otf",
        "NanumGothic.ttf",
    ];
    for name in wanted {
        for d in &dirs {
            if let Some(bytes) = find_file(d, name, 3) {
                return Some(bytes);
            }
        }
    }
    None
}

fn find_file(dir: &std::path::Path, name: &str, depth: u32) -> Option<Vec<u8>> {
    let direct = dir.join(name);
    if direct.is_file() {
        return std::fs::read(direct).ok();
    }
    if depth == 0 {
        return None;
    }
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        if e.file_type().ok()?.is_dir() {
            if let Some(b) = find_file(&e.path(), name, depth - 1) {
                return Some(b);
            }
        }
    }
    None
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Some(bytes) = korean_font() {
        fonts.font_data.insert("kr".into(), Arc::new(FontData::from_owned(bytes)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "kr".into());
        fonts.families.entry(FontFamily::Monospace).or_default().push("kr".into());
    }
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.faint_bg_color = PANEL2;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARN;
    v.selection.bg_fill = PANEL2;
    v.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, LINE);
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.inactive.weak_bg_fill = PANEL2;
    v.widgets.inactive.bg_fill = PANEL2;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, LINE2);
    v.widgets.hovered.weak_bg_fill = LINE2;
    v.widgets.hovered.bg_fill = LINE2;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, LINE_STRONG);
    v.widgets.active.weak_bg_fill = ACCENT_FILL;
    v.widgets.active.bg_fill = ACCENT_FILL;
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        for (style, size) in [
            (egui::TextStyle::Body, 14.0),
            (egui::TextStyle::Button, 14.0),
            (egui::TextStyle::Heading, 20.0),
            (egui::TextStyle::Small, 12.0),
            (egui::TextStyle::Monospace, 13.0),
        ] {
            if let Some(f) = s.text_styles.get_mut(&style) {
                f.size = size;
            }
        }
    });
}
