//! 설정 창(egui). 관리할 앱, 레이아웃, 단축키, 일반 설정을 고치고 저장하면 상주 프로그램이 다시 읽는다.

mod theme;

use crate::core::config::{self, AppRule, Config, Layout};
use crate::core::hotkey::{self, Combo};
use crate::core::{layout, Rect, WindowInfo};
use crate::platform::{self, DaemonMsg};
use eframe::egui::{self, RichText, Sense, Stroke, StrokeKind};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Apps,
    Layouts,
    Hotkeys,
    General,
}

/// 관리할 앱 입력칸의 예시(실행 파일 이름)
#[cfg(windows)]
const EXE_HINT: &str = "예: WindowsTerminal.exe";
#[cfg(target_os = "macos")]
const EXE_HINT: &str = "예: iTerm2";
#[cfg(not(any(windows, target_os = "macos")))]
const EXE_HINT: &str = "예: gnome-terminal-server";

const PAGES: [(Page, &str, &str); 4] = [
    (Page::Apps, "관리할 앱", "자동으로 배치할 창"),
    (Page::Layouts, "레이아웃", "화면 나누는 방식"),
    (Page::Hotkeys, "단축키", "동작별 키 조합"),
    (Page::General, "일반", "간격·자동 정렬·글꼴"),
];

/// 단축키 화면 묶음
const GROUPS: &[(&str, &[&str])] = &[
    ("배치", &["arrange", "toggle_auto", "show_zones", "release"]),
    ("레이아웃", &["next_layout", "prev_layout"]),
    ("창 옮기기", &["swap_master", "swap_next", "swap_prev", "next_monitor"]),
    ("번호 칸으로", &["zone_1", "zone_2", "zone_3", "zone_4", "zone_5", "zone_6", "zone_7", "zone_8", "zone_9"]),
    ("터미널 글꼴", &["font_up", "font_down", "font_reset"]),
    ("프로그램", &["open_settings", "reload"]),
];

/// 입력한 조합이 다른 동작과 겹칠 때 사용자에게 묻는다.
struct Clash {
    id: &'static str,
    combo: Combo,
    other: &'static str,
}

struct SettingsApp {
    cfg: Config,
    saved: Config,
    page: Page,
    status: String,
    windows: Vec<WindowInfo>,
    layout_sel: usize,
    preview_n: usize,
    /// 키 입력을 기다리는 동작 id
    capturing: Option<&'static str>,
    capture_win: bool,
    clash: Option<Clash>,
    /// 조합 글 → 다른 프로그램이 쓰지 않으면 true
    external: HashMap<String, bool>,
    external_stale: bool,
    startup: bool,
}

pub fn run(page: Option<&str>) {
    let page = match page {
        Some("layouts") => Page::Layouts,
        Some("hotkeys") => Page::Hotkeys,
        Some("general") => Page::General,
        _ => Page::Apps,
    };
    let cfg = config::load().unwrap_or_else(|e| {
        eprintln!("{e}");
        config::default_config()
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("tileherd 설정")
            .with_inner_size([1040.0, 720.0])
            .with_min_inner_size([820.0, 560.0]),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "tileherd 설정",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(SettingsApp {
                saved: cfg.clone(),
                cfg,
                page,
                status: String::new(),
                windows: platform::app_windows(),
                layout_sel: 0,
                preview_n: 5,
                capturing: None,
                capture_win: false,
                clash: None,
                external: HashMap::new(),
                external_stale: true,
                startup: platform::startup_enabled(),
            }))
        }),
    );
    platform::notify_daemon(DaemonMsg::ResumeHotkeys);
}

// ---------- 작은 그리기 도구 ----------

fn header(ui: &mut egui::Ui, title: &str, desc: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(title).size(22.0).strong());
    ui.label(RichText::new(desc).color(theme::MUTED));
    ui.add_space(14.0);
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).size(13.0).color(theme::MUTED).strong());
    ui.add_space(2.0);
}

fn tag(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    egui::Frame::new()
        .fill(theme::PANEL2)
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| ui.label(RichText::new(text).size(12.0).color(color)));
}

fn opt_text(ui: &mut egui::Ui, v: &mut Option<String>, hint: &str, width: f32) {
    let mut s = v.clone().unwrap_or_default();
    if ui.add_sized([width, 28.0], egui::TextEdit::singleline(&mut s).hint_text(hint)).changed() {
        *v = if s.trim().is_empty() { None } else { Some(s) };
    }
}

fn primary(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    let rt = RichText::new(text).strong().color(if enabled { theme::ON_ACCENT } else { theme::MUTED });
    let fill = if enabled { theme::ACCENT_FILL } else { theme::PANEL2 };
    ui.add_enabled(enabled, egui::Button::new(rt).fill(fill).min_size(egui::vec2(88.0, 32.0)))
}

/// 레이아웃 칸을 `r` 안에 그린다. `numbers`가 거짓이면 작은 그림(목록용).
fn draw_layout(painter: &egui::Painter, r: egui::Rect, l: &Layout, n: usize, gap: i32, numbers: bool) {
    painter.rect_filled(r, 4.0, theme::BG);
    painter.rect_stroke(r, 4.0, Stroke::new(1.0, theme::LINE2), StrokeKind::Inside);
    let screen = Rect::new(0, 0, 1920, 1080);
    let gap = if numbers { gap } else { 40 };
    for (i, z) in layout::zones(l, screen, n, gap).iter().enumerate() {
        let map = |x: i32, y: i32| egui::pos2(r.left() + x as f32 / 1920.0 * r.width(), r.top() + y as f32 / 1080.0 * r.height());
        let zr = egui::Rect::from_min_max(map(z.left, z.top), map(z.right, z.bottom));
        if numbers {
            painter.rect_filled(zr, 4.0, theme::PANEL2);
            painter.rect_stroke(zr, 4.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
            painter.text(
                zr.center(),
                egui::Align2::CENTER_CENTER,
                (i + 1).to_string(),
                egui::FontId::proportional((zr.height() / 3.0).clamp(12.0, 44.0)),
                theme::TEXT,
            );
        } else {
            painter.rect_filled(zr, 1.5, if i == 0 { theme::ACCENT } else { theme::ACCENT_DIM });
        }
    }
}

fn open_path(p: &std::path::Path) {
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = "xdg-open";
    let _ = std::process::Command::new(cmd).arg(p).spawn();
}

impl SettingsApp {
    fn dirty(&self) -> bool {
        toml::to_string(&self.cfg).ok() != toml::to_string(&self.saved).ok()
    }

    fn assigned(&self) -> Vec<(&'static str, Option<Combo>)> {
        hotkey::assigned(&self.cfg.modifier, &self.cfg.hotkeys)
    }

    fn set_combo(&mut self, id: &str, c: Option<&Combo>) {
        let v = c.map(|c| c.to_string().to_lowercase()).unwrap_or_default();
        self.cfg.hotkeys.insert(id.to_string(), v);
        self.external_stale = true;
    }

    fn reset_combo(&mut self, id: &str) {
        self.cfg.hotkeys.remove(id);
        self.external_stale = true;
    }

    fn save(&mut self) {
        match config::save(&self.cfg) {
            Ok(()) => {
                self.saved = self.cfg.clone();
                platform::notify_daemon(DaemonMsg::Reload);
                self.status = if platform::daemon_running() {
                    "저장했습니다. 실행 중인 tileherd에 바로 적용됩니다.".into()
                } else {
                    "저장했습니다. tileherd를 실행하면 적용됩니다.".into()
                };
            }
            Err(e) => self.status = format!("저장하지 못했습니다: {e}"),
        }
    }

    /// 다른 프로그램이 이미 쓰는 조합을 찾는다. 상주 프로그램의 단축키는 잠시 풀었다가 되돌린다.
    fn check_external(&mut self) {
        self.external_stale = false;
        let combos: Vec<Combo> = self.assigned().into_iter().filter_map(|(_, c)| c).collect();
        let running = platform::daemon_running();
        if running {
            platform::notify_daemon(DaemonMsg::SuspendHotkeys);
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        self.external.clear();
        for c in combos {
            if let Some(free) = platform::hotkey_free(&c) {
                self.external.insert(c.to_string(), free);
            }
        }
        if running {
            platform::notify_daemon(DaemonMsg::ResumeHotkeys);
        }
    }

    // ---------- 왼쪽 메뉴 ----------

    fn nav(&mut self, ui: &mut egui::Ui) {
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("tileherd").size(19.0).strong());
        });
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).color(theme::MUTED).size(12.0));
        });
        ui.add_space(20.0);
        let problems = hotkey::duplicates(&self.assigned()).len();
        for (p, name, desc) in PAGES {
            let sel = self.page == p;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 50.0), Sense::click());
            let painter = ui.painter();
            if sel {
                painter.rect_filled(rect, 6.0, theme::PANEL2);
            } else if resp.hovered() {
                painter.rect_filled(rect, 6.0, theme::HOVER);
            }
            let x = rect.left() + 14.0;
            painter.text(egui::pos2(x, rect.top() + 9.0), egui::Align2::LEFT_TOP, name, egui::FontId::proportional(14.5), if sel { theme::ACCENT } else { theme::TEXT });
            painter.text(egui::pos2(x, rect.top() + 29.0), egui::Align2::LEFT_TOP, desc, egui::FontId::proportional(12.0), theme::MUTED);
            if p == Page::Hotkeys && problems > 0 {
                painter.circle_filled(egui::pos2(rect.right() - 16.0, rect.center().y), 4.0, theme::WARN);
            }
            if resp.clicked() {
                self.page = p;
            }
            ui.add_space(2.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(14.0);
            let running = platform::daemon_running();
            if !running && platform::SUPPORTED && ui.button("tileherd 시작").clicked() {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).spawn();
                }
            }
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                let (dot, text) = if running { (theme::OK, "실행 중") } else { (theme::MUTED, "꺼져 있음") };
                ui.label(RichText::new("●").color(dot));
                ui.label(RichText::new(text).color(theme::MUTED));
            });
        });
    }

    // ---------- 관리할 앱 ----------

    fn page_apps(&mut self, ui: &mut egui::Ui) {
        header(ui, "관리할 앱", "여기 있는 앱의 창만 칸에 배치합니다. 실행 파일과 제목 글자를 둘 다 적으면 둘 다 맞아야 합니다.");
        let mut remove = None;
        egui::Grid::new("rules").num_columns(5).spacing([12.0, 8.0]).show(ui, |ui| {
            for h in ["실행 파일", "제목에 들어간 글자", "고정 칸", "열린 창", ""] {
                ui.label(RichText::new(h).size(12.5).color(theme::MUTED));
            }
            ui.end_row();
            for (i, r) in self.cfg.apps.iter_mut().enumerate() {
                opt_text(ui, &mut r.exe, EXE_HINT, 240.0);
                opt_text(ui, &mut r.title, "비우면 모든 창", 200.0);
                let mut z = r.zone.unwrap_or(0);
                egui::ComboBox::from_id_salt(("zone", i))
                    .width(76.0)
                    .selected_text(if z == 0 { "자동".to_string() } else { format!("{z}번") })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut z, 0, "자동");
                        for n in 1..=9 {
                            ui.selectable_value(&mut z, n, format!("{n}번"));
                        }
                    });
                r.zone = (z > 0).then_some(z);
                let n = self.windows.iter().filter(|w| r.matches(&w.exe, &w.title, &w.class)).count();
                if n > 0 {
                    tag(ui, &format!("{n}개"), theme::ACCENT);
                } else {
                    ui.label(RichText::new("—").color(theme::MUTED));
                }
                if ui.button("삭제").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove {
            self.cfg.apps.remove(i);
        }
        ui.add_space(6.0);
        if ui.button("+ 직접 추가").clicked() {
            self.cfg.apps.push(AppRule { exe: Some(String::new()), ..Default::default() });
        }

        ui.add_space(18.0);
        ui.separator();
        ui.horizontal(|ui| {
            section(ui, "지금 열린 창에서 고르기");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("새로 고침").clicked() {
                    self.windows = platform::app_windows();
                }
            });
        });
        if !platform::SUPPORTED {
            ui.label(RichText::new("이 운영체제의 창 목록은 아직 지원하지 않습니다.").color(theme::WARN));
            return;
        }
        let mut exes: Vec<(String, usize, String)> = Vec::new();
        for w in &self.windows {
            if w.exe.is_empty() || w.exe.trim_end_matches(".exe").eq_ignore_ascii_case("tileherd") {
                continue;
            }
            match exes.iter_mut().find(|e| e.0.eq_ignore_ascii_case(&w.exe)) {
                Some(e) => e.1 += 1,
                None => exes.push((w.exe.clone(), 1, w.title.clone())),
            }
        }
        egui::ScrollArea::vertical().id_salt("open").auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("open_grid").num_columns(4).spacing([14.0, 8.0]).min_col_width(60.0).show(ui, |ui| {
                for (exe, n, title) in &exes {
                    let managed = self.cfg.apps.iter().any(|r| {
                        r.title.as_deref().unwrap_or("").is_empty() && r.exe.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(exe))
                    });
                    cell(ui, 240.0, |ui| ui.add(egui::Label::new(RichText::new(exe).strong()).truncate()));
                    ui.label(RichText::new(format!("창 {n}개")).color(theme::MUTED));
                    let t: String = title.chars().take(44).collect();
                    cell(ui, 340.0, |ui| ui.add(egui::Label::new(RichText::new(t).color(theme::MUTED)).truncate()));
                    if managed {
                        tag(ui, "관리 중", theme::ACCENT);
                    } else if ui.button("추가").clicked() {
                        self.cfg.apps.push(AppRule { exe: Some(exe.clone()), ..Default::default() });
                    }
                    ui.end_row();
                }
            });
        });
    }

    // ---------- 레이아웃 ----------

    fn page_layouts(&mut self, ui: &mut egui::Ui) {
        header(ui, "레이아웃", "단축키나 트레이 메뉴로 바꿔 쓸 수 있습니다. 시작할 때 쓸 레이아웃도 여기서 정합니다.");
        let n = self.cfg.layouts.len();
        self.layout_sel = self.layout_sel.min(n.saturating_sub(1));
        let h = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(250.0);
                egui::ScrollArea::vertical().id_salt("layout_list").max_height(h - 50.0).show(ui, |ui| {
                    for i in 0..n {
                        let l = self.cfg.layouts[i].clone();
                        let sel = self.layout_sel == i;
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(244.0, 52.0), Sense::click());
                        let painter = ui.painter();
                        if sel {
                            painter.rect_filled(rect, 6.0, theme::PANEL2);
                            painter.rect_stroke(rect, 6.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
                        } else if resp.hovered() {
                            painter.rect_filled(rect, 6.0, theme::HOVER);
                        }
                        let thumb = egui::Rect::from_min_size(rect.left_top() + egui::vec2(8.0, 8.0), egui::vec2(64.0, 36.0));
                        draw_layout(painter, thumb, &l, 4, 0, false);
                        painter.text(
                            egui::pos2(thumb.right() + 12.0, rect.top() + 9.0),
                            egui::Align2::LEFT_TOP,
                            &l.name,
                            egui::FontId::proportional(14.0),
                            theme::TEXT,
                        );
                        let kind = if l.auto { "창 개수에 맞춰 자동" } else if l.zones.is_some() { "비율로 직접" } else { "같은 크기 격자" };
                        let sub = if l.name == self.cfg.default_layout { format!("{kind} · 시작") } else { kind.to_string() };
                        painter.text(
                            egui::pos2(thumb.right() + 12.0, rect.top() + 29.0),
                            egui::Align2::LEFT_TOP,
                            sub,
                            egui::FontId::proportional(12.0),
                            theme::MUTED,
                        );
                        if resp.clicked() {
                            self.layout_sel = i;
                        }
                        ui.add_space(4.0);
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("+ 추가").clicked() {
                        self.cfg.layouts.push(Layout { name: format!("새 레이아웃 {}", n + 1), grid: Some([2, 2]), ..Default::default() });
                        self.layout_sel = n;
                    }
                    if ui.add_enabled(n > 1, egui::Button::new("삭제")).clicked() {
                        self.cfg.layouts.remove(self.layout_sel);
                        self.layout_sel = self.layout_sel.saturating_sub(1);
                    }
                    if ui.add_enabled(self.layout_sel > 0, egui::Button::new("위로")).clicked() {
                        self.cfg.layouts.swap(self.layout_sel, self.layout_sel - 1);
                        self.layout_sel -= 1;
                    }
                    if ui.add_enabled(self.layout_sel + 1 < n, egui::Button::new("아래로")).clicked() {
                        self.cfg.layouts.swap(self.layout_sel, self.layout_sel + 1);
                        self.layout_sel += 1;
                    }
                });
            });
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(12.0);
            ui.vertical(|ui| self.layout_editor(ui));
        });
    }

    fn layout_editor(&mut self, ui: &mut egui::Ui) {
        let gap = self.cfg.gap;
        let Some(l) = self.cfg.layouts.get_mut(self.layout_sel) else { return };
        let old_name = l.name.clone();
        egui::Grid::new("layout_form").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
            ui.label(RichText::new("이름").color(theme::MUTED));
            ui.add_sized([260.0, 28.0], egui::TextEdit::singleline(&mut l.name));
            ui.end_row();

            ui.label(RichText::new("나누는 방식").color(theme::MUTED));
            let mut kind = if l.auto { 0 } else if l.zones.is_some() { 2 } else { 1 };
            ui.horizontal(|ui| {
                ui.selectable_value(&mut kind, 0, "창 개수에 맞춰 자동");
                ui.selectable_value(&mut kind, 1, "같은 크기 격자");
                ui.selectable_value(&mut kind, 2, "비율로 직접");
            });
            ui.end_row();
            match kind {
                0 => {
                    l.auto = true;
                    l.grid = None;
                    l.zones = None;
                }
                1 => {
                    l.auto = false;
                    l.zones = None;
                    let [mut c, mut r] = l.grid.unwrap_or([2, 2]);
                    ui.label(RichText::new("열 × 행").color(theme::MUTED));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut c).range(1..=8));
                        ui.label("×");
                        ui.add(egui::DragValue::new(&mut r).range(1..=6));
                    });
                    ui.end_row();
                    l.grid = Some([c, r]);
                }
                _ => {
                    l.auto = false;
                    l.grid = None;
                    l.zones.get_or_insert_with(|| vec![[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]]);
                    ui.label(RichText::new("빠른 시작").color(theme::MUTED));
                    ui.horizontal(|ui| {
                        let presets: [(&str, Vec<[f64; 4]>); 4] = [
                            ("반반", vec![[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]]),
                            ("주 + 2", vec![[0.0, 0.0, 0.6, 1.0], [0.6, 0.0, 0.4, 0.5], [0.6, 0.5, 0.4, 0.5]]),
                            ("가운데 넓게", vec![[0.0, 0.0, 0.25, 1.0], [0.25, 0.0, 0.5, 1.0], [0.75, 0.0, 0.25, 1.0]]),
                            ("위 넓게 + 아래 3", vec![[0.0, 0.0, 1.0, 0.6], [0.0, 0.6, 1.0 / 3.0, 0.4], [1.0 / 3.0, 0.6, 1.0 / 3.0, 0.4], [2.0 / 3.0, 0.6, 1.0 / 3.0, 0.4]]),
                        ];
                        for (name, z) in presets {
                            if ui.button(name).clicked() {
                                l.zones = Some(z);
                            }
                        }
                    });
                    ui.end_row();
                }
            }
        });
        if l.name != old_name && self.cfg.default_layout == old_name {
            self.cfg.default_layout = l.name.clone();
        }

        if let Some(zones) = l.zones.as_mut() {
            ui.add_space(6.0);
            ui.label(RichText::new("칸마다 x, y, 너비, 높이를 화면 대비 0~1로 적습니다.").color(theme::MUTED).size(12.5));
            let mut remove = None;
            egui::Grid::new("zones").num_columns(6).spacing([8.0, 4.0]).show(ui, |ui| {
                for (i, z) in zones.iter_mut().enumerate() {
                    ui.label(RichText::new(format!("{}번", i + 1)).color(theme::MUTED));
                    for v in z.iter_mut() {
                        ui.add(egui::DragValue::new(v).range(0.0..=1.0).speed(0.01).max_decimals(3));
                    }
                    if ui.small_button("삭제").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = remove {
                if zones.len() > 1 {
                    zones.remove(i);
                }
            }
            if ui.button("+ 칸 추가").clicked() {
                zones.push([0.0, 0.0, 0.5, 0.5]);
            }
        }

        ui.add_space(6.0);
        let is_default = self.cfg.default_layout == l.name;
        let mut make_default = is_default;
        ui.checkbox(&mut make_default, "시작할 때 이 레이아웃 쓰기");
        if make_default && !is_default {
            self.cfg.default_layout = l.name.clone();
        }

        ui.add_space(10.0);
        let auto = l.auto;
        let l = l.clone();
        ui.horizontal(|ui| {
            section(ui, "미리 보기");
            if auto {
                ui.add_space(12.0);
                ui.label(RichText::new("창 개수").color(theme::MUTED));
                ui.add(egui::DragValue::new(&mut self.preview_n).range(1..=16));
            }
        });
        // 남은 공간을 미리 보기로 채운다.
        let w = ui.available_width();
        let h = (ui.available_height() - 8.0).max(120.0);
        let (pw, ph) = if w * 9.0 / 16.0 <= h { (w, w * 9.0 / 16.0) } else { (h * 16.0 / 9.0, h) };
        let (resp, painter) = ui.allocate_painter(egui::vec2(pw, ph), Sense::hover());
        draw_layout(&painter, resp.rect, &l, self.preview_n, gap, true);
    }

    // ---------- 단축키 ----------

    fn capture(&mut self, ui: &egui::Ui) {
        let Some(id) = self.capturing else { return };
        let got = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        let Some((key, m)) = got else { return };
        if key == egui::Key::Escape && !m.any() {
            self.capturing = None;
            platform::notify_daemon(DaemonMsg::ResumeHotkeys);
            return;
        }
        let Some(k) = hotkey::normalize_key(key.name()) else { return };
        let c = Combo { ctrl: m.ctrl, alt: m.alt, shift: m.shift, win: m.mac_cmd || self.capture_win, key: k };
        if !(c.ctrl || c.alt || c.win) {
            self.status = "Ctrl, Alt, Win 중 하나는 함께 눌러야 합니다.".into();
            return;
        }
        self.capturing = None;
        platform::notify_daemon(DaemonMsg::ResumeHotkeys);
        let other = self.assigned().into_iter().find(|(oid, oc)| *oid != id && oc.as_ref() == Some(&c)).map(|(oid, _)| oid);
        match other {
            Some(other) => self.clash = Some(Clash { id, combo: c, other }),
            None => {
                self.set_combo(id, Some(&c));
                self.status = String::new();
            }
        }
    }

    fn page_hotkeys(&mut self, ui: &mut egui::Ui) {
        header(ui, "단축키", "'입력'을 누르고 원하는 조합을 누르세요. 입력하는 동안에는 tileherd 단축키가 잠시 꺼집니다.");
        self.capture(ui);
        if self.external_stale && self.capturing.is_none() && self.clash.is_none() {
            self.check_external();
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new("기본 수식키").color(theme::MUTED));
            if ui.add_sized([130.0, 28.0], egui::TextEdit::singleline(&mut self.cfg.modifier)).changed() {
                self.external_stale = true;
            }
            ui.label(RichText::new("따로 정하지 않은 동작에 씁니다").color(theme::MUTED).size(12.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("모두 기본값으로").clicked() {
                    self.cfg.hotkeys.clear();
                    self.external_stale = true;
                }
                if ui.button("충돌 다시 검사").clicked() {
                    self.check_external();
                }
            });
        });
        ui.add_space(8.0);

        // 겹침 확인 질문
        if let Some(cl) = &self.clash {
            let (id, other, combo) = (cl.id, cl.other, cl.combo.clone());
            let old = self.assigned().into_iter().find(|(x, _)| *x == id).and_then(|(_, c)| c);
            egui::Frame::new().fill(theme::WARN_BG).corner_radius(6).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.label(
                    RichText::new(format!("{combo}은(는) 이미 '{}'에 쓰고 있습니다. '{}'에 어떻게 줄까요?", hotkey::label(other), hotkey::label(id)))
                        .color(theme::WARN),
                );
                ui.horizontal(|ui| {
                    let swap_text = match &old {
                        Some(o) => format!("맞바꾸기 ('{}'는 {o})", hotkey::label(other)),
                        None => format!("맞바꾸기 ('{}'는 꺼짐)", hotkey::label(other)),
                    };
                    if ui.button(swap_text).clicked() {
                        self.set_combo(other, old.as_ref());
                        self.set_combo(id, Some(&combo));
                        self.clash = None;
                    }
                    if ui.button(format!("'{}' 끄기", hotkey::label(other))).clicked() {
                        self.set_combo(other, None);
                        self.set_combo(id, Some(&combo));
                        self.clash = None;
                    }
                    if ui.button("취소").clicked() {
                        self.clash = None;
                    }
                });
            });
            ui.add_space(8.0);
        }

        let list = self.assigned();
        let dups = hotkey::duplicates(&list);
        let taken: Vec<&str> = list
            .iter()
            .filter(|(_, c)| c.as_ref().is_some_and(|c| self.external.get(&c.to_string()) == Some(&false)))
            .map(|(id, _)| *id)
            .collect();
        if !dups.is_empty() || !taken.is_empty() {
            egui::Frame::new().fill(theme::WARN_BG).corner_radius(6).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for d in &dups {
                    let names: Vec<&str> = d.iter().map(|id| hotkey::label(id)).collect();
                    ui.label(RichText::new(format!("겹침: {}", names.join(", "))).color(theme::WARN));
                }
                if !taken.is_empty() {
                    let names: Vec<&str> = taken.iter().map(|id| hotkey::label(id)).collect();
                    ui.label(
                        RichText::new(format!("다른 프로그램이나 Windows가 이미 쓰는 키: {} — 이 키들은 동작하지 않습니다.", names.join(", ")))
                            .color(theme::WARN),
                    );
                }
            });
            ui.add_space(8.0);
        }

        let customized: Vec<String> = self.cfg.hotkeys.keys().cloned().collect();
        let mut action: Option<(&'static str, u8)> = None; // 0 입력, 1 기본값, 2 끄기, 3 켜기, 4 취소
        egui::ScrollArea::vertical().id_salt("keys").auto_shrink([false, false]).show(ui, |ui| {
            for (group, ids) in GROUPS {
                section(ui, group);
                egui::Grid::new(("hk", *group)).num_columns(4).spacing([16.0, 6.0]).min_col_width(10.0).show(ui, |ui| {
                    for id in *ids {
                        let Some((id, combo)) = list.iter().find(|(x, _)| x == id) else { continue };
                        cell(ui, 200.0, |ui| ui.label(hotkey::label(id)));
                        let capturing = self.capturing == Some(*id);
                        // 조합 칸
                        let (chip, color) = if capturing {
                            ("키를 누르세요…".to_string(), theme::ACCENT)
                        } else {
                            match combo {
                                None => ("꺼짐".to_string(), theme::MUTED),
                                Some(c) => (c.to_string(), theme::TEXT),
                            }
                        };
                        let dup = dups.iter().any(|d| d.contains(id));
                        let ext = combo.as_ref().is_some_and(|c| self.external.get(&c.to_string()) == Some(&false));
                        let stroke = if capturing {
                            theme::ACCENT
                        } else if dup || ext {
                            theme::WARN
                        } else {
                            theme::LINE2
                        };
                        egui::Frame::new()
                            .fill(theme::BG)
                            .stroke(Stroke::new(1.0, stroke))
                            .corner_radius(5)
                            .inner_margin(egui::Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.set_min_width(190.0);
                                ui.label(RichText::new(chip).monospace().color(color));
                            });
                        // 상태
                        ui.horizontal(|ui| {
                            ui.set_min_width(150.0);
                            if dup {
                                tag(ui, "겹침", theme::WARN);
                            }
                            if ext {
                                tag(ui, "다른 프로그램 사용 중", theme::WARN);
                            }
                            if customized.iter().any(|k| k == id) && !dup && !ext {
                                tag(ui, "바꿈", theme::ACCENT);
                            }
                        });
                        // 버튼
                        ui.horizontal(|ui| {
                            if capturing {
                                ui.checkbox(&mut self.capture_win, format!("{} 키 포함", hotkey::WIN_NAME));
                                if ui.button("취소").clicked() {
                                    action = Some((id, 4));
                                }
                            } else {
                                if ui.button("입력").clicked() {
                                    action = Some((id, 0));
                                }
                                if combo.is_none() {
                                    if ui.button("켜기").clicked() {
                                        action = Some((id, 3));
                                    }
                                } else if ui.button("끄기").clicked() {
                                    action = Some((id, 2));
                                }
                                if customized.iter().any(|k| k == id) && ui.button("기본값").clicked() {
                                    action = Some((id, 1));
                                }
                            }
                        });
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
            }
        });
        if let Some((id, a)) = action {
            match a {
                0 => {
                    self.capturing = Some(id);
                    self.capture_win = false;
                    self.clash = None;
                    platform::notify_daemon(DaemonMsg::SuspendHotkeys);
                }
                1 | 3 => self.reset_combo(id),
                2 => self.set_combo(id, None),
                _ => {
                    self.capturing = None;
                    platform::notify_daemon(DaemonMsg::ResumeHotkeys);
                }
            }
        }
        if self.capturing.is_some() {
            ui.ctx().request_repaint();
        }
    }

    // ---------- 일반 ----------

    fn page_general(&mut self, ui: &mut egui::Ui) {
        header(ui, "일반", "배치 동작과 터미널 글꼴 맞춤을 정합니다.");
        let c = &mut self.cfg;
        section(ui, "배치");
        egui::Grid::new("general").num_columns(2).spacing([28.0, 12.0]).show(ui, |ui| {
            ui.label("창 사이 간격");
            ui.add(egui::Slider::new(&mut c.gap, 0..=40).suffix(" px"));
            ui.end_row();
            ui.label("자동 정렬");
            ui.checkbox(&mut c.auto_arrange, "관리 앱 창이 열리고 닫힐 때 남은 창으로 화면을 다시 채움");
            ui.end_row();
            ui.label("최소화된 창");
            ui.checkbox(&mut c.include_minimized, "최소화된 창도 복원해서 배치");
            ui.end_row();
            ui.label("시작 프로그램");
            if ui.checkbox(&mut self.startup, "컴퓨터를 켜면 tileherd 실행").changed() {
                platform::set_startup(self.startup);
            }
            ui.end_row();
        });
        ui.add_space(18.0);
        section(ui, "터미널 글꼴 맞춤");
        ui.label(RichText::new("터미널 창마다 칸 폭에 맞춰 글꼴 크기를 바꿉니다. 지금은 Windows Terminal만 지원합니다.").color(theme::MUTED).size(12.5));
        ui.add_space(6.0);
        let f = &mut c.terminal_font;
        egui::Grid::new("font").num_columns(2).spacing([28.0, 12.0]).show(ui, |ui| {
            ui.label("사용");
            ui.checkbox(&mut f.enabled, "켜기");
            ui.end_row();
            ui.label("칸에 들어갈 글자 수");
            ui.add(egui::Slider::new(&mut f.columns, 40..=140).suffix("자"));
            ui.end_row();
            ui.label("가장 작게 / 크게");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut f.min).range(6..=f.max).suffix(" pt"));
                ui.label("~");
                ui.add(egui::DragValue::new(&mut f.max).range(f.min..=40).suffix(" pt"));
            });
            ui.end_row();
            ui.label("대상 실행 파일");
            ui.add_sized([240.0, 28.0], egui::TextEdit::singleline(&mut f.exe));
            ui.end_row();
        });
        ui.add_space(18.0);
        section(ui, "설정 파일");
        ui.horizontal(|ui| {
            ui.label(RichText::new(config::path().display().to_string()).monospace().color(theme::MUTED));
            if ui.small_button("폴더 열기").clicked() {
                open_path(&config::dir());
            }
        });
    }
}

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("nav")
            .exact_size(210.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(10, 0)))
            .show(ui, |ui| self.nav(ui));
        let dups = hotkey::duplicates(&self.assigned()).len();
        egui::Panel::bottom("bar")
            .exact_size(58.0)
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(20, 0)).stroke(Stroke::new(1.0, theme::LINE)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let dirty = self.dirty();
                    if primary(ui, dirty && dups == 0, "저장").clicked() {
                        self.save();
                    }
                    if ui.add_enabled(dirty, egui::Button::new("되돌리기").min_size(egui::vec2(80.0, 32.0))).clicked() {
                        self.cfg = self.saved.clone();
                        self.external_stale = true;
                        self.status = "저장한 상태로 되돌렸습니다.".into();
                    }
                    ui.add_space(8.0);
                    if dups > 0 {
                        ui.label(RichText::new(format!("겹치는 단축키 {dups}건을 정리해야 저장할 수 있습니다")).color(theme::WARN));
                    } else if dirty {
                        ui.label(RichText::new("저장하지 않은 변경이 있습니다").color(theme::WARN));
                    } else {
                        ui.label(RichText::new(&self.status).color(theme::MUTED));
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin { left: 28, right: 24, top: 18, bottom: 12 }))
            .show(ui, |ui| match self.page {
                Page::Apps => self.page_apps(ui),
                Page::Layouts => self.page_layouts(ui),
                Page::Hotkeys => self.page_hotkeys(ui),
                Page::General => self.page_general(ui),
            });
    }
}

/// 폭을 고정한 칸에 왼쪽 정렬로 위젯을 놓는다(add_sized는 가운데 정렬).
fn cell<R>(ui: &mut egui::Ui, w: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(egui::vec2(w, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(w);
        add(ui)
    })
    .inner
}
