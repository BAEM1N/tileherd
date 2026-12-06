# 운영체제별 지원

## 구조

| 부분 | 위치 | 운영체제 |
|---|---|---|
| 설정, 레이아웃 계산, 배치 순서, 단축키 정의 | `src/core/` | 공통 |
| 설정 창 (egui) | `src/settings/` | 공통 |
| 상주 루프: 전역 단축키(global-hotkey), 트레이(tray-icon), 설정 창 알림(유닉스 소켓), 창 변화 주기 검사 | `src/platform/unix/` | macOS·Linux 공통 |
| 창 목록·이동, 모니터, 시작 프로그램 | `src/platform/<os>/` | 운영체제마다 |

Windows는 Win32 메시지 루프와 WinEvent 훅을 쓰는 자체 상주 루프(`platform/windows/daemon.rs`)를 쓴다.
macOS·Linux 상주 루프는 0.4초마다 값싼 '변화 표시값'(`change_token`)만 계산하고, 바뀌었을 때만 엔진에 다시 배치를 맡긴다.

CI가 Windows·macOS·Linux에서 `cargo test`와 `clippy -D warnings`를 돌린다.

## 지금 되는 것

| 기능 | Windows | macOS | Linux (X11) |
|---|---|---|---|
| 앱 규칙, 자동·격자·비율 레이아웃 | ✓ | ✓ | ✓ |
| 열고 닫을 때 다시 채우기 | ✓ (사건 훅) | ✓ (주기 검사) | ✓ (주기 검사) |
| 전역 단축키 | ✓ | ✓ (Cmd = Win) | ✓ (Super = Win) |
| 트레이 메뉴 | ✓ | ✓ 메뉴 막대 | ✓ StatusNotifierItem |
| 설정 창 | ✓ | ✓ | ✓ |
| 단축키 외부 충돌 검사 | ✓ | — | — (창 관리자 단축키와 겹치면 로그에 남김) |
| 끌어 놓아 자리 바꾸기 | ✓ | — | — |
| 칸 번호 보기 | ✓ | — | — |
| 터미널 글꼴 맞춤 | ✓ Windows Terminal | — | — |
| 로그인 시 실행 | 레지스트리 Run | LaunchAgent | `~/.config/autostart` |

확인한 환경: Windows 11. Linux는 Xvfb + Openbox에서 목록·배치·자동 다시 채우기·단축키를 확인했다. macOS는 CI 빌드만 했고 실제 Mac에서는 아직 써 보지 않았다.

## macOS

| 항목 | 방법 |
|---|---|
| 창 목록 | `NSWorkspace` 보통 앱 → AX `AXWindows`(표준 창만), 앞뒤 순서는 `CGWindowListCopyWindowInfo` |
| 창 번호 | `_AXUIElementGetWindow`(비공개, AeroSpace·Rectangle·yabai도 사용) |
| 이동·크기 | `AXSize` → `AXPosition` → `AXSize` (화면 끝에서 잘리지 않게) |
| 모니터 | `NSScreen` (`visibleFrame` = 메뉴 막대·Dock 제외) |
| 권한 | 손쉬운 사용(TCC). 서명이 바뀌면 권한을 다시 줘야 해서 Developer ID 고정 서명이 필요 |
| 하지 않는 것 | Spaces 조작, SIP 해제가 필요한 기능 |
| 배포 | universal `.app` → `.dmg`(ad-hoc 서명). Developer ID·공증, Homebrew cask는 다음 |

## Linux

| 환경 | 방법 | 상태 |
|---|---|---|
| X11 | EWMH `_NET_CLIENT_LIST_STACKING`, `_NET_WM_PID`(→ `/proc/<pid>/exe`), `WM_CLASS`, `_NET_MOVERESIZE_WINDOW`, `_NET_FRAME_EXTENTS`·`_GTK_FRAME_EXTENTS`, RandR 모니터 (x11rb) | 됨 |
| sway | IPC (`swayipc`) | 계획 |
| Hyprland | `hyprctl` 소켓 | 계획 |
| KDE Plasma (Wayland) | KWin 스크립트를 D-Bus로 넣기 | 계획 |
| GNOME (Wayland) | Shell 확장(JS) | 계획 |

Wayland에는 다른 앱 창을 옮기는 공통 프로토콜이 없다. Flatpak은 다른 앱 창을 다룰 수 없어 배포 형식으로 쓰지 않는다. 배포는 `.deb`와 `.tar.gz`(사용자 폴더 설치 스크립트 포함), 다음은 AUR·`.rpm`·AppImage.
