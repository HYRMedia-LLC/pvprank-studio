#!/usr/bin/env bash
set -euo pipefail
: "${APPLE_SIGN_IDENTITY:?Set the Developer ID Application identity}"
: "${ASC_PROFILE:?Set the App Store Connect profile}"
cd "$(dirname "$0")/.."
version="$(node -p "require('./package.json').version")"
base="PvPRank-Studio-v$version-macos-arm64"
out="$PWD/dist/v$version"
work="$(mktemp -d "${TMPDIR:-/tmp}/pvprank-mac.XXXXXXXX")"
printf 'Staging directory %s\n' "$work"
stage="$work/stage"
mkdir -p "$stage/cli" "$out"

PATH="$(dirname "$(rustup which rustc)"):$PATH"
DYLD_FALLBACK_LIBRARY_PATH="$(rustc --print sysroot)/lib${DYLD_FALLBACK_LIBRARY_PATH:+:$DYLD_FALLBACK_LIBRARY_PATH}"
export DYLD_FALLBACK_LIBRARY_PATH
target="${CARGO_TARGET_DIR:-$PWD/target}"
if [[ "$(uname -m)" != arm64 ]]; then
  echo "Package Studio on a Mac with Apple Silicon." >&2
  exit 1
fi
cargo build --release --locked -p studio-cli -p studio-desktop
for name in studio-desktop pvprank-studio; do
  test "$(lipo -archs "$target/release/$name")" = arm64
  cp "$target/release/$name" "$work/$name"
done

app="PvPRank Studio.app"
scripts/bundle-macos.sh "$work/studio-desktop" "$stage" "$APPLE_SIGN_IDENTITY"
mv "$work/pvprank-studio" "$stage/cli/"
cp -R README.md PROJECTS.md LICENSE data/LICENSE-pvpoke.txt data/SOURCE.json examples "$stage/cli/"
codesign --force --options runtime --timestamp --sign "$APPLE_SIGN_IDENTITY" "$stage/cli/pvprank-studio"
codesign --verify --strict "$stage/cli/pvprank-studio"
check_package() {
  local app_path="$1/$app" cli_path="$1/cli/pvprank-studio"
  test "$(plutil -extract CFBundleIconName raw "$app_path/Contents/Info.plist")" = AppIcon
  test -s "$app_path/Contents/Resources/Assets.car"
  test -s "$app_path/Contents/Resources/AppIcon.icns"
  node scripts/test-package.mjs "$app_path" "$cli_path"
}
check_package "$stage"

# Apple checks both executables in one submission. Distribute them separately.
ditto -c -k --sequesterRsrc "$stage" "$work/submission.zip"
asc --profile "$ASC_PROFILE" notarization submit --file "$work/submission.zip" --wait --timeout 1h --output json | tee "$work/submission.json"
node -e 'const r = require(process.argv[1]); if ((r.status ?? r.data?.attributes?.status) !== "Accepted") process.exit(1)' "$work/submission.json"
xcrun stapler staple "$stage/$app"

ditto -c -k --norsrc --keepParent "$stage/$app" "$work/$base.zip"
ditto -c -k --norsrc "$stage/cli" "$work/$base-cli.zip"
unzip -Z1 "$work/$base.zip" | awk -v root="$app/" '
  index($0, root) != 1 { print "Unexpected entry in app ZIP: " $0; extra = 1 }
  END { exit (NR == 0 || extra) }
'
ditto -x -k "$work/$base.zip" "$work/check"
ditto -x -k "$work/$base-cli.zip" "$work/check/cli"
diff -r "$stage/cli" "$work/check/cli"
xcrun stapler validate "$work/check/$app"
spctl --assess --type execute --verbose=4 "$work/check/$app"
codesign --verify --strict "$work/check/cli/pvprank-studio"
for path in "$app/Contents/MacOS/pvprank-studio" cli/pvprank-studio; do
  test "$(lipo -archs "$work/check/$path")" = arm64
done
check_package "$work/check"
mv "$work/$base.zip" "$work/$base-cli.zip" "$out/"
(cd "$out" && shasum -a 256 "$base.zip" "$base-cli.zip" > "$base.sha256")
