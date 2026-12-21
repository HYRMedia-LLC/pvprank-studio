use std::path::{Path, PathBuf};

// After the exchange, current_exe points inside the displaced bundle. Keep
// the original destination and the identity of the executable we verified.
#[cfg(target_os = "macos")]
static INSTALLED: std::sync::OnceLock<(PathBuf, std::fs::File)> = std::sync::OnceLock::new();

#[cfg(target_os = "macos")]
pub fn restart() -> Result<(), String> {
    use std::os::unix::{fs::MetadataExt, process::CommandExt};
    let (path, file) = INSTALLED.get().ok_or("No update has been installed.")?;
    let changed = "Studio changed after installation.";
    let installed = file.metadata().map_err(|_| changed)?;
    let current = path.symlink_metadata().map_err(|_| changed)?;
    if (installed.dev(), installed.ino()) != (current.dev(), current.ino()) {
        return Err(changed.into());
    }
    // Replace this process. Do not open another copy or replay launch arguments.
    let error = std::process::Command::new(path).exec();
    Err(format!("Cannot restart Studio: {error}."))
}

/// Only the macOS app restarts into an update. The Windows installer and the AppImage ask the
/// designer to reopen Studio.
#[cfg(not(target_os = "macos"))]
pub fn restart() -> Result<(), String> {
    Err("Studio restarts itself only on macOS.".into())
}

#[cfg(target_os = "macos")]
pub fn target() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|_| "Cannot locate Studio.")?;
    let app = exe
        .ancestors()
        .nth(3)
        .filter(|app| {
            app.extension().is_some_and(|ext| ext == "app")
                && app.join("Contents/MacOS/pvprank-studio") == exe
        })
        .ok_or("Start the installed PvPRank Studio app to apply an update.")?;
    Ok(app.into())
}

#[cfg(target_os = "macos")]
pub fn apply(package: &Path, target: &Path, version: &str) -> Result<String, String> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use std::process::Command;
    let stage = package.parent().ok_or("Invalid download location.")?;
    let app = stage.join("PvPRank Studio.app");
    let matches_version = |bundle: &Path, expected: &str| {
        Command::new("/usr/libexec/PlistBuddy")
            .args(["-c", "Print :CFBundleShortVersionString"])
            .arg(bundle.join("Contents/Info.plist"))
            .output()
            .is_ok_and(|out| {
                out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == expected
            })
    };
    if !Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(package)
        .arg(stage)
        .status()
        .is_ok_and(|s| s.success())
        || !app.join("Contents/MacOS/pvprank-studio").is_file()
        || !matches_version(&app, version)
        || !Command::new("/usr/bin/codesign")
            .args([
                "--verify",
                "--deep",
                "--strict",
                r#"-R=identifier "win.pvprank.studio" and anchor apple generic"#,
            ])
            .arg(&app)
            .status()
            .is_ok_and(|s| s.success())
        || !Command::new("/usr/sbin/spctl")
            .args(["--assess", "--type", "execute"])
            .arg(&app)
            .status()
            .is_ok_and(|s| s.success())
    {
        return Err("macOS could not verify the new app. The installed app is unchanged.".into());
    }
    if !matches_version(target, super::CURRENT) {
        return Err("The installed app changed. Quit and reopen Studio before updating.".into());
    }
    let executable = "Contents/MacOS/pvprank-studio";
    let verified = std::fs::File::open(app.join(executable))
        .map_err(|_| "Cannot open the verified update.")?;
    // Exchange both directories in one filesystem operation. The old app is now in the staging folder.
    renameat_with(CWD, &app, CWD, target, RenameFlags::EXCHANGE).map_err(
        |_| "Cannot replace Studio. Check that you can write to the application folder.",
    )?;
    let _ = INSTALLED.set((target.join(executable), verified));
    Ok(format!(
        "Studio {version} is installed. Restart Studio to use it."
    ))
}

#[cfg(target_os = "linux")]
pub fn target() -> Result<PathBuf, String> {
    let path = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| {
            p.is_absolute()
                && p.is_file()
                && !p.is_symlink()
                && p.extension().is_some_and(|ext| ext == "AppImage")
        })
        .ok_or("Launch Studio from its AppImage to install an update.")?;
    Ok(path)
}

#[cfg(target_os = "linux")]
static ORIGINAL: std::sync::OnceLock<std::fs::File> = std::sync::OnceLock::new();

#[cfg(target_os = "linux")]
pub fn remember_appimage() {
    if let Some(file) = target().ok().and_then(|p| std::fs::File::open(p).ok()) {
        let _ = ORIGINAL.set(file);
    }
}

#[cfg(target_os = "linux")]
pub fn apply(package: &Path, target: &Path, _: &str) -> Result<String, String> {
    let original = ORIGINAL
        .get()
        .ok_or("Reopen the AppImage before updating.")?;
    replace_appimage(package, target, original)
}

#[cfg(target_os = "linux")]
pub(super) fn replace_appimage(
    package: &Path,
    target: &Path,
    original: &std::fs::File,
) -> Result<String, String> {
    use std::{
        fs,
        os::unix::fs::{MetadataExt, PermissionsExt},
    };
    // Serialize writers on the old inode, then check that it still names the running image.
    let changed = "The AppImage changed. Quit and reopen Studio before updating.";
    let lock = fs::File::open(target).map_err(|_| changed)?;
    lock.try_lock()
        .map_err(|_| "Cannot lock the AppImage. Close other copies of Studio and try again.")?;
    let before = original.metadata().map_err(|_| changed)?;
    let now = fs::symlink_metadata(target).map_err(|_| changed)?;
    if (before.dev(), before.ino()) != (now.dev(), now.ino()) {
        return Err(changed.into());
    }
    fs::set_permissions(package, fs::Permissions::from_mode(0o755))
        .and_then(|_| fs::rename(package, target))
        .map_err(|_| "Cannot replace the AppImage. Check the folder permissions.")?;
    Ok("Update installed. Quit Studio and reopen the AppImage to use the new version.".into())
}

#[cfg(target_os = "windows")]
pub fn target() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|_| "Cannot locate Studio.".into())
}

#[cfg(target_os = "windows")]
pub fn apply(package: &Path, _: &Path, _: &str) -> Result<String, String> {
    let system = std::env::var_os("SystemRoot").ok_or("Cannot locate Windows Installer.")?;
    let status = std::process::Command::new(PathBuf::from(system).join("System32/msiexec.exe"))
        .arg("/i")
        .arg(package)
        .arg("/norestart")
        .status()
        .map_err(|_| "Cannot start Windows Installer.")?;
    match status.code() {
        Some(0) => Ok("Update installed. Reopen Studio from the Start menu.".into()),
        Some(3010) => Ok("Update installed. Restart Windows to finish the update.".into()),
        Some(1602) => Err("Installation canceled.".into()),
        _ => Err("Windows Installer could not finish the update.".into()),
    }
}
