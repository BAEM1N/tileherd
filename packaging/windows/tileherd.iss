; Inno Setup 6 스크립트. scripts/package.ps1 또는 CI가 /DAppVersion /DArch /DSourceDir 를 넘긴다.
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif

[Setup]
AppId={{6B0F3C1E-5E7A-4E55-9C2A-7A3D1F0B9A21}
AppName=tileherd
AppVersion={#AppVersion}
AppPublisher=tileherd contributors
AppPublisherURL=https://github.com/BAEM1N/tileherd
DefaultDirName={localappdata}\Programs\tileherd
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputBaseFilename=tileherd-{#AppVersion}-windows-{#Arch}-setup
SetupIconFile=..\..\assets\tileherd.ico
UninstallDisplayIcon={app}\tileherd.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif

[Languages]
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "startup"; Description: "Windows 시작 시 실행 / Start with Windows"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{userprograms}\tileherd"; Filename: "{app}\tileherd.exe"
Name: "{userprograms}\tileherd 설정"; Filename: "{app}\tileherd.exe"; Parameters: "settings"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "tileherd"; ValueData: """{app}\tileherd.exe"""; Tasks: startup; Flags: uninsdeletevalue

[Run]
Filename: "{app}\tileherd.exe"; Description: "tileherd 실행 / Launch tileherd"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/IM tileherd.exe /F"; Flags: runhidden; RunOnceId: "KillWinpane"
