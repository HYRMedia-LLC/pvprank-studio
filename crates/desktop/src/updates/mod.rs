//! Only the native host chooses the repository, package name and installation path.
mod platform;
#[cfg(target_os = "linux")]
pub use platform::remember_appimage;
pub use platform::restart;
use ring::signature::{ED25519, UnparsedPublicKey};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    time::{Duration, SystemTime},
};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const FEED: &str = "https://api.github.com/repos/HYRMedia-LLC/pvprank-studio/releases?per_page=100";
const DOWNLOAD: &str = "https://github.com/HYRMedia-LLC/pvprank-studio/releases/download";
const MAX_BYTES: u64 = 256 * 1024 * 1024;
const SIGNATURE_ERROR: &str =
    "Studio could not verify the release signature. No update was installed.";
const STAGE: &str = ".studio-update-";
/// A download stops after 10 minutes, but a Windows installer can stay open. An older folder is not in use.
const STAGE_AGE: Duration = Duration::from_secs(24 * 3600);
const DOWNLOAD_ERROR: &str = "The download was interrupted. Check your connection and try again.";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct Offer {
    pub version: String,
    pub prerelease: bool,
    pub size: u64,
    pub supported: bool,
}

fn package(version: &str, os: &str, arch: &str) -> Result<String, String> {
    let suffix = match (os, arch) {
        ("macos", "aarch64") => "macos-arm64.zip",
        ("linux", "aarch64") => "linux-arm64.AppImage",
        ("linux", "x86_64") => "linux-x64.AppImage",
        ("windows", "x86_64") => "windows-x64.msi",
        _ => return Err("No Studio package is available for this platform.".into()),
    };
    Ok(format!("PvPRank-Studio-v{version}-{suffix}"))
}

fn desktop_package(version: &str) -> Result<String, String> {
    package(version, std::env::consts::OS, std::env::consts::ARCH)
}

fn newer(version: &str) -> Option<Version> {
    let v = Version::parse(version).ok()?;
    (v.build.is_empty() && v > Version::parse(CURRENT).unwrap()).then_some(v)
}

fn select(releases: Vec<Release>, previews: bool) -> Result<Option<Offer>, String> {
    let mut latest = None;
    for release in releases {
        if release.draft {
            continue;
        }
        let Some(version) = release.tag_name.strip_prefix('v').and_then(newer) else {
            continue;
        };
        let prerelease = release.prerelease || !version.pre.is_empty();
        if prerelease && !previews {
            continue;
        }
        let name = desktop_package(&version.to_string())?;
        let size_of = |file: &str| {
            release
                .assets
                .iter()
                .find(|a| a.name == file)
                .map_or(0, |a| a.size)
        };
        let size = size_of(&name);
        let supported = (1..=MAX_BYTES).contains(&size)
            && (1..=65536).contains(&size_of("SHA256SUMS"))
            && size_of("SHA256SUMS.sig") == 64;

        // Prefer an installable version. Keep the newest notice if none match.
        let rank = (supported, version);
        if latest.as_ref().is_none_or(|(best, _, _)| rank > *best) {
            latest = Some((rank, prerelease, size));
        }
    }
    Ok(
        latest.map(|((supported, version), prerelease, size)| Offer {
            version: version.to_string(),
            prerelease,
            size,
            supported,
        }),
    )
}

fn get(url: &str, seconds: u64) -> Result<ureq::Body, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(seconds)))
        .max_redirects(4)
        .build()
        .into();
    let response = agent
        .get(url)
        .header(
            "User-Agent",
            concat!("PvPRank-Studio/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(403 | 429) => {
                "GitHub limited update requests. Try again later."
            }
            ureq::Error::StatusCode(404) => "This release is no longer available. Check again.",
            _ => "Cannot reach GitHub Releases. Check your connection and try again.",
        })?;
    Ok(response.into_body())
}

fn small(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    get(url, 20)?
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|_| DOWNLOAD_ERROR.into())
}

pub fn check(previews: bool) -> Result<Option<Offer>, String> {
    let releases = serde_json::from_slice(&small(FEED, 8 * 1024 * 1024)?)
        .map_err(|_| "GitHub returned an unreadable release list.")?;
    select(releases, previews)
}

fn checksum(
    key: &[u8],
    manifest: &[u8],
    signature: &[u8],
    package: &str,
) -> Result<[u8; 32], String> {
    UnparsedPublicKey::new(&ED25519, key)
        .verify(manifest, signature)
        .map_err(|_| SIGNATURE_ERROR)?;
    let mut hashes = std::str::from_utf8(manifest)
        .map_err(|_| SIGNATURE_ERROR)?
        .lines()
        .filter_map(|line| line.split_once("  "))
        .filter_map(|(hash, name)| (name == package).then_some(hash));
    let mut hash = [0; 32];
    hex::decode_to_slice(hashes.next().ok_or(SIGNATURE_ERROR)?, &mut hash)
        .map_err(|_| SIGNATURE_ERROR)?;
    if hashes.next().is_some() {
        return Err(SIGNATURE_ERROR.into());
    }
    Ok(hash)
}

fn download(
    mut reader: impl Read,
    path: &Path,
    size: u64,
    expected: [u8; 32],
    mut progress: impl FnMut(u64) -> bool,
) -> Result<(), String> {
    let write_error = "Cannot save the update. Check disk space and folder permissions.";
    let mut file = File::create_new(path).map_err(|_| write_error)?;
    let mut digest = Sha256::new();
    let mut buf = [0; 65536];
    let mut total = 0;
    let mut previous = 0;
    loop {
        let len = reader.read(&mut buf).map_err(|_| DOWNLOAD_ERROR)?;
        if len == 0 {
            break;
        }
        total += len as u64;
        if total > size || total > MAX_BYTES {
            return Err(DOWNLOAD_ERROR.into());
        }
        digest.update(&buf[..len]);
        file.write_all(&buf[..len]).map_err(|_| write_error)?;
        let percent = total * 100 / size;
        if percent != previous && !progress(percent) {
            return Err("Download canceled.".into());
        }
        previous = percent;
    }
    if total != size {
        return Err(DOWNLOAD_ERROR.into());
    }
    if digest.finalize()[..] != expected {
        return Err(
            "The package did not match the signed checksum. No update was installed.".into(),
        );
    }
    file.sync_all().map_err(|_| write_error.into())
}

/// A quit during an update leaves its folder beside the app. A folder that cannot be removed does not stop the new update.
fn remove_old_stages(parent: &Path, now: SystemTime) {
    for entry in parent.read_dir().into_iter().flatten().flatten() {
        let old = entry.metadata().is_ok_and(|m| {
            // The metadata of an entry does not follow a link.
            m.is_dir()
                && m.modified()
                    .is_ok_and(|time| now.duration_since(time).is_ok_and(|age| age > STAGE_AGE))
        });
        // Studio puts only the package and the new macOS app in its folder.
        let known = |name: &str| {
            // A package name without its version gives the start and the end of each package name.
            let version = desktop_package("").ok().and_then(|blank| {
                let (start, end) = blank.split_at("PvPRank-Studio-v".len());
                Version::parse(name.strip_prefix(start)?.strip_suffix(end)?).ok()
            });
            name == "PvPRank Studio.app" || version.is_some()
        };
        let ours = entry.file_name().to_string_lossy().starts_with(STAGE)
            && entry.path().read_dir().is_ok_and(|mut files| {
                files.all(|file| file.is_ok_and(|f| known(&f.file_name().to_string_lossy())))
            });
        if old && ours {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

pub fn install(offer: Offer, progress: impl FnMut(u64) -> bool) -> Result<String, String> {
    if newer(&offer.version).is_none() || !(1..=MAX_BYTES).contains(&offer.size) || !offer.supported
    {
        return Err("Check for a newer release first.".into());
    }
    let target = platform::target()?;
    let name = desktop_package(&offer.version)?;
    let url = format!("{DOWNLOAD}/v{}", offer.version);
    let key =
        hex::decode(include_str!("../../update-key.hex").trim()).map_err(|_| SIGNATURE_ERROR)?;
    let expected = checksum(
        &key,
        &small(&format!("{url}/SHA256SUMS"), 65536)?,
        &small(&format!("{url}/SHA256SUMS.sig"), 64)?,
        &name,
    )?;
    let parent = target.parent().ok_or("Invalid application folder.")?;
    remove_old_stages(parent, SystemTime::now());
    let mut staging = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        staging.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let stage = staging.prefix(STAGE)
        .tempdir_in(parent)
        .map_err(|_| "Studio cannot write to this location. Move the app to a writable folder and try again.")?;
    let path = stage.path().join(&name);
    download(
        get(&format!("{url}/{name}"), 600)?.into_reader(),
        &path,
        offer.size,
        expected,
        progress,
    )?;
    platform::apply(&path, &target, &offer.version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use std::fs;

    fn release(tag: &str, draft: bool, prerelease: bool) -> Release {
        let name = desktop_package(&tag[1..]).unwrap();
        Release {
            tag_name: tag.into(),
            draft,
            prerelease,
            assets: vec![
                Asset { name, size: 321 },
                Asset {
                    name: "SHA256SUMS".into(),
                    size: 500,
                },
                Asset {
                    name: "SHA256SUMS.sig".into(),
                    size: 64,
                },
            ],
        }
    }

    #[test]
    fn newest_published_version_respects_channel_and_never_downgrades() {
        let feed = || {
            vec![
                release("v10.0.0", true, false),
                release("v9.2.0", false, false),
                release("v9.11.0-rc.1", false, false),
                release("v9.10.0", false, false),
                release("v9.12.0", false, true),
                release("v999.1.0/other", false, false),
            ]
        };
        assert_eq!(select(feed(), false).unwrap().unwrap().version, "9.10.0");
        let preview = select(feed(), true).unwrap().unwrap();
        assert!(preview.prerelease && preview.supported);
        assert_eq!(preview.version, "9.12.0");
        assert!(
            select(
                vec![
                    release("v0.0.1", false, false),
                    release(&format!("v{CURRENT}"), false, true)
                ],
                true
            )
            .unwrap()
            .is_none()
        );
        assert!(newer("1.2.3+rebuild").is_none());
    }

    #[test]
    fn newest_compatible_update_wins_over_incomplete_or_renamed_packages() {
        for missing in 0..3 {
            let mut newest = release("v9.4.0", false, false);
            newest.assets[missing].name.push_str(".other");
            let selected = select(
                vec![
                    release("v9.1.0", false, false),
                    newest,
                    release("v9.3.0", false, true),
                    release("v9.2.0", false, false),
                ],
                false,
            )
            .unwrap()
            .unwrap();
            assert_eq!(selected.version, "9.2.0");
            assert!(selected.supported);
        }
    }

    #[test]
    fn no_compatible_update_keeps_the_newest_notice_without_offering_installation() {
        let mut oversized = release("v9.10.0", false, false);
        oversized.assets[0].size = MAX_BYTES + 1;
        let mut unsigned = release("v9.9.0", false, false);
        unsigned.assets[2].size = 0;
        let offer = select(
            vec![oversized, unsigned, release("v0.0.1", false, false)],
            true,
        )
        .unwrap()
        .unwrap();
        assert_eq!(offer.version, "9.10.0");
        assert!(!offer.supported);
    }

    #[test]
    fn exact_desktop_asset_is_required_for_each_platform() {
        for (os, arch, suffix) in [
            ("macos", "aarch64", "macos-arm64.zip"),
            ("linux", "x86_64", "linux-x64.AppImage"),
            ("linux", "aarch64", "linux-arm64.AppImage"),
            ("windows", "x86_64", "windows-x64.msi"),
        ] {
            assert_eq!(
                package("1.2.3", os, arch).unwrap(),
                format!("PvPRank-Studio-v1.2.3-{suffix}")
            );
        }
        assert!(package("1.2.3", "windows", "aarch64").is_err());
        assert!(package("1.2.3", "macos", "x86_64").is_err());
        for i in 0..3 {
            let mut r = release("v9.0.0", false, false);
            r.assets.remove(i);
            assert!(!select(vec![r], true).unwrap().unwrap().supported);
        }
    }

    #[test]
    fn signed_manifest_binds_one_filename_and_hash() {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let key = pair.public_key().as_ref();
        let name = desktop_package("9.0.0").unwrap();
        let hash = Sha256::digest(b"app");
        let line = format!("{}  {name}\n", hex::encode(hash));
        let sig = pair.sign(line.as_bytes());
        assert_eq!(
            checksum(key, line.as_bytes(), sig.as_ref(), &name).unwrap()[..],
            hash[..]
        );
        assert!(checksum(key, b"changed", sig.as_ref(), &name).is_err());
        assert!(checksum(key, line.as_bytes(), sig.as_ref(), "another-version").is_err());
        let twice = line.repeat(2);
        assert!(
            checksum(
                key,
                twice.as_bytes(),
                pair.sign(twice.as_bytes()).as_ref(),
                &name
            )
            .is_err()
        );
        let trusted = hex::decode(include_str!("../../update-key.hex").trim()).unwrap();
        assert_eq!(trusted.len(), 32);
        assert!(checksum(&trusted, line.as_bytes(), sig.as_ref(), &name).is_err());
    }

    #[test]
    fn a_new_update_removes_the_folders_of_interrupted_updates() {
        let root = tempfile::tempdir().unwrap();
        let stage = root.path().join(".studio-update-abc123");
        let preview = root.path().join(".studio-update-def456");
        let other = root.path().join(".studio-update-backup");
        let app = root.path().join("PvPRank Studio.app");
        let package = desktop_package("9.0.0").unwrap();
        let candidate = desktop_package("9.11.0-rc.1").unwrap();
        let backup = package.clone() + ".bak";
        for (dir, file) in [
            (&stage, package.as_str()),
            (&preview, candidate.as_str()),
            (&other, backup.as_str()),
            (&app, "PvPRank"),
        ] {
            fs::create_dir(dir).unwrap();
            fs::write(dir.join(file), b"part").unwrap();
        }
        // Another Studio process can use a new folder.
        let now = SystemTime::now();
        remove_old_stages(root.path(), now);
        assert!(stage.exists() && preview.exists());
        remove_old_stages(root.path(), now + STAGE_AGE * 2);
        assert!(!stage.exists() && !preview.exists());
        assert!(app.join("PvPRank").exists() && other.join(backup).exists());
    }

    #[test]
    fn interrupted_or_corrupt_download_cannot_replace_installed_app() {
        let root = tempfile::tempdir().unwrap();
        let installed = root.path().join("installed");
        fs::write(&installed, b"previous").unwrap();
        let expected = Sha256::digest(b"good").into();
        for bytes in ["bad", "goodmore", "evil"] {
            let dir = tempfile::tempdir_in(root.path()).unwrap();
            assert!(
                download(
                    bytes.as_bytes(),
                    &dir.path().join("package"),
                    4,
                    expected,
                    |_| true
                )
                .is_err()
            );
        }
        assert_eq!(fs::read(&installed).unwrap(), b"previous");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
        let path = root.path().join("verified");
        let mut progress = vec![];
        download(&b"good"[..], &path, 4, expected, |p| {
            progress.push(p);
            true
        })
        .unwrap();
        assert_eq!(progress, [100]);
        assert_eq!(fs::read(path).unwrap(), b"good");
    }

    // Exercise a real signed release in a disposable folder, never the running application.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires signed release packages"]
    fn verify_macos_release() {
        let dir = std::path::PathBuf::from(std::env::var_os("STUDIO_UPDATE_DIR").unwrap());
        // Released Apple Silicon clients construct this exact filename. Check
        // it independently of the current updater and the packaging script.
        let name = format!("PvPRank-Studio-v{CURRENT}-macos-arm64.zip");
        assert_eq!(desktop_package(CURRENT).unwrap(), name);
        let source = dir.join(&name);
        let expected = checksum(
            &hex::decode(include_str!("../../update-key.hex").trim()).unwrap(),
            &fs::read(dir.join("SHA256SUMS")).unwrap(),
            &fs::read(dir.join("SHA256SUMS.sig")).unwrap(),
            &name,
        )
        .unwrap();
        let root = tempfile::tempdir().unwrap();
        let installed = root.path().join("PvPRank Studio.app");
        fs::create_dir_all(installed.join("Contents")).unwrap();
        fs::write(installed.join("Contents/Info.plist"), format!(
            "<plist version=\"1.0\"><dict><key>CFBundleShortVersionString</key><string>{CURRENT}</string></dict></plist>"
        )).unwrap();
        let stage = tempfile::tempdir_in(root.path()).unwrap();
        let package = stage.path().join(name);
        download(
            File::open(&source).unwrap(),
            &package,
            fs::metadata(source).unwrap().len(),
            expected,
            |_| true,
        )
        .unwrap();
        platform::apply(&package, &installed, CURRENT).unwrap();
        drop(stage);
        let executable = installed.join("Contents/MacOS/pvprank-studio");
        assert!(executable.is_file());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
        // A different file at the same path must not become a restart target.
        fs::remove_file(&executable).unwrap();
        fs::write(executable, b"replaced").unwrap();
        assert!(platform::restart().unwrap_err().contains("changed"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn replaces_appimage_with_an_executable() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("installed.AppImage");
        let package = dir.path().join("download");
        fs::write(&target, "previous").unwrap();
        fs::write(&package, "updated").unwrap();
        let original = File::open(&target).unwrap();
        platform::replace_appimage(&package, &target, &original).unwrap();
        fs::write(&package, "stale").unwrap();
        assert!(platform::replace_appimage(&package, &target, &original).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"updated");
        assert_ne!(
            fs::metadata(target).unwrap().permissions().mode() & 0o100,
            0
        );
    }
}
