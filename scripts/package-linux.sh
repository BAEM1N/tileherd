#!/usr/bin/env bash
# Linux 배포본: dist/tileherd-<버전>-linux-<arch>.tar.gz 와 .deb
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arch=$(uname -m)
cargo build --release --locked

name="tileherd-$version-linux-$arch"
stage="dist/$name"
rm -rf "$stage"
mkdir -p "$stage"
cp target/release/tileherd README.md README.ko.md LICENSE-MIT LICENSE-APACHE "$stage/"
cp packaging/linux/tileherd.desktop assets/tileherd.png "$stage/"
cat > "$stage/install.sh" <<'SH'
#!/usr/bin/env bash
# 사용자 폴더(~/.local)에 설치. 지우려면: ./install.sh --uninstall
set -e
cd "$(dirname "$0")"
bin="$HOME/.local/bin"; apps="$HOME/.local/share/applications"; icons="$HOME/.local/share/icons/hicolor/256x256/apps"
if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$bin/tileherd" "$apps/tileherd.desktop" "$icons/tileherd.png" "$HOME/.config/autostart/tileherd.desktop"
  echo "지웠습니다."; exit 0
fi
mkdir -p "$bin" "$apps" "$icons"
install -m 755 tileherd "$bin/tileherd"
install -m 644 tileherd.png "$icons/tileherd.png"
sed "s#^Exec=tileherd#Exec=$bin/tileherd#" tileherd.desktop > "$apps/tileherd.desktop"
echo "설치했습니다: $bin/tileherd  (앱 메뉴에서 tileherd 실행)"
SH
chmod +x "$stage/install.sh"
tar -C dist -czf "dist/$name.tar.gz" "$name"
sha256sum "dist/$name.tar.gz" | sed "s#dist/##" > "dist/$name.tar.gz.sha256"

if command -v cargo-deb >/dev/null; then
  deb=$(cargo deb --no-build --output dist/ | tail -1)
  sha256sum "$deb" | sed "s#dist/##" > "$deb.sha256"
  echo "deb: $deb"
fi
echo "tar: dist/$name.tar.gz"
