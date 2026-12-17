#!/usr/bin/env bash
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

# Rune creates the bundle with a static icon. Install the Icon Composer
# catalog and the legacy ICNS before the final signature.
npm run package -- --runner "$runner" --out "$work" --sign -
rm "$resources/AppIcon.icns"
xcrun actool "$PWD/app/AppIcon.icon" --compile "$resources" --platform macosx --target-device mac \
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
