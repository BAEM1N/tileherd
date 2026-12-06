# 제품화 메모

## 한 줄 소개

이미 쓰고 있는 터미널과 AI 데스크톱 앱 창을 그대로 두고, 고른 앱만 내 레이아웃으로 자동 배치하는 오픈소스 창 배치 도구.

## 겨냥하는 빈자리 (2026-12 조사)

| 비교 대상 | 그쪽 방식 | winpane |
|---|---|---|
| FancyZones, Rectangle, Magnet | 사용자가 칸에 직접 끌어 넣음 | 창 개수와 앱 규칙으로 자동 배치 |
| komorebi, GlazeWM, yabai, AeroSpace, i3 | 데스크톱 전체를 타일링으로 바꿈, 설정 파일 | 고른 앱만 관리, 설정 창 |
| wmux, Claude Squad, Conductor 등 에이전트 도구 | 자기 터미널 안에서 칸 나눔 | 기존 Windows Terminal·데스크톱 앱 창을 그대로 배치 |
| (없음) | — | 칸 폭에 맞춘 터미널 글꼴 자동 조절 |

위험: PowerToys Workspaces나 GlazeWM이 앱 규칙과 GUI를 더하면 Windows 쪽 차이가 줄어든다. 글꼴 맞춤은 터미널마다 따로 붙여야 해서 유지 부담이 있다.

## 이름

`winpane`은 crates.io에 다른 프로젝트(Windows 오버레이 SDK)가 이미 쓰고 있고 Windows 전용처럼 들린다. 공개 전에 바꾼다. 조사 시점에 crates.io와 GitHub에서 비어 있던 후보: **tileherd**, **panehive**, quiltpane, tilewise, zoneling. 상표·도메인은 따로 확인한다.

## 라이선스

MIT OR Apache-2.0 (Rust 생태계 관례, SignPath Foundation 무료 서명 조건인 OSI 라이선스 충족).

## 배포

| 운영체제 | 형식 | 서명 |
|---|---|---|
| Windows | GitHub Releases(zip, Inno Setup 설치본), winget, Scoop extras | SignPath Foundation(오픈소스 무료, 완전 자동 빌드·MFA 조건) 또는 Azure Artifact Signing |
| macOS | Homebrew cask(자체 tap부터) | Apple Developer ID(연 $99) + 공증. 손쉬운 사용 권한 때문에 App Store 불가 |
| Linux | .deb, .rpm, AUR `-bin`, AppImage | — |

서명하지 않은 Windows 설치본은 SmartScreen 경고가 뜬다. 첫 공개는 서명 없이 하고 SignPath 신청을 함께 넣는다.

## 로드맵

| 판 | 내용 |
|---|---|
| 0.2 (지금) | Windows: 자동·격자·비율 레이아웃, 앱 규칙, 단축키 재지정, 설정 창, 터미널 글꼴 맞춤, 끌어 놓기 |
| 0.3 | 모니터 간 자동 분배, 레이아웃 세트 저장·불러오기(작업별), 칸 경계 끌어 크기 조절, 앱별 기본 칸 |
| 0.4 | macOS (AX API, global-hotkey/tray-icon로 단축키·트레이 공통화), iTerm2·WezTerm·kitty 글꼴 맞춤 |
| 0.5 | Linux X11, sway, Hyprland |
| 이후 | KDE KWin 스크립트, GNOME 확장, 서명·자동 업데이트 |
