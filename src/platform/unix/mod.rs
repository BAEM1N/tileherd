//! macOS·Linux 공통: 상주 루프, 설정 창과 주고받는 소켓, 로그

mod daemon;
mod keys;
mod tray;

pub use daemon::run_daemon;

use super::DaemonMsg;
use crate::core::config;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

/// 상주 프로그램이 듣는 소켓. 경로 길이 제한(약 100바이트) 때문에 실행용 임시 폴더를 먼저 쓴다.
fn socket_path() -> PathBuf {
    if let Some(d) = std::env::var_os("XDG_RUNTIME_DIR") {
        return PathBuf::from(d).join("tileherd.sock");
    }
    let tmp = std::env::temp_dir().join(format!("tileherd-{}.sock", uid()));
    if tmp.as_os_str().len() < 100 {
        return tmp;
    }
    config::dir().join("daemon.sock")
}

fn uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(std::env::var_os("HOME").unwrap_or_else(|| "/".into())).map(|m| m.uid()).unwrap_or(0)
}

fn send(b: u8) -> bool {
    match UnixStream::connect(socket_path()) {
        Ok(mut s) => {
            let _ = s.set_write_timeout(Some(Duration::from_millis(300)));
            s.write_all(&[b]).is_ok()
        }
        Err(_) => false,
    }
}

pub fn daemon_running() -> bool {
    send(b'p')
}

pub fn notify_daemon(msg: DaemonMsg) {
    send(match msg {
        DaemonMsg::Reload => b'r',
        DaemonMsg::SuspendHotkeys => b's',
        DaemonMsg::ResumeHotkeys => b'u',
    });
}

/// 소켓을 연다. 이미 다른 상주 프로그램이 듣고 있으면 None.
fn listen() -> Option<UnixListener> {
    let p = socket_path();
    if UnixStream::connect(&p).is_ok() {
        return None;
    }
    let _ = std::fs::remove_file(&p);
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let l = UnixListener::bind(&p).ok()?;
    l.set_nonblocking(true).ok()?;
    Some(l)
}

/// 쌓인 알림을 꺼낸다.
fn incoming(l: &UnixListener) -> Vec<DaemonMsg> {
    let mut out = Vec::new();
    while let Ok((mut s, _)) = l.accept() {
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
        let mut buf = [0u8; 16];
        let n = s.read(&mut buf).unwrap_or(0);
        for b in &buf[..n] {
            match b {
                b'r' => out.push(DaemonMsg::Reload),
                b's' => out.push(DaemonMsg::SuspendHotkeys),
                b'u' => out.push(DaemonMsg::ResumeHotkeys),
                _ => {}
            }
        }
    }
    out
}

pub fn log(msg: &str) {
    eprintln!("{msg}");
    let _ = std::fs::create_dir_all(config::dir());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(config::dir().join("tileherd.log")) {
        let _ = writeln!(f, "{msg}");
    }
}

pub fn open_settings() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg("settings").spawn();
    }
}

/// 트레이 아이콘: 네 칸 격자(RGBA)
pub fn icon_rgba(size: usize, rgb: [u8; 3]) -> Vec<u8> {
    let mut px = vec![0u8; size * size * 4];
    let (lo, hi) = (size / 16, size - 1 - size / 16);
    let (m0, m1) = (size / 2 - 1, size / 2);
    for y in 0..size {
        for x in 0..size {
            let edge = |v: usize| v < lo || v > hi || v == m0 || v == m1;
            if !(edge(x) || edge(y)) {
                let i = (y * size + x) * 4;
                px[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 0xFF]);
            }
        }
    }
    px
}
