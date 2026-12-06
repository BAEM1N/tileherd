//! macOS·Linux 상주 루프: 전역 단축키, 트레이, 설정 창 알림, 창 변화 감시(가벼운 주기 검사)

use super::{incoming, keys, listen, log, open_settings, socket_path, tray};
use crate::core::config;
use crate::core::engine::{Effect, Engine};
use crate::core::hotkey::{self, Action, Combo};
use crate::platform::{self as os, DaemonMsg};
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::time::{Duration, Instant};

/// 창 목록을 훑는 간격. 바뀐 게 보이면 잠시 더 기다렸다가(몰려 오는 변화를 한 번에) 다시 배치한다.
const POLL: Duration = Duration::from_millis(400);
const SETTLE: Duration = Duration::from_millis(300);

struct Daemon {
    engine: Engine,
    manager: Option<GlobalHotKeyManager>,
    keys: Vec<(Action, Combo)>,
    bound: Vec<(u32, Action, HotKey)>,
    tray: Option<tray::Tray>,
    permission_missing: bool,
    quit: bool,
}

impl Daemon {
    fn register(&mut self) {
        self.keys = hotkey::effective(&self.engine.cfg.modifier, &self.engine.cfg.hotkeys);
        let Some(m) = &self.manager else { return };
        let (mut failed, mut dup) = (Vec::new(), Vec::new());
        for (i, (a, c)) in self.keys.iter().enumerate() {
            if self.keys[..i].iter().any(|(_, p)| p == c) {
                dup.push(c.to_string());
                continue;
            }
            match keys::hotkey(c) {
                Some(h) if m.register(h).is_ok() => self.bound.push((h.id(), *a, h)),
                _ => failed.push(c.to_string()),
            }
        }
        if !failed.is_empty() {
            log(&format!("다른 프로그램이 쓰고 있어 등록하지 못한 단축키: {}", failed.join(", ")));
        }
        if !dup.is_empty() {
            log(&format!("두 동작에 겹쳐 앞 동작에만 등록한 단축키: {}", dup.join(", ")));
        }
    }

    fn unregister(&mut self) {
        if let Some(m) = &self.manager {
            for (_, _, h) in self.bound.drain(..) {
                let _ = m.unregister(h);
            }
        }
    }

    fn state(&self) -> tray::State {
        tray::State {
            layouts: self.engine.cfg.layouts.iter().map(|l| l.name.clone()).collect(),
            current: self.engine.layout,
            auto: self.engine.auto,
            startup: os::startup_enabled(),
            keys: self.keys.clone(),
            permission_missing: self.permission_missing,
        }
    }

    fn refresh_tray(&self) {
        if let Some(t) = &self.tray {
            t.update(&self.state());
        }
    }

    fn apply(&mut self, fx: Vec<Effect>) {
        for e in fx {
            match e {
                // 터미널 글꼴 맞춤은 아직 Windows Terminal만
                Effect::Placed(_) => {}
                Effect::ShowZones(ms) => {
                    let labels = self.engine.zone_labels();
                    os::show_zones(&labels, ms);
                }
                Effect::Reload => self.reload(),
                Effect::OpenSettings => open_settings(),
            }
        }
        self.refresh_tray();
    }

    fn run(&mut self, a: Action) {
        let fx = self.engine.run(a);
        self.apply(fx);
    }

    fn reload(&mut self) {
        match config::load() {
            Ok(cfg) => {
                self.engine.set_config(cfg);
                self.unregister();
                self.register();
                let fx = vec![self.engine.arrange(), Effect::ShowZones(900)];
                self.apply(fx);
            }
            Err(e) => log(&e),
        }
    }

    fn on_tray(&mut self, c: tray::Cmd) {
        match c {
            tray::Cmd::Run(a) => self.run(a),
            tray::Cmd::Layout(n) => {
                self.engine.layout = n.min(self.engine.cfg.layouts.len().saturating_sub(1));
                let fx = vec![self.engine.arrange(), Effect::ShowZones(900)];
                self.apply(fx);
            }
            tray::Cmd::Startup => {
                os::set_startup(!os::startup_enabled());
                self.refresh_tray();
            }
            tray::Cmd::Permission => {
                os::request_permission(true);
            }
            tray::Cmd::Quit => self.quit = true,
        }
    }
}

pub fn run_daemon() {
    let Some(listener) = listen() else {
        eprintln!("tileherd이 이미 실행 중입니다.");
        return;
    };
    let warnings = match os::init() {
        Ok(w) => w,
        Err(e) => {
            log(&e);
            let _ = std::fs::remove_file(socket_path());
            return;
        }
    };
    for w in &warnings {
        log(w);
    }
    let cfg = config::load().unwrap_or_else(|e| {
        log(&e);
        config::default_config()
    });
    let manager = match GlobalHotKeyManager::new() {
        Ok(m) => Some(m),
        Err(e) => {
            log(&format!("전역 단축키를 쓸 수 없습니다: {e}"));
            None
        }
    };
    let mut d = Daemon {
        engine: Engine::new(cfg),
        manager,
        keys: Vec::new(),
        bound: Vec::new(),
        tray: None,
        permission_missing: !os::request_permission(false),
        quit: false,
    };
    d.register();
    d.tray = match tray::Tray::new(&d.state()) {
        Ok(t) => Some(t),
        Err(e) => {
            log(&format!("트레이 아이콘을 만들 수 없어 단축키로만 씁니다: {e}"));
            None
        }
    };
    if d.engine.auto {
        let fx = vec![d.engine.arrange()];
        d.apply(fx);
    }
    log(&format!("tileherd {} 시작 ({}개 창 관리)", env!("CARGO_PKG_VERSION"), d.engine.placed_count()));

    let mut token = os::change_token();
    let mut dirty: Option<Instant> = None;
    let mut next_poll = Instant::now() + POLL;
    let mut next_perm = Instant::now() + Duration::from_secs(2);
    while !d.quit {
        os::pump(Duration::from_millis(40));

        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state() == HotKeyState::Pressed {
                if let Some(a) = d.bound.iter().find(|b| b.0 == ev.id()).map(|b| b.1) {
                    d.run(a);
                }
            }
        }
        for c in tray::poll() {
            d.on_tray(c);
        }
        for m in incoming(&listener) {
            match m {
                DaemonMsg::Reload => d.reload(),
                DaemonMsg::SuspendHotkeys => d.unregister(),
                DaemonMsg::ResumeHotkeys => {
                    if d.bound.is_empty() {
                        d.register();
                    }
                }
            }
        }

        let now = Instant::now();
        if now >= next_poll {
            next_poll = now + POLL;
            let t = os::change_token();
            if t != token {
                token = t;
                dirty = Some(now);
            }
        }
        if dirty.is_some_and(|t0| now.duration_since(t0) >= SETTLE) {
            dirty = None;
            if let Some(e) = d.engine.on_changed() {
                d.apply(vec![e]);
            }
            token = os::change_token();
        }
        if d.permission_missing && now >= next_perm {
            next_perm = now + Duration::from_secs(2);
            if os::request_permission(false) {
                d.permission_missing = false;
                log("손쉬운 사용 권한을 받았습니다.");
                let fx = vec![d.engine.arrange()];
                d.apply(fx);
            }
        }
    }
    d.unregister();
    let _ = std::fs::remove_file(socket_path());
}
