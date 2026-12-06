#!/usr/bin/env bash
# macOS 배포본: dist/tileherd-<버전>-macos-universal.dmg (+ .zip)
# Apple Silicon·Intel 둘 다 도는 universal 바이너리를 .app으로 묶는다.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
for t in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release --locked --target "$t"
done

name="tileherd-$version-macos-universal"
stage="dist/$name"
app="$stage/tileherd.app"
rm -rf "$stage" "dist/$name.dmg" "dist/$name.zip"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/tileherd" \
  target/aarch64-apple-darwin/release/tileherd target/x86_64-apple-darwin/release/tileherd
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"

# 아이콘: 256px PNG에서 iconset → icns
iconset=$(mktemp -d)/tileherd.iconset
mkdir -p "$iconset"
for s in 16 32 128 256; do
  sips -z $s $s assets/tileherd.png --out "$iconset/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2)); [ $d -le 256 ] && sips -z $d $d assets/tileherd.png --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/tileherd.icns"

# 서명: Developer ID가 없으면 ad-hoc 서명(Apple Silicon에서 실행하려면 최소한 필요)
identity="${MACOS_SIGN_IDENTITY:--}"
codesign --force --deep --options runtime --sign "$identity" "$app"
codesign --verify --verbose "$app"

cp README.md README.ko.md LICENSE-MIT LICENSE-APACHE "$stage/"
ln -s /Applications "$stage/Applications"
hdiutil create -volname "tileherd $version" -srcfolder "$stage" -ov -format UDZO "dist/$name.dmg" >/dev/null
(cd "$stage" && ditto -c -k --keepParent tileherd.app "../$name.zip")
for f in "dist/$name.dmg" "dist/$name.zip"; do
  shasum -a 256 "$f" | sed "s#dist/##" > "$f.sha256"
done
echo "dmg: dist/$name.dmg"
