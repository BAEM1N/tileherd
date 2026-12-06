//! 설정 창(egui). 관리할 앱, 레이아웃, 단축키, 일반 설정을 고치고 저장하면 상주 프로그램이 다시 읽는다.

mod theme;

use crate::core::config::{self, AppRule, Config, Layout};
use crate::core::hotkey::{self, Combo, ACTIONS, KEYS};
use crate::core::{layout, Rect, WindowInfo};
use crate::platform::{self, DaemonMsg};
use eframe::egui::{self, Color32, RichText};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Apps,
    Layouts,
    Hotkeys,
    General,
}

struct SettingsApp {
    cfg: Config,
    saved: Config,
    page: Page,
    status: String,
    windows: Vec<WindowInfo>,
    layout_sel: usize,
    /// 키 입력을 기다리는 동작 id
    capturing: Option<&'static str>,
    startup: bool,
}

pub fn run(page: Option<&str>) {
    let page = match page {
        Some("layouts") => Page::Layouts,
        Some("hotkeys") => Page::Hotkeys,
        Some("general") => Page::General,
        _ => Page::Apps,
    };
    let cfg = match config::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            config::default_config()
        }
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("tileherd 설정")
            .with_inner_size([980.0, 680.0])
            .with_min_inner_size([760.0, 520.0]),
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
                capturing: None,
                startup: platform::startup_enabled(),
            }))
        }),
    );
    platform::notify_daemon(DaemonMsg::ResumeHotkeys);
}

fn opt_text(ui: &mut egui::Ui, v: &mut Option<String>, hint: &str, width: f32) {
    let mut s = v.clone().unwrap_or_default();
    if ui.add_sized([width, 26.0], egui::TextEdit::singleline(&mut s).hint_text(hint)).changed() {
        *v = if s.trim().is_empty() { None } else { Some(s) };
    }
}

impl SettingsApp {
    fn dirty(&self) -> bool {
        toml::to_string(&self.cfg).ok() != toml::to_string(&self.saved).ok()
    }

    fn save(&mut self) {
        match config::save(&self.cfg) {
            Ok(()) => {
                self.saved = self.cfg.clone();
                platform::notify_daemon(DaemonMsg::Reload);
                self.status = if platform::daemon_running() {
                    "저장했습니다. 실행 중인 tileherd에 바로 적용됩니다.".into()
                } else {
                    "저장했습니다. tileherd을 실행하면 적용됩니다.".into()
                };
            }
            Err(e) => self.status = format!("저장하지 못했습니다: {e}"),
        }
    }

    fn nav(&mut self, ui: &mut egui::Ui) {
        ui.add_space(14.0);
        ui.label(RichText::new("tileherd").size(18.0).strong());
        ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).color(theme::MUTED));
        ui.add_space(18.0);
        for (p, name) in
            [(Page::Apps, "관리할 앱"), (Page::Layouts, "레이아웃"), (Page::Hotkeys, "단축키"), (Page::General, "일반")]
        {
            let sel = self.page == p;
            let r = ui.add_sized([ui.available_width(), 34.0], egui::Button::selectable(sel, name));
            if r.clicked() {
                self.page = p;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(12.0);
            let running = platform::daemon_running();
            if !running && platform::SUPPORTED && ui.button("tileherd 시작").clicked() {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).spawn();
                }
            }
            let (dot, text) = if running { (theme::OK, "실행 중") } else { (theme::MUTED, "꺼져 있음") };
            ui.horizontal(|ui| {
                ui.label(RichText::new("●").color(dot));
                ui.label(RichText::new(text).color(theme::MUTED));
            });
        });
    }

    fn page_apps(&mut self, ui: &mut egui::Ui) {
        ui.heading("관리할 앱");
        ui.label(
            RichText::new("여기 있는 앱의 창만 자동으로 칸에 배치합니다. 실행 파일과 제목 글자를 둘 다 적으면 둘 다 맞아야 합니다.")
                .color(theme::MUTED),
        );
        ui.add_space(10.0);
        let mut remove = None;
        egui::Grid::new("rules").num_columns(5).spacing([12.0, 8.0]).striped(true).show(ui, |ui| {
            for h in ["실행 파일", "제목에 들어간 글자", "고정 칸", "지금 열린 창", ""] {
                ui.label(RichText::new(h).color(theme::MUTED));
            }
            ui.end_row();
            for (i, r) in self.cfg.apps.iter_mut().enumerate() {
                opt_text(ui, &mut r.exe, "예: WindowsTerminal.exe", 220.0);
                opt_text(ui, &mut r.title, "비우면 모든 창", 200.0);
                let mut z = r.zone.unwrap_or(0);
                egui::ComboBox::from_id_salt(("zone", i))
                    .width(70.0)
                    .selected_text(if z == 0 { "자동".to_string() } else { format!("{z}번") })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut z, 0, "자동");
                        for n in 1..=9 {
                            ui.selectable_value(&mut z, n, format!("{n}번"));
                        }
                    });
                r.zone = (z > 0).then_some(z);
                let n = self.windows.iter().filter(|w| r.matches(&w.exe, &w.title, &w.class)).count();
                ui.label(if n > 0 { RichText::new(format!("{n}개")).color(theme::ACCENT) } else { RichText::new("없음").color(theme::MUTED) });
                if ui.button("삭제").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove {
            self.cfg.apps.remove(i);
        }
        ui.add_space(8.0);
        if ui.button("+ 직접 추가").clicked() {
            self.cfg.apps.push(AppRule { exe: Some(String::new()), ..Default::default() });
        }

        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.heading("지금 열린 창에서 고르기");
            if ui.button("새로 고침").clicked() {
                self.windows = platform::app_windows();
            }
        });
        if !platform::SUPPORTED {
            ui.label(RichText::new("이 운영체제의 창 목록은 아직 지원하지 않습니다.").color(theme::WARN));
            return;
        }
        // 실행 파일별로 묶어서 보여 준다.
        let mut exes: Vec<(String, usize, String)> = Vec::new();
        for w in &self.windows {
            match exes.iter_mut().find(|e| e.0.eq_ignore_ascii_case(&w.exe)) {
                Some(e) => e.1 += 1,
                None => exes.push((w.exe.clone(), 1, w.title.clone())),
            }
        }
        egui::ScrollArea::vertical().id_salt("open").max_height(ui.available_height() - 8.0).show(ui, |ui| {
            egui::Grid::new("open_grid").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
                for (exe, n, title) in &exes {
                    if exe.is_empty() {
                        continue;
                    }
                    let added = self.cfg.apps.iter().any(|r| {
                        r.title.as_deref().unwrap_or("").is_empty() && r.exe.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(exe))
                    });
                    ui.label(RichText::new(exe).strong());
                    ui.label(RichText::new(format!("창 {n}개")).color(theme::MUTED));
                    let t: String = title.chars().take(48).collect();
                    ui.label(RichText::new(t).color(theme::MUTED));
                    if added {
                        ui.label(RichText::new("관리 중").color(theme::ACCENT));
                    } else if ui.button("추가").clicked() {
                        self.cfg.apps.push(AppRule { exe: Some(exe.clone()), ..Default::default() });
                    }
                    ui.end_row();
                }
            });
        });
    }

    fn page_layouts(&mut self, ui: &mut egui::Ui) {
        ui.heading("레이아웃");
        ui.label(RichText::new("단축키(다음 레이아웃)나 트레이 메뉴로 바꿔 쓸 수 있습니다. 시작할 때 쓸 레이아웃을 고르세요.").color(theme::MUTED));
        ui.add_space(10.0);
        let n = self.cfg.layouts.len();
        self.layout_sel = self.layout_sel.min(n.saturating_sub(1));
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(220.0);
                for i in 0..n {
                    let name = self.cfg.layouts[i].name.clone();
                    let star = if name == self.cfg.default_layout { "  · 시작" } else { "" };
                    if ui
                        .add_sized([220.0, 30.0], egui::Button::selectable(self.layout_sel == i, format!("{name}{star}")))
                        .clicked()
                    {
                        self.layout_sel = i;
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("+ 추가").clicked() {
                        self.cfg.layouts.push(Layout { name: format!("새 레이아웃 {}", n + 1), grid: Some([2, 2]), ..Default::default() });
                        self.layout_sel = n;
                    }
                    if ui.add_enabled(n > 1, egui::Button::new("삭제")).clicked() {
                        self.cfg.layouts.remove(self.layout_sel);
                        self.layout_sel = self.layout_sel.saturating_sub(1);
                    }
                    if ui.add_enabled(self.layout_sel > 0, egui::Button::new("↑")).clicked() {
                        self.cfg.layouts.swap(self.layout_sel, self.layout_sel - 1);
                        self.layout_sel -= 1;
                    }
                    if ui.add_enabled(self.layout_sel + 1 < n, egui::Button::new("↓")).clicked() {
                        self.cfg.layouts.swap(self.layout_sel, self.layout_sel + 1);
                        self.layout_sel += 1;
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| self.layout_editor(ui));
        });
    }

    fn layout_editor(&mut self, ui: &mut egui::Ui) {
        let Some(l) = self.cfg.layouts.get_mut(self.layout_sel) else { return };
        let old_name = l.name.clone();
        ui.horizontal(|ui| {
            ui.label("이름");
            ui.add(egui::TextEdit::singleline(&mut l.name).desired_width(240.0));
        });
        if l.name != old_name && self.cfg.default_layout == old_name {
            self.cfg.default_layout = l.name.clone();
        }
        let mut kind = if l.auto { 0 } else if l.zones.is_some() { 2 } else { 1 };
        ui.horizontal(|ui| {
            ui.label("나누는 방식");
            ui.selectable_value(&mut kind, 0, "창 개수에 맞춰 자동");
            ui.selectable_value(&mut kind, 1, "같은 크기 격자");
            ui.selectable_value(&mut kind, 2, "비율로 직접");
        });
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
                ui.horizontal(|ui| {
                    ui.label("열");
                    ui.add(egui::DragValue::new(&mut c).range(1..=8));
                    ui.label("행");
                    ui.add(egui::DragValue::new(&mut r).range(1..=6));
                });
                l.grid = Some([c, r]);
            }
            _ => {
                l.auto = false;
                l.grid = None;
                let zones = l.zones.get_or_insert_with(|| vec![[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]]);
                ui.label(RichText::new("x, y, 너비, 높이를 화면 대비 0~1로 적습니다.").color(theme::MUTED));
                let mut remove = None;
                egui::Grid::new("zones").num_columns(6).spacing([8.0, 4.0]).show(ui, |ui| {
                    for (i, z) in zones.iter_mut().enumerate() {
                        ui.label(format!("{}번", i + 1));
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
        }
        let is_default = self.cfg.default_layout == l.name;
        let mut make_default = is_default;
        ui.checkbox(&mut make_default, "시작할 때 이 레이아웃 쓰기");
        if make_default && !is_default {
            self.cfg.default_layout = l.name.clone();
        }

        ui.add_space(10.0);
        let mut count = 5usize;
        if l.auto {
            ui.horizontal(|ui| {
                ui.label(RichText::new("미리 보기 창 개수").color(theme::MUTED));
                let id = ui.scope_id().with("preview_n");
                count = ui.data_mut(|d| *d.get_temp_mut_or(id, 5usize));
                if ui.add(egui::DragValue::new(&mut count).range(1..=16)).changed() {
                    ui.data_mut(|d| d.insert_temp(id, count));
                }
            });
        }
        let l = l.clone();
        let gap = self.cfg.gap;
        preview(ui, &l, count, gap);
    }

    fn page_hotkeys(&mut self, ui: &mut egui::Ui) {
        ui.heading("단축키");
        ui.label(
            RichText::new("'입력'을 누르고 원하는 조합을 누르세요. 입력하는 동안에는 tileherd 단축키가 잠시 꺼집니다. Win 키는 직접 체크합니다.")
                .color(theme::MUTED),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("기본 수식키");
            ui.add(egui::TextEdit::singleline(&mut self.cfg.modifier).desired_width(140.0));
            ui.label(RichText::new("따로 정하지 않은 동작에 씁니다").color(theme::MUTED));
            if ui.button("모두 기본값으로").clicked() {
                self.cfg.hotkeys.clear();
            }
        });
        ui.add_space(8.0);

        // 키 입력 받기
        if let Some(id) = self.capturing {
            let got = ui.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
            });
            if let Some((key, m)) = got {
                if key == egui::Key::Escape && !m.any() {
                    self.capturing = None;
                    platform::notify_daemon(DaemonMsg::ResumeHotkeys);
                } else if let Some(k) = hotkey::normalize_key(key.name()) {
                    let c = Combo { ctrl: m.ctrl, alt: m.alt, shift: m.shift, win: m.mac_cmd, key: k };
                    self.cfg.hotkeys.insert(id.to_string(), c.to_string().to_lowercase());
                    self.capturing = None;
                    platform::notify_daemon(DaemonMsg::ResumeHotkeys);
                }
            }
        }

        let defaults = hotkey::defaults(&self.cfg.modifier);
        let current: Vec<(&'static str, &'static str, Option<Combo>)> = ACTIONS
            .iter()
            .map(|d| {
                let s = self.cfg.hotkeys.get(d.id).or_else(|| defaults.get(d.id)).cloned().unwrap_or_default();
                (d.id, d.label, Combo::parse(&s))
            })
            .collect();
        // 같은 조합을 두 동작이 쓰면 표시한다.
        let dup = |c: &Combo| current.iter().filter(|x| x.2.as_ref() == Some(c)).count() > 1;

        egui::ScrollArea::vertical().id_salt("keys").show(ui, |ui| {
            egui::Grid::new("hotkeys").num_columns(5).spacing([14.0, 6.0]).striped(true).show(ui, |ui| {
                for (id, label, combo) in &current {
                    ui.label(*label);
                    let mut c = combo.clone().unwrap_or_default();
                    let off = combo.is_none();
                    let capturing = self.capturing == Some(*id);
                    let text = if capturing {
                        RichText::new("키를 누르세요… (Esc 취소)").color(theme::ACCENT)
                    } else if off {
                        RichText::new("꺼짐").color(theme::MUTED)
                    } else if dup(&c) {
                        RichText::new(format!("{c}  · 겹침")).color(theme::WARN)
                    } else {
                        RichText::new(c.to_string()).monospace()
                    };
                    ui.add_sized([260.0, 24.0], egui::Label::new(text));
                    if ui.button(if capturing { "취소" } else { "입력" }).clicked() {
                        if capturing {
                            self.capturing = None;
                            platform::notify_daemon(DaemonMsg::ResumeHotkeys);
                        } else {
                            self.capturing = Some(*id);
                            platform::notify_daemon(DaemonMsg::SuspendHotkeys);
                        }
                    }
                    ui.horizontal(|ui| {
                        let before = c.clone();
                        ui.add_enabled_ui(!off, |ui| {
                            ui.checkbox(&mut c.win, "Win");
                            egui::ComboBox::from_id_salt(("key", *id)).width(80.0).selected_text(c.key.clone()).show_ui(ui, |ui| {
                                for k in KEYS {
                                    ui.selectable_value(&mut c.key, k.to_string(), *k);
                                }
                            });
                        });
                        if c != before {
                            self.cfg.hotkeys.insert(id.to_string(), c.to_string().to_lowercase());
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.small_button(if off { "켜기" } else { "끄기" }).clicked() {
                            if off {
                                self.cfg.hotkeys.remove(*id);
                            } else {
                                self.cfg.hotkeys.insert(id.to_string(), String::new());
                            }
                        }
                        if self.cfg.hotkeys.contains_key(*id) && ui.small_button("기본값").clicked() {
                            self.cfg.hotkeys.remove(*id);
                        }
                    });
                    ui.end_row();
                }
            });
        });
        if self.capturing.is_some() {
            ui.ctx().request_repaint();
        }
    }

    fn page_general(&mut self, ui: &mut egui::Ui) {
        ui.heading("일반");
        ui.add_space(8.0);
        let c = &mut self.cfg;
        egui::Grid::new("general").num_columns(2).spacing([24.0, 12.0]).show(ui, |ui| {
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
        ui.heading("터미널 글꼴 맞춤");
        ui.label(RichText::new("터미널 창마다 칸 폭에 맞춰 글꼴 크기를 바꿉니다. 지금은 Windows Terminal만 지원합니다.").color(theme::MUTED));
        ui.add_space(6.0);
        let f = &mut c.terminal_font;
        egui::Grid::new("font").num_columns(2).spacing([24.0, 12.0]).show(ui, |ui| {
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
            ui.add(egui::TextEdit::singleline(&mut f.exe).desired_width(220.0));
            ui.end_row();
        });
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("설정 파일: {}", config::path().display())).color(theme::MUTED));
            if ui.small_button("폴더 열기").clicked() {
                open_path(&config::dir());
            }
        });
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

/// 16:9 화면에 칸을 그린다.
fn preview(ui: &mut egui::Ui, l: &Layout, n: usize, gap: i32) {
    let w = ui.available_width().min(560.0);
    let h = w * 9.0 / 16.0;
    let (resp, painter) = ui.allocate_painter(egui::vec2(w, h), egui::Sense::hover());
    let r = resp.rect;
    painter.rect_filled(r, 6.0, theme::BG);
    painter.rect_stroke(r, 6.0, egui::Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
    let screen = Rect::new(0, 0, 1920, 1080);
    let zones = layout::zones(l, screen, n, gap);
    for (i, z) in zones.iter().enumerate() {
        let map = |x: i32, y: i32| egui::pos2(r.left() + x as f32 / 1920.0 * w, r.top() + y as f32 / 1080.0 * h);
        let zr = egui::Rect::from_min_max(map(z.left, z.top), map(z.right, z.bottom));
        painter.rect_filled(zr, 4.0, theme::PANEL2);
        painter.rect_stroke(zr, 4.0, egui::Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
        painter.text(
            zr.center(),
            egui::Align2::CENTER_CENTER,
            (i + 1).to_string(),
            egui::FontId::proportional((zr.height() / 3.0).clamp(12.0, 40.0)),
            theme::TEXT,
        );
    }
}

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("nav").exact_size(180.0).resizable(false).show(ui, |ui| self.nav(ui));
        egui::Panel::bottom("bar").exact_size(52.0).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let dirty = self.dirty();
                if ui.add_enabled(dirty, egui::Button::new(RichText::new("저장").strong()).fill(if dirty { theme::ACCENT_FILL } else { Color32::TRANSPARENT })).clicked() {
                    self.save();
                }
                if ui.add_enabled(dirty, egui::Button::new("되돌리기")).clicked() {
                    self.cfg = self.saved.clone();
                    self.status = "저장한 상태로 되돌렸습니다.".into();
                }
                if dirty {
                    ui.label(RichText::new("저장하지 않은 변경이 있습니다").color(theme::WARN));
                } else {
                    ui.label(RichText::new(&self.status).color(theme::MUTED));
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(6.0);
            match self.page {
                Page::Apps => self.page_apps(ui),
                Page::Layouts => self.page_layouts(ui),
                Page::Hotkeys => self.page_hotkeys(ui),
                Page::General => self.page_general(ui),
            }
        });
    }
}
