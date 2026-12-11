#!/bin/sh
# Builds Sidestep.app in target/, signed with a stable identity so macOS keeps
# its Accessibility permission across rebuilds.
#   SIDESTEP_SIGN="<identity>" ./bundle.sh   (default: futureproof-dev)
set -e
cd "$(dirname "$0")"
cargo build --release
app=target/Sidestep.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/release/sidestep "$app/Contents/MacOS/sidestep"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>dev.irrg.sidestep</string>
  <key>CFBundleName</key><string>Sidestep</string>
  <key>CFBundleExecutable</key><string>sidestep</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.0.1</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSCalendarsFullAccessUsageDescription</key><string>Sidestep shows today's events from your calendars.</string>
  <key>NSAppleEventsUsageDescription</key><string>Sidestep reads your browser tabs so you can jump to one from the rail.</string>
</dict></plist>
PLIST
codesign --force --sign "${SIDESTEP_SIGN:-futureproof-dev}" --identifier dev.irrg.sidestep "$app"
echo "built $PWD/$app"
