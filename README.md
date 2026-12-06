# winpane — 창 자동 분할 배치

PowerShell 코딩 에이전트 터미널과 Claude·ChatGPT·Gemini·Codex 데스크톱 앱 창을 자체 분할 레이아웃에 맞춰 배치하는 Windows 도구. Rust, Win32 API만 사용(실행 파일 약 600KB, 상주 시 CPU 거의 0).

## 실행

```powershell
cargo build --release
.\target\release\winpane.exe            # 트레이에 상주
.\target\release\winpane.exe list       # 열린 창의 실행 파일·클래스·제목 (● = 관리 대상)
.\target\release\winpane.exe arrange 2x2  # 한 번만 정렬
```

트레이 아이콘 왼쪽 클릭 = 정렬, 오른쪽 클릭 = 레이아웃 선택·자동 정렬·설정·시작 프로그램 등록·종료.

## 단축키 (기본 Ctrl+Alt, 설정 `modifier`로 변경)

| 키 | 동작 |
|---|---|
| A | 지금 정렬 |
| L / Shift+L | 다음 / 이전 레이아웃 |
| 1~9 | 앞에 있는 창을 그 번호 칸으로(그 칸 창과 자리 바꿈) |
| → / ← | 다음 / 이전 칸 창과 자리 바꿈 |
| Enter | 1번 칸(주 화면)으로 |
| M | 다음 모니터로 |
| X | 앞에 있는 창을 관리에서 빼기 |
| Space | 칸 번호 보기 |
| T | 자동 정렬 켜기/끄기 |
| = / - / 0 | 터미널 글꼴 전체 키우기 / 줄이기 / 원래대로 (값은 font_offset.txt에 저장) |
| R | 설정 다시 읽기 |

관리 대상이 아닌 창도 1~9, →/←, Enter, M을 누르면 관리에 들어간다.

## 동작

- 관리 대상 창이 열리거나 닫히거나 최소화되면 남은 창으로 화면을 다시 채운다(`auto_arrange`).
- 관리 창을 마우스로 끌어 다른 칸 위에 놓으면 그 칸의 창과 자리를 바꾼다.
- 모니터마다 그 모니터에 있는 창끼리 나눈다. 세로 모니터는 자동 레이아웃의 가로세로를 바꾼다.
- 창 그림자를 빼고 보이는 테두리 기준으로 맞추고, 모니터마다 다른 DPI를 따른다.

## 설정

`%APPDATA%\winpane\config.toml`(처음 실행 때 생성). 관리할 앱(`[[apps]]`: exe·title·class·zone), 레이아웃(`[[layouts]]`: auto / grid / zones 비율), 간격, 단축키 조합.

## 한계

- 관리자 권한으로 실행된 창은 winpane도 관리자로 실행해야 옮겨진다.
- Windows Terminal의 탭은 창 하나로 취급한다. 에이전트마다 칸을 나누려면 새 창(Ctrl+Shift+N)으로 연다.
- 칸 크기를 마우스로 조절하는 기능은 아직 없다(놓으면 칸 크기로 돌아간다).
- 터미널 글꼴은 칸 폭에 `[terminal_font] columns`글자가 들어가게 창마다 맞춘다. 바뀐 창만 잠깐 앞으로 가져와 Ctrl+0, Ctrl+=, Ctrl+- 를 보낸 뒤 원래 창으로 돌아간다.
