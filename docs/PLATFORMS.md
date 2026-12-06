# macOS·Linux 지원 계획

## 구조

| 부분 | 위치 | 운영체제 |
|---|---|---|
| 설정, 레이아웃 계산, 배치 순서, 단축키 정의 | `src/core/` | 공통 |
| 설정 창 (egui) | `src/settings/` | 공통 — 지금도 세 운영체제에서 빌드된다 |
| 창 목록·이동, 모니터, 상주 실행(트레이·단축키·창 사건) | `src/platform/<os>/` | 운영체제마다 |

새 플랫폼은 `src/platform/unsupported.rs`와 같은 함수(`app_windows`, `monitors`, `place`, `visual_rect`, `foreground`, `cursor`, `run_daemon`, `notify_daemon` 등)를 채우면 된다. 엔진(`core::engine`)은 그대로 쓴다.

CI가 Windows·macOS·Linux에서 `cargo test`와 `clippy`를 돌려 공통 부분이 깨지지 않게 막는다.

## macOS

| 항목 | 방법 |
|---|---|
| 창 목록 | `CGWindowListCopyWindowInfo`로 위치·소유 앱, AXUIElement(`kAXWindowsAttribute`)로 조작 대상 |
| 이동·크기 | `kAXPositionAttribute`, `kAXSizeAttribute` (objc2-application-services) |
| AX 창 ↔ CGWindowID | 공개 API가 없어 `_AXUIElementGetWindow`(비공개, AeroSpace와 같은 방식) |
| 권한 | 손쉬운 사용(TCC). 서명이 바뀌면 권한이 풀리므로 Developer ID 고정 서명 필요 |
| 창 사건 | `AXObserver`(창 생성·소멸·최소화·이동 끝) |
| 단축키·트레이 | `global-hotkey`, `tray-icon` (tauri-apps) |
| 하지 않는 것 | Spaces 조작, SIP 해제가 필요한 기능(yabai식 scripting addition) |
| 터미널 글꼴 | iTerm2(Python API/AppleScript), WezTerm(`wezterm cli`), kitty(`kitty @ set-font-size`)부터 |

## Linux

| 환경 | 방법 | 우선순위 |
|---|---|---|
| X11 | EWMH `_NET_CLIENT_LIST`, `_NET_WM_PID`, `WM_CLASS`, `_NET_MOVERESIZE_WINDOW`, `_NET_FRAME_EXTENTS` (x11rb) | 1 |
| sway | IPC (`swayipc`) — floating으로 옮겨 배치하거나 tiling 트리 조작 | 2 |
| Hyprland | `hyprctl` 소켓 | 2 |
| KDE Plasma (Wayland) | KWin 스크립트를 D-Bus(`zbus`)로 넣기 | 3 |
| GNOME (Wayland) | Shell 확장(JS)을 따로 만든다 | 4 |

Wayland에는 다른 앱 창을 옮기는 공통 프로토콜이 없다. 전역 단축키는 X11에서는 `global-hotkey`, Wayland에서는 컴포지터 바인딩이나 xdg-desktop-portal GlobalShortcuts를 쓴다. Flatpak은 다른 앱 창을 다룰 수 없어 배포 형식으로 쓰지 않는다(.deb, .rpm, AUR, AppImage).
