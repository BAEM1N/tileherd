# winget 등록

첫 릴리스가 GitHub에 올라간 뒤, 설치 프로그램 주소로 매니페스트를 만든다.

```powershell
winget install wingetcreate
wingetcreate new https://github.com/OWNER/winpane/releases/download/v0.2.0/winpane-0.2.0-windows-x64-setup.exe
# 패키지 ID 예: OWNER.winpane / 설치 방식은 Inno가 자동 인식, 사용자 범위(PrivilegesRequired=lowest)
```

이후 버전은 `wingetcreate update OWNER.winpane --version X.Y.Z --urls <setup.exe 주소> --submit`.
