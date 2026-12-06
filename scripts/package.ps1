# Windows 배포본 만들기: dist/tileherd-<버전>-windows-<arch>.zip (+ Inno Setup이 있으면 설치 프로그램)
param([string]$Target = "x86_64-pc-windows-msvc")
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$arch = if ($Target -like "aarch64*") { "arm64" } else { "x64" }
cargo build --release --locked --target $Target
if ($LASTEXITCODE -ne 0) { throw "빌드 실패" }
$name = "tileherd-$version-windows-$arch"
$stage = Join-Path "dist" $name
Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "target/$Target/release/tileherd.exe", README.md, README.ko.md, LICENSE-MIT, LICENSE-APACHE $stage
$zip = "dist/$name.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path "$stage/*" -DestinationPath $zip
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
"$hash  $name.zip" | Set-Content "$zip.sha256" -Encoding ascii
Write-Host "zip: $zip ($hash)"

# 설치 없이 바로 쓰는 단일 실행 파일
$portable = "dist/$name.exe"
Copy-Item "target/$Target/release/tileherd.exe" $portable -Force
$phash = (Get-FileHash $portable -Algorithm SHA256).Hash.ToLower()
"$phash  $name.exe" | Set-Content "$portable.sha256" -Encoding ascii
Write-Host "exe: $portable"

$iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($iscc) {
  & $iscc /Qp "/DAppVersion=$version" "/DArch=$arch" "/DSourceDir=$root\$stage" "/O$root\dist" packaging\windows\tileherd.iss
  Write-Host "installer: dist/tileherd-$version-windows-$arch-setup.exe"
} else {
  Write-Host "Inno Setup이 없어 설치 프로그램은 건너뜀 (CI에서 만든다)"
}
