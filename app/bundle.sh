#!/bin/sh
# Builds marmot.app in target/, signed with a stable identity so macOS keeps
# its Accessibility permission across rebuilds.
#   MARMOT_SIGN="<identity>" ./bundle.sh   (default: futureproof-dev)
set -e
cd "$(dirname "$0")"
cargo build --release
app=target/marmot.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/release/marmot "$app/Contents/MacOS/marmot"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>dev.irrg.marmot</string>
  <key>CFBundleName</key><string>marmot</string>
  <key>CFBundleExecutable</key><string>marmot</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.0.1</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign "${MARMOT_SIGN:-futureproof-dev}" --identifier dev.irrg.marmot "$app"
echo "built $PWD/$app"
