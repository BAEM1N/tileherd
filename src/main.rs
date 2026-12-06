#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
//! tileherd: 코딩 에이전트 터미널과 AI 데스크톱 앱 창을 자체 분할 레이아웃으로 배치한다.

mod core;
mod platform;
mod settings;

use crate::core::config;
use crate::core::engine::Engine;

const HELP: &str = "tileherd — 창 자동 분할 배치

  tileherd                     상주 실행 (트레이, 단축키, 자동 정렬). 이미 실행 중이면 설정 창
  tileherd settings            설정 창
  tileherd list                열린 창의 실행 파일·클래스·제목 (● = 관리 대상)
  tileherd arrange [레이아웃]   한 번만 정렬
  tileherd config              설정 파일 경로
  tileherd --version";

fn cmd_list() {
    let engine = Engine::new(config::load().unwrap_or_default());
    println!("{:<4} {:<26} {:<30} 제목", "관리", "실행 파일", "클래스");
    for w in platform::app_windows() {
        let mark = if engine.is_managed(&w) { "●" } else if w.minimized { "_" } else { "" };
        let title: String = w.title.chars().take(60).collect();
        println!("{:<4} {:<26} {:<30} {}", mark, w.exe, w.class, title);
    }
    println!("\n설정 파일: {}", config::path().display());
}

fn cmd_arrange(name: Option<&str>) {
    let cfg = match config::load() {
        Ok(c) => c,
        Err(e) => return eprintln!("{e}"),
    };
    let mut engine = Engine::new(cfg);
    if let Some(n) = name {
        match engine.cfg.layouts.iter().position(|l| l.name == n) {
            Some(i) => engine.layout = i,
            None => {
                let names: Vec<_> = engine.cfg.layouts.iter().map(|l| l.name.as_str()).collect();
                return eprintln!("'{n}' 레이아웃이 없습니다. 있는 것: {}", names.join(", "));
            }
        }
    }
    engine.arrange();
    println!("'{}' 레이아웃으로 {}개 창을 배치했습니다.", engine.layout().name, engine.placed_count());
}

fn main() {
    platform::attach_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // 이미 켜져 있을 때 다시 실행하면(아이콘 두 번 클릭 등) 설정 창을 연다.
        None if platform::daemon_running() => settings::run(None),
        None | Some("run") => platform::run_daemon(),
        // 옛 macOS Finder가 붙이는 프로세스 번호 인자
        Some(a) if a.starts_with("-psn_") => platform::run_daemon(),
        Some("settings") => settings::run(args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).map(String::as_str)),
        Some("list") => cmd_list(),
        Some("arrange") => cmd_arrange(args.get(1).map(String::as_str)),
        Some("config") => println!("{}", config::path().display()),
        Some("--version" | "-V") => println!("tileherd {}", env!("CARGO_PKG_VERSION")),
        _ => println!("{HELP}"),
    }
}
