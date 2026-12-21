use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::binaries::{Binaries, BinariesReport, Tool};
use crate::i18n::text;
use crate::tasks::{log, Level};

const YTDLP_RELEASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
const BTBN_RELEASE: &str = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveKind {
    Zip,
    TarXz,
}

/// yt-dlp standalone build for the running platform.
pub fn ytdlp_url() -> Option<String> {
    let asset = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", _) => "yt-dlp_macos",
        ("windows", _) => "yt-dlp.exe",
        ("linux", "x86_64") => "yt-dlp_linux",
        ("linux", "aarch64") => "yt-dlp_linux_aarch64",
        _ => return None,
    };
    Some(format!("{YTDLP_RELEASE}/{asset}"))
}

/// Archives holding FFmpeg and FFprobe for the running platform.
pub fn ffmpeg_sources() -> Option<Vec<(String, ArchiveKind)>> {
    let btbn = |asset: &str, kind| vec![(format!("{BTBN_RELEASE}/{asset}"), kind)];
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", _) => Some(vec![
            (
                "https://evermeet.cx/ffmpeg/getrelease/zip".into(),
                ArchiveKind::Zip,
            ),
            (
                "https://evermeet.cx/ffmpeg/getrelease/ffprobe/zip".into(),
                ArchiveKind::Zip,
            ),
        ]),
        ("windows", "x86_64") => Some(btbn("ffmpeg-master-latest-win64-gpl.zip", ArchiveKind::Zip)),
        ("linux", "x86_64") => Some(btbn(
            "ffmpeg-master-latest-linux64-gpl.tar.xz",
            ArchiveKind::TarXz,
        )),
        ("linux", "aarch64") => Some(btbn(
            "ffmpeg-master-latest-linuxarm64-gpl.tar.xz",
            ArchiveKind::TarXz,
        )),
        _ => None,
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Stage {
    Download,
    Extract,
    Done,
}

#[derive(Clone, Serialize)]
struct InstallProgress<'a> {
    name: &'a str,
    stage: Stage,
    progress: u8,
    received: Option<u64>,
    total: Option<u64>,
}

fn emit(
    app: &AppHandle,
    name: &str,
    stage: Stage,
    progress: f64,
    bytes: Option<(u64, Option<u64>)>,
) {
    let progress = progress.clamp(0.0, 100.0) as u8;
    let (received, total) = bytes.map_or((None, None), |(received, total)| (Some(received), total));
    let _ = app.emit(
        "download-binary-progress",
        InstallProgress {
            name,
            stage,
            progress,
            received,
            total,
        },
    );
}

fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .build()
        .into()
}

/// Streams `url` into `dest`.
///
/// # Arguments
/// * `on_progress` - Called with the bytes received so far and the announced size.
///
/// # Errors
/// A message on network or disk failure, or when the body is shorter than announced.
pub fn download(
    agent: &ureq::Agent,
    url: &str,
    dest: &Path,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    let mut response = agent.get(url).call().map_err(|error| {
        text!(
            format!("Téléchargement impossible ({url}) : {error}"),
            format!("Download failed ({url}): {error}")
        )
    })?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    let mut reader = response.body_mut().with_config().limit(u64::MAX).reader();
    let write_error = |error: io::Error| {
        text!(
            format!("Écriture impossible dans {} : {error}", dest.display()),
            format!("Cannot write {}: {error}", dest.display())
        )
    };
    let mut file = File::create(dest).map_err(write_error)?;

    let mut buffer = vec![0u8; 256 * 1024];
    let mut received = 0u64;
    loop {
        let n = reader.read(&mut buffer).map_err(|error| {
            text!(
                format!("Téléchargement interrompu : {error}"),
                format!("Download interrupted: {error}")
            )
        })?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n]).map_err(write_error)?;
        received += n as u64;
        on_progress(received, total);
    }
    file.flush().map_err(write_error)?;

    match total {
        Some(total) if received != total => Err(text!(
            format!("Téléchargement incomplet : {received} octets sur {total}."),
            format!("Download incomplete: {received} of {total} bytes."),
        )),
        _ => Ok(()),
    }
}

#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> io::Result<()> {
    Ok(())
}

/// Writes `reader` to `dir/<tool>` through a temporary file, so a half-written binary is never picked up.
fn install(reader: &mut impl Read, dir: &Path, tool: Tool) -> io::Result<PathBuf> {
    let target = dir.join(tool.file_name());
    let partial = dir.join(format!("{}.part", tool.file_name()));
    let mut file = File::create(&partial)?;
    io::copy(reader, &mut file)?;
    file.sync_all()?;
    drop(file);
    make_executable(&partial)?;
    fs::rename(&partial, &target)?;
    Ok(target)
}

fn tool_named(name: &str, wanted: &[Tool]) -> Option<Tool> {
    wanted.iter().copied().find(|tool| tool.file_name() == name)
}

/// Installs the `wanted` executables found anywhere in `archive`, ignoring every other entry.
///
/// # Returns
/// The tools that were installed.
///
/// # Errors
/// A message when the archive cannot be read.
pub fn extract(
    archive: &Path,
    kind: ArchiveKind,
    dir: &Path,
    wanted: &[Tool],
) -> Result<Vec<Tool>, String> {
    let fail = |error: &dyn std::fmt::Display| {
        text!(
            format!("Extraction impossible de {} : {error}", archive.display()),
            format!("Cannot extract {}: {error}", archive.display())
        )
    };
    let file = File::open(archive).map_err(|e| fail(&e))?;
    let mut installed = Vec::new();

    match kind {
        ArchiveKind::Zip => {
            let mut zip = zip::ZipArchive::new(file).map_err(|e| fail(&e))?;
            for index in 0..zip.len() {
                let mut entry = zip.by_index(index).map_err(|e| fail(&e))?;
                let name = entry
                    .enclosed_name()
                    .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
                if let Some(tool) = name
                    .filter(|_| entry.is_file())
                    .and_then(|n| tool_named(&n, wanted))
                {
                    install(&mut entry, dir, tool).map_err(|e| fail(&e))?;
                    installed.push(tool);
                }
            }
        }
        ArchiveKind::TarXz => {
            let mut tar = tar::Archive::new(xz2::read::XzDecoder::new(file));
            for entry in tar.entries().map_err(|e| fail(&e))? {
                let mut entry = entry.map_err(|e| fail(&e))?;
                let name = entry
                    .path()
                    .ok()
                    .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
                if let Some(tool) = name
                    .filter(|_| entry.header().entry_type().is_file())
                    .and_then(|n| tool_named(&n, wanted))
                {
                    install(&mut entry, dir, tool).map_err(|e| fail(&e))?;
                    installed.push(tool);
                }
            }
        }
    }

    Ok(installed)
}

fn install_ytdlp(app: &AppHandle, url: &str, dir: &Path) -> Result<(), String> {
    let partial = dir.join(format!("{}.download", Tool::Ytdlp.file_name()));
    let mut last = u8::MAX;
    emit(app, "ytdlp", Stage::Download, 0.0, None);

    let result = download(&agent(), url, &partial, |received, total| {
        let percent = total.map_or(0.0, |t| received as f64 / t as f64 * 100.0);
        if percent as u8 != last {
            last = percent as u8;
            emit(
                app,
                "ytdlp",
                Stage::Download,
                percent,
                Some((received, total)),
            );
        }
    })
    .and_then(|()| {
        let mut file = File::open(&partial).map_err(|e| e.to_string())?;
        install(&mut file, dir, Tool::Ytdlp).map_err(|e| e.to_string())
    });

    let _ = fs::remove_file(&partial);
    result.map(|_| emit(app, "ytdlp", Stage::Done, 100.0, None))
}

fn install_ffmpeg(
    app: &AppHandle,
    sources: &[(String, ArchiveKind)],
    dir: &Path,
) -> Result<(), String> {
    let agent = agent();
    let wanted = [Tool::Ffmpeg, Tool::Ffprobe];
    let share = 90.0 / sources.len() as f64;
    let mut installed = Vec::new();

    for (index, (url, kind)) in sources.iter().enumerate() {
        let base = share * index as f64;
        let extension = if *kind == ArchiveKind::Zip {
            "zip"
        } else {
            "tar.xz"
        };
        let archive = std::env::temp_dir().join(format!(
            "vidmix-ffmpeg-{}-{index}.{extension}",
            std::process::id()
        ));
        let mut last = u8::MAX;

        let result = download(&agent, url, &archive, |received, total| {
            let fraction = total.map_or(0.0, |t| received as f64 / t as f64);
            let percent = base + share * fraction;
            if percent as u8 != last {
                last = percent as u8;
                emit(
                    app,
                    "ffmpeg",
                    Stage::Download,
                    percent,
                    Some((received, total)),
                );
            }
        })
        .and_then(|()| {
            emit(app, "ffmpeg", Stage::Extract, base + share, None);
            extract(&archive, *kind, dir, &wanted)
        });

        let _ = fs::remove_file(&archive);
        installed.extend(result?);
    }

    match wanted.iter().find(|tool| !installed.contains(tool)) {
        Some(missing) => Err(text!(
            format!("{} est absent de l'archive téléchargée.", missing.stem()),
            format!("{} is missing from the downloaded archive.", missing.stem()),
        )),
        None => {
            emit(app, "ffmpeg", Stage::Done, 100.0, None);
            Ok(())
        }
    }
}

async fn run_install(
    app: AppHandle,
    label: &'static str,
    job: impl FnOnce(&AppHandle, &Path) -> Result<(), String> + Send + 'static,
) -> Result<BinariesReport, String> {
    let dir = app.state::<Binaries>().local_dir().to_path_buf();
    fs::create_dir_all(&dir).map_err(|error| {
        text!(
            format!("Impossible de créer {} : {error}", dir.display()),
            format!("Cannot create {}: {error}", dir.display())
        )
    })?;
    log(
        &app,
        Level::Info,
        text!(
            format!("Téléchargement de {label}…"),
            format!("Downloading {label}…")
        ),
    );

    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || job(&handle, &dir))
        .await
        .map_err(|error| error.to_string())
        .and_then(|result| result);

    let binaries = app.state::<Binaries>();
    binaries.refresh();
    match result {
        Ok(()) => {
            log(
                &app,
                Level::Success,
                text!(
                    format!("✓ {label} installé."),
                    format!("✓ {label} installed.")
                ),
            );
            Ok(binaries.report())
        }
        Err(error) => {
            log(
                &app,
                Level::Error,
                text!(
                    format!("✗ Échec du téléchargement de {label} : {error}"),
                    format!("✗ {label} download failed: {error}")
                ),
            );
            Err(error)
        }
    }
}

/// Downloads yt-dlp into the private bin directory.
///
/// # Returns
/// The refreshed status of every binary.
///
/// # Errors
/// A message when the platform is unsupported or the download fails.
#[tauri::command]
pub async fn download_ytdlp(app: AppHandle) -> Result<BinariesReport, String> {
    let url = ytdlp_url().ok_or(text!(
        "yt-dlp ne peut pas être téléchargé automatiquement sur cette plateforme.",
        "yt-dlp cannot be downloaded automatically on this platform."
    ))?;
    run_install(app, "yt-dlp", move |app, dir| install_ytdlp(app, &url, dir)).await
}

/// Downloads FFmpeg and FFprobe into the private bin directory.
///
/// # Returns
/// The refreshed status of every binary.
///
/// # Errors
/// A message when the platform is unsupported or the download fails.
#[tauri::command]
pub async fn download_ffmpeg(app: AppHandle) -> Result<BinariesReport, String> {
    let sources = ffmpeg_sources().ok_or(text!(
        "FFmpeg ne peut pas être téléchargé automatiquement sur cette plateforme.",
        "FFmpeg cannot be downloaded automatically on this platform."
    ))?;
    run_install(app, "FFmpeg", move |app, dir| {
        install_ffmpeg(app, &sources, dir)
    })
    .await
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn extracts_only_wanted_binaries_from_tar_xz() {
        let root = std::env::temp_dir().join(format!("vidmix-extract-{}", std::process::id()));
        let tree = root.join("tree/ffmpeg-build");
        let out = root.join("out");
        fs::create_dir_all(tree.join("bin")).unwrap();
        fs::create_dir_all(tree.join("doc")).unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::write(tree.join("bin").join(Tool::Ffmpeg.file_name()), b"ffmpeg").unwrap();
        fs::write(tree.join("bin").join(Tool::Ffprobe.file_name()), b"ffprobe").unwrap();
        fs::write(tree.join("doc/ffmpeg.html"), b"doc").unwrap();
        let archive = root.join("build.tar.xz");
        let status = Command::new("tar")
            .arg("-cJf")
            .arg(&archive)
            .arg("-C")
            .arg(root.join("tree"))
            .arg(".")
            .status()
            .unwrap();
        assert!(status.success());

        let installed = extract(
            &archive,
            ArchiveKind::TarXz,
            &out,
            &[Tool::Ffmpeg, Tool::Ffprobe],
        )
        .unwrap();

        assert_eq!(installed.len(), 2);
        assert_eq!(
            fs::read(out.join(Tool::Ffmpeg.file_name())).unwrap(),
            b"ffmpeg"
        );
        assert!(!out.join("ffmpeg.html").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(out.join(Tool::Ffprobe.file_name()))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o755);
        }
        fs::remove_dir_all(root).unwrap();
    }
}
