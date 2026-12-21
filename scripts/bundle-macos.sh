#!/usr/bin/env bash
# Makes PvPRank Studio.app from the desktop binary. Run it from the repository root.
# The Info.plist template is adapted from Effect Rune 0.3.0 (MIT). See scripts/LICENSE-effect-rune.txt.
set -euo pipefail
runner="${1:?Pass the Studio runner path}"
out="${2:?Pass the output directory}"
identity="${3:--}"
work="$(mktemp -d "${TMPDIR:-/tmp}/studio-app.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
app="$work/PvPRank Studio.app"
plist="$app/Contents/Info.plist"
resources="$app/Contents/Resources"
if [[ -e "$out/PvPRank Studio.app" ]]; then
  echo "The output directory already contains PvPRank Studio.app." >&2
  exit 1
fi

version="$(node -p "require('./package.json').version")"
mkdir -p "$app/Contents/MacOS" "$resources"
cp "$runner" "$app/Contents/MacOS/pvprank-studio"
chmod 755 "$app/Contents/MacOS/pvprank-studio"
printf 'APPL????' > "$app/Contents/PkgInfo"
cat > "$plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>CFBundleDisplayName</key>
	<string>PvPRank Studio</string>
	<key>CFBundleExecutable</key>
	<string>pvprank-studio</string>
	<key>CFBundleIconFile</key>
	<string>AppIcon</string>
	<key>CFBundleIdentifier</key>
	<string>win.pvprank.studio</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>PvPRank Studio</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$version</string>
	<key>CFBundleVersion</key>
	<string>$version</string>
	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSHumanReadableCopyright</key>
	<string>© $(date +%Y) HYRMedia LLC</string>
	<key>NSPrincipalClass</key>
	<string>NSApplication</string>
	<key>NSSupportsAutomaticGraphicsSwitching</key>
	<true/>
</dict>
</plist>
PLIST

# The Icon Composer catalog gives Assets.car for current macOS and AppIcon.icns for older systems.
if ! xcrun --find actool >/dev/null 2>&1; then
  echo "Install Xcode: actool compiles the app icon. Command Line Tools do not include it." >&2
  exit 1
fi
xcrun actool "$PWD/crates/desktop/assets/AppIcon.icon" --compile "$resources" --platform macosx --target-device mac \
  --minimum-deployment-target "$(plutil -extract LSMinimumSystemVersion raw "$plist")" \
  --app-icon AppIcon --output-partial-info-plist "$work/icon.plist" --output-format human-readable-text
plutil -insert CFBundleIconName -string "$(plutil -extract CFBundleIconName raw "$work/icon.plist")" "$plist"
test -s "$resources/Assets.car"
test -s "$resources/AppIcon.icns"

if [[ "$identity" == - ]]; then
  codesign --force --sign - "$app"
else
  codesign --force --options runtime --timestamp --sign "$identity" "$app"
fi
codesign --verify --strict --deep "$app"
mkdir -p "$out"
mv "$app" "$out/"
printf 'Built %s/PvPRank Studio.app\n' "$out"
