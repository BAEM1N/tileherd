//! 배치 엔진: 어떤 창을 어느 칸에 둘지 정한다. 실제 창 다루기는 `crate::platform`에 맡긴다.

use super::config::{self, Config};
use super::hotkey::Action;
use super::{layout, MonId, Rect, WinId, WindowInfo};
use crate::platform as os;
use std::collections::HashSet;

pub struct Placed {
    pub id: WinId,
    pub exe: String,
    pub zone: Rect,
}

pub struct Label {
    pub rect: Rect,
    pub big: String,
    pub small: String,
}

/// 엔진이 플랫폼 쪽에 부탁하는 일
pub enum Effect {
    Placed(Vec<Placed>),
    ShowZones(u32),
    Reload,
    OpenSettings,
}

pub struct Engine {
    pub cfg: Config,
    pub layout: usize,
    /// 배치 순서(=칸 순서)
    order: Vec<WinId>,
    adopted: HashSet<WinId>,
    released: HashSet<WinId>,
    pub auto: bool,
    last_sig: Vec<(WinId, MonId)>,
    pub font_offset: i32,
    /// 이 프로그램 자신의 창
    pub own: Vec<WinId>,
}

fn offset_path() -> std::path::PathBuf {
    config::dir().join("font_offset.txt")
}

impl Engine {
    pub fn new(cfg: Config) -> Engine {
        let layout = cfg.layouts.iter().position(|l| l.name == cfg.default_layout).unwrap_or(0);
        let auto = cfg.auto_arrange;
        let font_offset = std::fs::read_to_string(offset_path()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        Engine {
            cfg,
            layout,
            order: Vec::new(),
            adopted: HashSet::new(),
            released: HashSet::new(),
            auto,
            last_sig: Vec::new(),
            font_offset,
            own: Vec::new(),
        }
    }

    /// 설정을 바꿔 끼운다. 지금 레이아웃 이름은 가능하면 유지한다.
    pub fn set_config(&mut self, cfg: Config) {
        let name = self.layout().name.clone();
        self.layout = cfg.layouts.iter().position(|l| l.name == name).unwrap_or(0);
        self.auto = cfg.auto_arrange;
        self.cfg = cfg;
    }

    fn pin_of(&self, w: &WindowInfo) -> Option<usize> {
        self.cfg
            .apps
            .iter()
            .find(|r| r.matches(&w.exe, &w.title, &w.class))
            .and_then(|r| r.zone)
            .and_then(|z| z.checked_sub(1))
    }

    pub fn is_managed(&self, w: &WindowInfo) -> bool {
        if self.released.contains(&w.id) || self.own.contains(&w.id) {
            return false;
        }
        if w.minimized && !self.cfg.include_minimized {
            return false;
        }
        self.adopted.contains(&w.id) || self.cfg.apps.iter().any(|r| r.matches(&w.exe, &w.title, &w.class))
    }

    /// 관리 대상 창을 배치 순서대로. 처음 보는 창은 화면 위치 순으로 뒤에 붙인다.
    pub fn managed(&mut self) -> Vec<WindowInfo> {
        let wins: Vec<WindowInfo> = os::app_windows().into_iter().filter(|w| self.is_managed(w)).collect();
        let alive: HashSet<WinId> = wins.iter().map(|w| w.id).collect();
        self.order.retain(|k| alive.contains(k));
        self.adopted.retain(|k| alive.contains(k));
        let known: HashSet<WinId> = self.order.iter().copied().collect();
        let mut fresh: Vec<&WindowInfo> = wins.iter().filter(|w| !known.contains(&w.id)).collect();
        fresh.sort_by_key(|w| {
            let (x, y) = os::visual_rect(w.id).center();
            (y / 200, x)
        });
        self.order.extend(fresh.iter().map(|w| w.id));
        let mut out = wins;
        out.sort_by_key(|w| self.order.iter().position(|k| *k == w.id).unwrap_or(usize::MAX));
        out
    }

    pub fn layout(&self) -> &config::Layout {
        &self.cfg.layouts[self.layout.min(self.cfg.layouts.len() - 1)]
    }

    fn zones_for(&self, mon: MonId, n: usize) -> Vec<Rect> {
        layout::zones(self.layout(), os::monitor_info(mon).work, n, self.cfg.gap)
    }

    fn signature(wins: &[WindowInfo]) -> Vec<(WinId, MonId)> {
        let mut s: Vec<(WinId, MonId)> = wins.iter().map(|w| (w.id, w.monitor)).collect();
        s.sort();
        s
    }

    /// 모든 모니터에서 관리 대상 창을 칸에 맞춘다.
    pub fn arrange(&mut self) -> Effect {
        let wins = self.managed();
        let mut placed = Vec::new();
        for m in os::monitors() {
            let on: Vec<&WindowInfo> = wins.iter().filter(|w| w.monitor == m.id).collect();
            if on.is_empty() {
                continue;
            }
            let zones = self.zones_for(m.id, on.len());
            let pins: Vec<Option<usize>> = on.iter().map(|w| self.pin_of(w)).collect();
            let slots = layout::assign(&pins, zones.len());
            for (w, z) in on.iter().zip(slots) {
                os::place(w.id, zones[z]);
                placed.push(Placed { id: w.id, exe: w.exe.clone(), zone: zones[z] });
            }
        }
        self.last_sig = Engine::signature(&self.managed());
        Effect::Placed(placed)
    }

    pub fn placed_count(&self) -> usize {
        self.order.len()
    }

    fn on_monitor(&mut self, mon: MonId) -> Vec<WinId> {
        self.managed().into_iter().filter(|w| w.monitor == mon).map(|w| w.id).collect()
    }

    /// 창 `id`를 그 모니터 안에서 `idx`번째 칸으로 옮긴다(그 칸의 창과 자리를 바꾼다).
    fn move_to_index(&mut self, id: WinId, idx: usize) {
        let list = self.on_monitor(os::monitor_of(id));
        let Some(cur) = list.iter().position(|k| *k == id) else { return };
        let idx = idx.min(list.len() - 1);
        if idx == cur {
            return;
        }
        let a = self.order.iter().position(|k| *k == id).unwrap();
        let b = self.order.iter().position(|k| *k == list[idx]).unwrap();
        self.order.swap(a, b);
    }

    /// 지금 앞에 있는 창. 관리 대상이 아니면 끌어들인다.
    fn take_foreground(&mut self) -> Option<WindowInfo> {
        let w = os::info(os::foreground())?;
        if self.own.contains(&w.id) {
            return None;
        }
        self.released.remove(&w.id);
        if !self.is_managed(&w) {
            self.adopted.insert(w.id);
        }
        Some(w)
    }

    pub fn zone_labels(&mut self) -> Vec<Label> {
        let wins = self.managed();
        let mut labels = Vec::new();
        let name = self.layout().name.clone();
        for m in os::monitors() {
            let on: Vec<&WindowInfo> = wins.iter().filter(|w| w.monitor == m.id).collect();
            let zones = self.zones_for(m.id, on.len().max(1));
            let pins: Vec<Option<usize>> = on.iter().map(|w| self.pin_of(w)).collect();
            let slots = layout::assign(&pins, zones.len());
            for (i, z) in zones.iter().enumerate() {
                let who = on
                    .iter()
                    .zip(&slots)
                    .find(|(_, s)| **s == i)
                    .map(|(w, _)| w.exe.trim_end_matches(".exe").to_string());
                let small = match (i, who) {
                    (0, Some(e)) => format!("{name} · {e}"),
                    (0, None) => name.clone(),
                    (_, Some(e)) => e,
                    _ => String::new(),
                };
                labels.push(Label { rect: *z, big: (i + 1).to_string(), small });
            }
        }
        labels
    }

    pub fn run(&mut self, a: Action) -> Vec<Effect> {
        let mut fx = Vec::new();
        match a {
            Action::Arrange => fx.push(self.arrange()),
            Action::NextLayout | Action::PrevLayout => {
                let n = self.cfg.layouts.len();
                self.layout = if a == Action::NextLayout { (self.layout + 1) % n } else { (self.layout + n - 1) % n };
                fx.push(self.arrange());
                fx.push(Effect::ShowZones(900));
            }
            Action::ToZone(z) => {
                if let Some(w) = self.take_foreground() {
                    let n = self.on_monitor(w.monitor).len();
                    let zones = self.zones_for(w.monitor, n.max(z + 1));
                    if self.layout().auto || z < zones.len() {
                        self.move_to_index(w.id, z);
                        fx.push(self.arrange());
                    }
                }
            }
            Action::SwapNext | Action::SwapPrev | Action::SwapMaster => {
                if let Some(w) = self.take_foreground() {
                    let list = self.on_monitor(w.monitor);
                    let n = list.len();
                    if let Some(i) = list.iter().position(|k| *k == w.id) {
                        let t = match a {
                            Action::SwapNext => (i + 1) % n,
                            Action::SwapPrev => (i + n - 1) % n,
                            _ => 0,
                        };
                        self.move_to_index(w.id, t);
                        fx.push(self.arrange());
                    }
                }
            }
            Action::NextMonitor => {
                if let Some(w) = self.take_foreground() {
                    let ms = os::monitors();
                    if ms.len() > 1 {
                        let i = ms.iter().position(|m| m.id == w.monitor).unwrap_or(0);
                        let (from, to) = (ms[i].work, ms[(i + 1) % ms.len()].work);
                        let r = os::visual_rect(w.id);
                        let fx_ = |x: i32| to.left + ((x - from.left) as f64 * to.width() as f64 / from.width() as f64) as i32;
                        let fy = |y: i32| to.top + ((y - from.top) as f64 * to.height() as f64 / from.height() as f64) as i32;
                        os::place(w.id, Rect::new(fx_(r.left), fy(r.top), fx_(r.right), fy(r.bottom)));
                        fx.push(self.arrange());
                    }
                }
            }
            Action::Release => {
                if let Some(w) = os::info(os::foreground()) {
                    self.adopted.remove(&w.id);
                    self.released.insert(w.id);
                    fx.push(self.arrange());
                }
            }
            Action::ShowZones => fx.push(Effect::ShowZones(1500)),
            Action::ToggleAuto => {
                self.auto = !self.auto;
                if self.auto {
                    fx.push(self.arrange());
                }
            }
            Action::FontUp | Action::FontDown | Action::FontReset => {
                self.font_offset = match a {
                    Action::FontUp => (self.font_offset + 1).min(20),
                    Action::FontDown => (self.font_offset - 1).max(-10),
                    _ => 0,
                };
                let _ = std::fs::write(offset_path(), self.font_offset.to_string());
                fx.push(self.arrange());
            }
            Action::Reload => fx.push(Effect::Reload),
            Action::OpenSettings => fx.push(Effect::OpenSettings),
        }
        fx
    }

    /// 창이 열리거나 닫혔을 때. 관리 대상이 달라졌으면 다시 배치한다.
    pub fn on_changed(&mut self) -> Option<Effect> {
        if !self.auto {
            return None;
        }
        let wins = self.managed();
        (Engine::signature(&wins) != self.last_sig).then(|| self.arrange())
    }

    /// 사용자가 관리 창을 끌어 놓았을 때: 놓은 자리의 칸으로 옮긴다.
    pub fn on_dragged(&mut self, id: WinId) -> Option<Effect> {
        let w = os::info(id)?;
        if !self.is_managed(&w) {
            return None;
        }
        let (x, y) = os::cursor();
        let mon = os::monitor_at(x, y);
        let n = self.on_monitor(mon).len();
        let zones = self.zones_for(mon, n.max(1));
        if let Some(i) = zones.iter().position(|z| z.contains(x, y)) {
            self.move_to_index(id, i);
        }
        Some(self.arrange())
    }
}
