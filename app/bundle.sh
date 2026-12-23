#!/bin/sh
# Builds Managr.app in target/, signed with a stable identity so macOS keeps
# its Accessibility permission across rebuilds.
#   MANAGR_SIGN="<identity>" ./bundle.sh   (default: futureproof-dev)
set -e
cd "$(dirname "$0")"
cargo build --release
app=target/Managr.app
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
# With Xcode 26's actool, the Icon Composer icon (assets/Managr.icon) too:
# macOS 26 draws that one natively, without a plate around it. Older macOS
# keeps using AppIcon.icns.
if xcrun --find actool >/dev/null 2>&1; then
  xcrun actool assets/Managr.icon --compile "$app/Contents/Resources" \
    --app-icon Managr --platform macosx --minimum-deployment-target 14.0 \
    --output-partial-info-plist "$(mktemp -d)/icon.plist" >/dev/null
  icon_name="<key>CFBundleIconName</key><string>Managr</string>"
  # actool also made Managr.icns from it, for older macOS.
  icon_file=Managr
  rm "$app/Contents/Resources/AppIcon.icns"
else
  echo "note: no actool (Xcode 26); using AppIcon.png only, which macOS 26 frames"
  icon_name=""
  icon_file=AppIcon
fi
cp target/release/managr "$app/Contents/MacOS/managr"
# The built-in mods, without the repo's type files for editors: this
# program writes its own, exactly what herdr's runtime writes beside a mod
# when it loads it. Then a load writes nothing, and the app stays sealed.
rsync -a --delete --exclude 'gpui-kit.d.ts' --exclude 'jsconfig.json' ../mods/ "$app/Contents/Resources/mods/"
target/release/managr --bundle-types "$app/Contents/Resources/mods" >/dev/null
# The managr Agent Skill for Claude Code, which Preferences installs on a
# click (the program carries the same text; this copy is for reading).
mkdir -p "$app/Contents/Resources/skill"
cp skill/SKILL.md "$app/Contents/Resources/skill/SKILL.md"
# The license and credits for what's built in (Rift's rift-sys, herdr's runtime).
cp ../LICENSE ../NOTICE "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>dev.irrg.managr</string>
  <key>CFBundleName</key><string>Managr</string>
  <key>CFBundleIconFile</key><string>$icon_file</string>
  $icon_name
  <key>CFBundleExecutable</key><string>managr</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.0.1</string>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <!-- An agent: no Dock icon and not in ⌘-Tab, even during launch (main.rs
       keeps it one; tiles and Preferences become regular apps of their own). -->
  <key>LSUIElement</key><true/>
  <!-- managr://open/<mod>: a launchable mod's tile, and nothing else
       (open_url.rs; decision 0035). -->
  <key>CFBundleURLTypes</key><array><dict>
    <key>CFBundleURLName</key><string>dev.irrg.managr.open</string>
    <key>CFBundleURLSchemes</key><array><string>managr</string></array>
  </dict></array>
  <key>NSCalendarsFullAccessUsageDescription</key><string>Managr shows today's events from your calendars.</string>
  <key>NSAppleEventsUsageDescription</key><string>Managr reads your browser tabs so you can jump to one from the rail.</string>
  <!-- Location only for the Wi-Fi network's name (macOS hides it
       otherwise), asked the first time a mod calls wifiName(). -->
  <key>NSLocationUsageDescription</key><string>Managr reads your Wi-Fi network's name for mods that show it. macOS only gives an app the network's name with Location access. Managr doesn't use or store your location.</string>
  <key>NSLocationWhenInUseUsageDescription</key><string>Managr reads your Wi-Fi network's name for mods that show it. macOS only gives an app the network's name with Location access. Managr doesn't use or store your location.</string>
</dict></plist>
PLIST
# The hardened runtime (with library validation), allowing only what
# Managr.entitlements lists: Apple Events, calendars and Location.
codesign --force --options runtime --entitlements Managr.entitlements \
  --sign "${MANAGR_SIGN:-futureproof-dev}" --identifier dev.irrg.managr "$app"
# Loading the built-ins must write nothing into the signed app (it would
# break the seal): write the editor files again, which writes nothing when
# they're current, and check the seal.
again=$(target/release/managr --bundle-types "$app/Contents/Resources/mods") || { echo "bundle.sh: --bundle-types failed" >&2; exit 1; }
[ -z "$again" ] || { echo "bundle.sh: loading built-in mods would write into the app: $again" >&2; exit 1; }
codesign --verify --deep --strict "$app"
echo "built $PWD/$app"
# Installed in Applications: on macOS 27 the menu bar only fully handles
# apps run from there (an app run from elsewhere gets a menu bar item that
# other tools, like Bartender, can't see). Set MANAGR_NO_INSTALL to skip.
if [ -z "$MANAGR_NO_INSTALL" ]; then
  # A running Managr (or its helpers) would write into the new bundle as it
  # loads mods from there, breaking the seal: quit them first. Relaunching
  # is the caller's job.
  if pgrep -x managr >/dev/null || pgrep -f -- "--broker" >/dev/null; then
    echo "quitting Managr and its helpers before installing (relaunch it afterwards)"
    pkill -x managr || true
    pkill -f -- "--broker" || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      pgrep -x managr >/dev/null || break
      sleep 0.5
    done
    # Still there after 5 s: forced, so nothing runs from the old bundle.
    if pgrep -x managr >/dev/null; then
      echo "Managr didn't quit: forcing it"
      pkill -9 -x managr || true
      sleep 1
    fi
  fi
  rm -rf /Applications/Managr.app
  ditto "$app" /Applications/Managr.app
  codesign --verify --deep --strict /Applications/Managr.app
  echo "installed /Applications/Managr.app (signature verified)"
fi
