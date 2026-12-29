#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
kind=${1:-release}
app=target/TRACK.app
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
rm -f "$app/Contents/MacOS/track"
case "$kind" in
universal)
  for arch in aarch64 x86_64; do
    cargo build --release --locked --target "$arch-apple-darwin"
  done
  lipo -create -output "$app/Contents/MacOS/track" \
    target/aarch64-apple-darwin/release/track target/x86_64-apple-darwin/release/track
  ;;
dev)
  cargo build
  cp target/debug/track "$app/Contents/MacOS/track"
  ;;
release)
  cargo build --release
  cp target/release/track "$app/Contents/MacOS/track"
  ;;
*)
  echo "usage: $0 [release|dev|universal]" >&2
  exit 2
  ;;
esac
cp platforms/macos/AppIcon.icns "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>TRACK</string>
<key>CFBundleIdentifier</key><string>dev.track.desktop</string>
<key>CFBundleExecutable</key><string>track</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>NSHumanReadableCopyright</key><string>Copyright © 2026 izanmaizan. MIT License.</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>TRACK listens only while you dictate, and writes what you say on the drawing.</string>
<key>NSSpeechRecognitionUsageDescription</key><string>TRACK turns your speech into text on the drawing. It happens on this Mac unless you allow Apple's servers in Settings.</string>
</dict></plist>
PLIST
codesign --force --sign - "$app"
echo "$app"
