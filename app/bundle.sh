#!/bin/sh
# Builds Sidestep.app in target/, signed with a stable identity so macOS keeps
# its Accessibility permission across rebuilds.
#   SIDESTEP_SIGN="<identity>" ./bundle.sh   (default: futureproof-dev)
set -e
cd "$(dirname "$0")"
cargo build --release
app=target/Sidestep.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# The icon: assets/AppIcon.png (1024 square) as drawn, at every size an
# .icns needs.
icons=$(mktemp -d)/AppIcon.iconset
mkdir -p "$icons"
cp assets/AppIcon.png "$icons/icon_512x512@2x.png"
for size in 16 32 128 256 512; do
  sips -z $size $size "$icons/icon_512x512@2x.png" --out "$icons/icon_${size}x${size}.png" >/dev/null
  [ $size -lt 512 ] && sips -z $((size * 2)) $((size * 2)) "$icons/icon_512x512@2x.png" --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/AppIcon.icns"
# With Xcode 26's actool, the Icon Composer icon (assets/Sidestep.icon) too:
# macOS 26 draws that one natively, without a plate around it. Older macOS
# keeps using AppIcon.icns.
if xcrun --find actool >/dev/null 2>&1; then
  xcrun actool assets/Sidestep.icon --compile "$app/Contents/Resources" \
    --app-icon Sidestep --platform macosx --minimum-deployment-target 14.0 \
    --output-partial-info-plist "$(mktemp -d)/icon.plist" >/dev/null
  icon_name="<key>CFBundleIconName</key><string>Sidestep</string>"
  # actool also made Sidestep.icns from it, for older macOS.
  icon_file=Sidestep
  rm "$app/Contents/Resources/AppIcon.icns"
else
  echo "note: no actool (Xcode 26); using AppIcon.png only, which macOS 26 frames"
  icon_name=""
  icon_file=AppIcon
fi
cp target/release/sidestep "$app/Contents/MacOS/sidestep"
# The built-in mods, without the type files herdr writes for editors.
rsync -a --delete --exclude 'gpui-kit.d.ts' --exclude 'jsconfig.json' ../mods/ "$app/Contents/Resources/mods/"
# The license and credits for what's built in (Rift, herdr's runtime).
cp ../LICENSE ../NOTICE "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>dev.irrg.sidestep</string>
  <key>CFBundleName</key><string>Sidestep</string>
  <key>CFBundleIconFile</key><string>$icon_file</string>
  $icon_name
  <key>CFBundleExecutable</key><string>sidestep</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.0.1</string>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSCalendarsFullAccessUsageDescription</key><string>Sidestep shows today's events from your calendars.</string>
  <key>NSAppleEventsUsageDescription</key><string>Sidestep reads your browser tabs so you can jump to one from the rail.</string>
</dict></plist>
PLIST
codesign --force --sign "${SIDESTEP_SIGN:-futureproof-dev}" --identifier dev.irrg.sidestep "$app"
echo "built $PWD/$app"
# Installed in Applications: on macOS 27 the menu bar only fully handles
# apps run from there (an app run from elsewhere gets a menu bar item that
# other tools, like Bartender, can't see). Set SIDESTEP_NO_INSTALL to skip.
if [ -z "$SIDESTEP_NO_INSTALL" ]; then
  rm -rf /Applications/Sidestep.app
  ditto "$app" /Applications/Sidestep.app
  echo "installed /Applications/Sidestep.app"
fi
