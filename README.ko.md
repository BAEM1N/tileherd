# tileherd

**AI 에이전트 터미널과 데스크톱 앱 창을 내가 정한 분할 레이아웃으로 자동 배치합니다.**

터미널에서 Claude Code, Codex, Gemini CLI 세션을 여럿 띄우고 Claude, ChatGPT, Gemini 데스크톱 앱까지 함께 쓰고 있다면, tileherd이 그 창들을 칸에 맞춰 정리해 둡니다. 화면 전체를 타일링 창 관리자로 바꾸지 않고, 고른 앱의 창만 다룹니다.

> 지원: **Windows** 10/11, **macOS** 11 이상(손쉬운 사용 API, 시험판 — 실제 Mac에서 아직 충분히 써 보지 않음), **Linux** X11 세션(GNOME Xorg, KDE, Xfce, Cinnamon, MATE, Openbox, i3 등 EWMH 창 관리자). Wayland는 아직 지원하지 않습니다. 자세한 내용은 [docs/PLATFORMS.md](docs/PLATFORMS.md).

![설정 창 – 레이아웃](docs/images/settings-layouts.png)

## 기능

- **앱 규칙**: 실행 파일, 창 제목, 클래스로 고른 앱만 관리하고 나머지 창은 건드리지 않습니다.
- **자동 분할**: 모니터마다 창 개수에 맞춰 나눕니다. 3개면 3열, 5개면 위 3칸·아래 2칸, 10개면 3·3·4로 나누고, 세로 모니터에서는 가로세로를 바꿉니다.
- **나만의 레이아웃**: 같은 크기 격자로 나누거나 비율로 칸을 직접 정하고, 단축키로 레이아웃을 바꿔 씁니다.
- **다시 채우기**: 관리하는 창이 열리거나 닫히거나 최소화되면 남은 창으로 화면을 다시 채웁니다.
- **끌어 놓아 자리 바꾸기**(Windows): 창을 다른 칸 위에 놓으면 그 칸의 창과 자리를 바꿉니다.
- **터미널 글꼴 맞춤**: Windows Terminal 글꼴 크기를 칸 폭에 맞추고, 단축키로 모든 터미널을 한꺼번에 키우거나 줄입니다.
- **설정 창**: 지금 열린 창 목록에서 관리할 앱을 고르고, 레이아웃을 작은 그림과 미리 보기로 보며 고치고, 단축키는 직접 눌러서 정합니다.
- **단축키 충돌 검사**: 두 동작이 같은 키를 쓰면 표시하고(맞바꾸기·끄기를 바로 고를 수 있고, 정리 전에는 저장이 막힘), Windows나 다른 프로그램이 이미 쓰는 키도 찾아 줍니다.

## 설치와 실행

[릴리스](https://github.com/BAEM1N/tileherd/releases)에서 받습니다.

| 운영체제 | 파일 |
|---|---|
| Windows (x64, arm64) | 설치 프로그램 `…-setup.exe`, 설치 없이 쓰는 `.exe`, `.zip` |
| macOS (Apple Silicon, Intel 공용) | `…-macos-universal.dmg` — 열어서 tileherd를 Applications로 끌어 놓기 |
| Linux (x86_64, aarch64) | `.deb`, 또는 `.tar.gz`를 풀고 `./install.sh`(`~/.local`에 설치) |

이미 실행 중일 때 tileherd를 다시 실행하면 설정 창이 열립니다.

**macOS 처음 실행.** 아직 Apple 공증을 받지 않아 첫 실행이 막힙니다. tileherd.app을 오른쪽 클릭 → 열기를 누르거나 `xattr -dr com.apple.quarantine /Applications/tileherd.app`을 실행하세요. 그다음 시스템 설정 → 개인정보 보호 및 보안 → **손쉬운 사용**에서 tileherd를 켭니다(켤 때까지 메뉴 막대 아이콘에 안내가 뜹니다). 새 판으로 바꾼 뒤에는 이 권한을 껐다 켜야 할 수 있습니다.

**Linux.** X11(Xorg) 세션으로 로그인하세요. GNOME에서 트레이 아이콘을 보려면 AppIndicator 확장이 필요합니다(단축키는 확장 없이도 됩니다).

직접 빌드:

```powershell
cargo build --release
.\target\release\tileherd.exe            # 트레이에 상주
.\target\release\tileherd.exe settings   # 설정 창
```

## 기본 단축키 (Ctrl+Alt + …, 설정 창에서 모두 바꿀 수 있음)

A 정렬 · L 다음 레이아웃 · Shift+L 이전 레이아웃 · 1~9 그 칸으로 · →/← 옆 칸과 자리 바꾸기 · Enter 1번 칸으로 · M 다음 모니터로 · X 관리에서 빼기 · Space 칸 번호 보기 · T 자동 정렬 켜기/끄기 · =/-/0 터미널 글꼴 키우기/줄이기/원래대로 · S 설정 창 · R 설정 다시 읽기

## 한계

- Windows: 관리자 권한으로 실행된 창을 옮기려면 tileherd도 관리자 권한으로 실행해야 합니다.
- 터미널 글꼴 맞춤, 칸 번호 보기, 끌어 놓아 자리 바꾸기는 아직 Windows만 됩니다.
- macOS: 전체 화면 창과 다른 Spaces의 창은 건드리지 않습니다. Linux: Wayland 세션은 아직 지원하지 않습니다.
- Windows Terminal의 탭은 창 하나로 칩니다. 에이전트마다 칸을 따로 주려면 새 창(Ctrl+Shift+N)으로 엽니다.
- 칸 경계를 마우스로 끌어 크기를 바꾸는 기능은 아직 없습니다.

## 라이선스

MIT 또는 Apache-2.0 중 하나를 골라 쓸 수 있습니다.
