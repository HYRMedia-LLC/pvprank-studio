#!/usr/bin/env bash
# Makes the installable desktop app from the release binary of studio-desktop: a macOS .app,
# a Windows MSI (WiX 6) or a Linux AppImage (appimagetool), for the platform that runs it.
#
#   scripts/package.sh [--runner target/release/studio-desktop] [--out dist]
#
# WiX comes from WIX or PATH. appimagetool comes from APPIMAGETOOL or PATH.
set -euo pipefail
cd "$(dirname "$0")/.."
runner=target/release/studio-desktop
out=dist
while (($#)); do
  case "$1" in
    --runner) runner="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    *) echo "Unknown option $1" >&2; exit 2 ;;
  esac
done
version="$(node -p "require('./package.json').version")"
assets=crates/desktop/assets
mkdir -p "$out"

case "$(uname -s)" in
  Darwin)
    scripts/bundle-macos.sh "$runner" "$out"
    ;;
  MINGW* | MSYS* | CYGWIN*)
    stage="$out/msi"
    rm -rf "$stage"
    mkdir -p "$stage"
    cp "$runner" "$stage/pvprank-studio.exe"
    cp "$assets/AppIcon.ico" "$stage/icon.ico"
    # The GUIDs stay the same in every release, so that a new MSI replaces the installed one.
    cat > "$stage/studio.wxs" <<WXS
<?xml version="1.0" encoding="UTF-8"?>
<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
  <Package Name="PvPRank Studio" Manufacturer="HYRMedia LLC" Version="$version"
           UpgradeCode="06B86AAD-CE36-5350-B424-3870174C5758" Scope="perUser" Compressed="yes">
    <MajorUpgrade DowngradeErrorMessage="A newer version of PvPRank Studio is already installed." />
    <MediaTemplate EmbedCab="yes" />
    <Icon Id="AppIcon.ico" SourceFile="icon.ico" />
    <Property Id="ARPPRODUCTICON" Value="AppIcon.ico" />
    <Property Id="ARPNOMODIFY" Value="1" />
    <StandardDirectory Id="LocalAppDataFolder">
      <Directory Id="ProgramsDir" Name="Programs">
        <Directory Id="INSTALLFOLDER" Name="PvPRank Studio" />
      </Directory>
    </StandardDirectory>
    <StandardDirectory Id="ProgramMenuFolder" />
    <Feature Id="Main">
      <Component Directory="INSTALLFOLDER" Guid="BCE08A2E-1345-5237-8BC5-627D4D0C796B">
        <File Id="MainExe" Source="pvprank-studio.exe" />
        <RegistryValue Root="HKCU" Key="Software\\HYRMedia LLC\\PvPRank Studio" Name="exe" Type="integer" Value="1" KeyPath="yes" />
        <RemoveFolder Id="RemoveInstallFolder" Directory="INSTALLFOLDER" On="uninstall" />
        <RemoveFolder Id="RemoveProgramsDir" Directory="ProgramsDir" On="uninstall" />
      </Component>
      <Component Directory="ProgramMenuFolder" Guid="3ADA9995-B3B4-5E2C-8AAB-46056C45C08C">
        <Shortcut Id="StartMenuShortcut" Name="PvPRank Studio" Target="[INSTALLFOLDER]pvprank-studio.exe"
                  WorkingDirectory="INSTALLFOLDER" Icon="AppIcon.ico"
                  Description="Design and test Pokémon GO PvP cups on your desktop.">
          <ShortcutProperty Key="System.AppUserModel.ID" Value="win.pvprank.studio" />
        </Shortcut>
        <RegistryValue Root="HKCU" Key="Software\\HYRMedia LLC\\PvPRank Studio" Name="shortcut" Type="integer" Value="1" KeyPath="yes" />
      </Component>
    </Feature>
  </Package>
</Wix>
WXS
    (cd "$stage" && "${WIX:-wix}" build -arch x64 -o "../PvPRank-Studio-$version-x64.msi" studio.wxs)
    rm -rf "$stage"
    ;;
  Linux)
    arch="$(uname -m)"
    dir="$out/PvPRank-Studio.AppDir"
    rm -rf "$dir"
    mkdir -p "$dir/usr/bin" "$dir/usr/share/applications" "$dir/usr/share/icons/hicolor/256x256/apps"
    install -m 755 "$runner" "$dir/usr/bin/pvprank-studio"
    cat > "$dir/win.pvprank.studio.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=PvPRank Studio
Comment=Design and test Pokémon GO PvP cups on your desktop.
Exec=pvprank-studio
Icon=win.pvprank.studio
Categories=Utility;
StartupWMClass=win.pvprank.studio
Terminal=false
DESKTOP
    cp "$dir/win.pvprank.studio.desktop" "$dir/usr/share/applications/"
    cp "$assets/AppIcon-256.png" "$dir/win.pvprank.studio.png"
    cp "$assets/AppIcon-256.png" "$dir/usr/share/icons/hicolor/256x256/apps/win.pvprank.studio.png"
    ln -s win.pvprank.studio.png "$dir/.DirIcon"
    ln -s usr/bin/pvprank-studio "$dir/AppRun"
    ARCH="$arch" "${APPIMAGETOOL:-appimagetool}" --no-appstream "$dir" "$out/PvPRank-Studio-$version-$arch.AppImage"
    rm -rf "$dir"
    ;;
  *)
    echo "Package Studio on macOS, Windows or Linux." >&2
    exit 1
    ;;
esac
