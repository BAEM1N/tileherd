# winget 등록

첫 릴리스가 GitHub에 올라간 뒤, 설치 프로그램 주소로 매니페스트를 만든다.

```powershell
winget install wingetcreate
wingetcreate new https://github.com/BAEM1N/tileherd/releases/download/v0.2.0/tileherd-0.2.0-windows-x64-setup.exe
# 패키지 ID 예: BAEM1N.tileherd / 설치 방식은 Inno가 자동 인식, 사용자 범위(PrivilegesRequired=lowest)
```

이후 버전은 `wingetcreate update BAEM1N.tileherd --version X.Y.Z --urls <setup.exe 주소> --submit`.
