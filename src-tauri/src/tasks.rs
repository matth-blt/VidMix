use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::binaries::{Binaries, Tool};
use crate::i18n::text;
use crate::media;
use crate::process::{self, Jobs, Outcome};

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Serialize)]
struct LogLine<'a> {
    text: &'a str,
    level: Level,
}

/// Appends a line to the journal of every window.
pub fn log(app: &AppHandle, level: Level, text: impl AsRef<str>) {
    let _ = app.emit(
        "terminal-message",
        LogLine {
            text: text.as_ref(),
            level,
        },
    );
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Encode,
    Extract,
    Download,
    Postprocess,
    Done,
}

/// Raw progress of the running queue job; the front formats it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub phase: Phase,
    pub percent: Option<f64>,
    pub eta_seconds: Option<f64>,
    /// Processing speed relative to real time, for ffmpeg jobs.
    pub speed: Option<f64>,
    /// Bytes per second, for downloads.
    pub rate: Option<f64>,
    /// Bytes received so far, for downloads.
    pub bytes: Option<u64>,
}

impl Progress {
    fn phase(phase: Phase, percent: Option<f64>) -> Self {
        Self {
            phase,
            percent,
            ..Self::default()
        }
    }
}

fn report(app: &AppHandle, progress: Progress) {
    let _ = app.emit("task-progress", progress);
}

fn stderr_level(line: &str) -> Level {
    if line.contains("rror") {
        Level::Error
    } else if line.contains("[info]") {
        Level::Info
    } else {
        Level::Warning
    }
}

/// One `-progress` block reported by ffmpeg.
#[derive(Debug, Default, PartialEq)]
pub struct Snapshot {
    pub out_time_us: Option<u64>,
    pub speed: Option<f64>,
}

/// Accumulates the `key=value` lines ffmpeg writes with `-progress pipe:1`.
#[derive(Default)]
pub struct FfmpegProgress {
    current: Snapshot,
}

impl FfmpegProgress {
    /// # Returns
    /// A snapshot each time ffmpeg closes a block with its `progress=` line.
    pub fn feed(&mut self, line: &str) -> Option<Snapshot> {
        let (key, value) = line.split_once('=')?;
        let value = value.trim();
        match key.trim() {
            "out_time_us" => {
                if let Ok(us) = value.parse() {
                    self.current.out_time_us = Some(us);
                }
            }
            "speed" => {
                self.current.speed = value
                    .trim_end_matches('x')
                    .trim()
                    .parse()
                    .ok()
                    .filter(|s: &f64| *s > 0.0)
            }
            "progress" => {
                return Some(Snapshot {
                    out_time_us: self.current.out_time_us,
                    speed: self.current.speed,
                });
            }
            _ => {}
        }
        None
    }
}

/// Turns an ffmpeg snapshot into a progress update.
///
/// # Arguments
/// * `total_us` - Expected output duration; without it only the speed is known.
pub fn describe_ffmpeg(phase: Phase, snapshot: &Snapshot, total_us: Option<u64>) -> Progress {
    let percent = match (snapshot.out_time_us, total_us) {
        (Some(done), Some(total)) => Some((done as f64 / total as f64 * 100.0).min(100.0)),
        _ => None,
    };
    let eta_seconds = match (snapshot.out_time_us, total_us, snapshot.speed) {
        (Some(done), Some(total), Some(speed)) if total > done => {
            Some((total - done) as f64 / 1_000_000.0 / speed)
        }
        _ => None,
    };
    Progress {
        phase,
        percent,
        eta_seconds,
        speed: snapshot.speed,
        ..Progress::default()
    }
}

const YTDLP_PROGRESS_PREFIX: &str = "[vidmix]";
const YTDLP_PROGRESS_TEMPLATE: &str =
    "download:[vidmix] %(progress.downloaded_bytes)s %(progress.total_bytes)s \
    %(progress.total_bytes_estimate)s %(progress.speed)s %(progress.eta)s";

/// Parses a line printed through [`YTDLP_PROGRESS_TEMPLATE`].
pub fn parse_ytdlp_progress(line: &str) -> Option<Progress> {
    let fields: Vec<&str> = line
        .strip_prefix(YTDLP_PROGRESS_PREFIX)?
        .split_whitespace()
        .collect();
    let [downloaded, total, estimate, speed, eta] = fields[..] else {
        return None;
    };
    let number = |field: &str| {
        field
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.0)
    };

    let downloaded = number(downloaded)?;
    let total = number(total)
        .or_else(|| number(estimate))
        .filter(|t| *t > 0.0);
    Some(Progress {
        phase: Phase::Download,
        percent: total.map(|t| (downloaded / t * 100.0).min(100.0)),
        eta_seconds: number(eta),
        rate: number(speed),
        bytes: Some(downloaded as u64),
        ..Progress::default()
    })
}

/// Lets an event through at most once per interval.
struct Throttle {
    interval: Duration,
    last: Option<Instant>,
}

impl Throttle {
    fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: None,
        }
    }

    fn ready(&mut self) -> bool {
        let ready = self.last.is_none_or(|last| last.elapsed() >= self.interval);
        if ready {
            self.last = Some(Instant::now());
        }
        ready
    }
}

/// Keeps the last lines of a stream to explain a failure.
struct Tail(VecDeque<String>);

impl Tail {
    const SIZE: usize = 5;

    fn new() -> Self {
        Self(VecDeque::with_capacity(Self::SIZE))
    }

    fn push(&mut self, line: &str) {
        if line.trim().is_empty() {
            return;
        }
        if self.0.len() == Self::SIZE {
            self.0.pop_front();
        }
        self.0.push_back(line.trim().to_string());
    }

    fn last(&self) -> Option<&String> {
        self.0.back()
    }
}

/// Journal lines closing a job, already in the interface language.
struct Verdicts {
    cancelled: &'static str,
    failed: &'static str,
    done: String,
}

fn conclude(
    app: &AppHandle,
    outcome: Outcome,
    tail: &Tail,
    verdicts: Verdicts,
) -> Result<String, String> {
    if outcome.cancelled {
        log(app, Level::Warning, verdicts.cancelled);
        return Err("Cancelled".into());
    }
    if outcome.status.success() {
        report(app, Progress::phase(Phase::Done, Some(100.0)));
        log(app, Level::Success, format!("✓ {}", verdicts.done));
        return Ok(verdicts.done);
    }
    let reason = tail.last().cloned().unwrap_or_else(|| {
        text!(
            format!("code de sortie {}", outcome.status),
            format!("exit status {}", outcome.status)
        )
    });
    log(
        app,
        Level::Error,
        text!(
            format!("✗ {} : {reason}", verdicts.failed),
            format!("✗ {}: {reason}", verdicts.failed)
        ),
    );
    Err(reason)
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn osstrings<const N: usize>(args: [&str; N]) -> impl Iterator<Item = OsString> + '_ {
    args.into_iter().map(OsString::from)
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Light,
    Balanced,
    High,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodeRequest {
    pub input_path: PathBuf,
    pub output_dir: PathBuf,
    pub output_name: String,
    pub container: String,
    pub codec: String,
    pub quality: Quality,
    pub height: Option<u32>,
    pub fps: Option<u32>,
    pub keep_audio: bool,
}

/// Video codecs each container accepts; the front offers the same lists.
pub fn codecs_for(container: &str) -> &'static [&'static str] {
    match container {
        "mp4" => &["h264", "h265", "av1"],
        "mkv" => &["h264", "h265", "av1", "vp9", "ffv1"],
        "mov" => &["prores", "h264", "h265"],
        "webm" => &["vp9", "av1"],
        _ => &[],
    }
}

fn video_args(codec: &str, quality: Quality, container: &str) -> Vec<String> {
    let pick = |light: u8, balanced: u8, high: u8| {
        match quality {
            Quality::Light => light,
            Quality::Balanced => balanced,
            Quality::High => high,
        }
        .to_string()
    };
    let bt709 = [
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
        "-colorspace",
        "bt709",
    ];
    let mut args: Vec<String> = match codec {
        "h264" => [
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-profile:v",
            "high",
            "-pix_fmt",
            "yuv420p",
            "-crf",
        ]
        .map(String::from)
        .into(),
        "h265" => [
            "-c:v",
            "libx265",
            "-preset",
            "medium",
            "-pix_fmt",
            "yuv420p10le",
            "-crf",
        ]
        .map(String::from)
        .into(),
        "av1" => [
            "-c:v",
            "libsvtav1",
            "-preset",
            "6",
            "-pix_fmt",
            "yuv420p",
            "-crf",
        ]
        .map(String::from)
        .into(),
        "vp9" => [
            "-c:v",
            "libvpx-vp9",
            "-b:v",
            "0",
            "-row-mt",
            "1",
            "-pix_fmt",
            "yuv420p",
            "-crf",
        ]
        .map(String::from)
        .into(),
        "ffv1" => {
            return [
                "-c:v", "ffv1", "-coder", "2", "-context", "1", "-level", "3", "-slices", "12",
                "-g", "1",
            ]
            .map(String::from)
            .into()
        }
        "prores" => {
            return [
                "-c:v",
                "prores_ks",
                "-profile:v",
                "4",
                "-vendor",
                "apl0",
                "-bits_per_mb",
                "8000",
                "-pix_fmt",
                "yuva444p10le",
            ]
            .map(String::from)
            .into();
        }
        _ => return Vec::new(),
    };
    args.push(match codec {
        "h264" => pick(23, 18, 15),
        "h265" => pick(26, 20, 17),
        "av1" => pick(32, 25, 20),
        _ => pick(36, 30, 24),
    });
    if codec != "vp9" {
        args.extend(bt709.map(String::from));
    }
    if codec == "h265" && container != "mkv" {
        args.extend(["-tag:v".into(), "hvc1".into()]);
    }
    args
}

/// Audio handling for `container`, copying the source stream whenever the container accepts it.
fn audio_args(container: &str, source_codec: Option<&str>, keep: bool) -> Vec<&'static str> {
    if !keep {
        return vec!["-an"];
    }
    let copyable: &[&str] = match container {
        "mp4" => &["aac", "mp3", "ac3", "eac3", "alac"],
        "mov" => &[
            "aac",
            "mp3",
            "alac",
            "pcm_s16le",
            "pcm_s24le",
            "pcm_s32le",
            "pcm_f32le",
        ],
        "webm" => &["opus", "vorbis"],
        _ => return vec!["-c:a", "copy"],
    };
    match source_codec {
        Some(codec) if !copyable.contains(&codec) => match container {
            "webm" => vec!["-c:a", "libopus", "-b:a", "160k"],
            _ => vec!["-c:a", "aac", "-b:a", "192k"],
        },
        _ => vec!["-c:a", "copy"],
    }
}

/// Builds the ffmpeg command line of an encode job.
///
/// # Arguments
/// * `source_audio` - Codec of the input's audio stream, used to decide between copy and re-encode.
///
/// # Returns
/// The arguments and the output file.
///
/// # Errors
/// A message for an empty name or a codec the container cannot hold.
pub fn encode_args(
    request: &EncodeRequest,
    source_audio: Option<&str>,
) -> Result<(Vec<OsString>, PathBuf), String> {
    if !codecs_for(&request.container).contains(&request.codec.as_str()) {
        return Err(text!(
            format!(
                "Le format {} n'accepte pas le codec {}.",
                request.container, request.codec
            ),
            format!(
                "The {} format cannot hold the {} codec.",
                request.container, request.codec
            ),
        ));
    }
    let name = request.output_name.trim();
    if name.is_empty() {
        return Err(text!("Le nom de sortie est vide.", "The output name is empty.").into());
    }
    let output = request
        .output_dir
        .join(format!("{name}.{}", request.container));
    if output == request.input_path {
        return Err(text!(
            "La sortie écraserait la vidéo source.",
            "The output would overwrite the source video."
        )
        .into());
    }

    let mut args: Vec<OsString> = osstrings([
        "-hide_banner",
        "-nostats",
        "-loglevel",
        "warning",
        "-y",
        "-i",
    ])
    .collect();
    args.push(request.input_path.clone().into());
    args.extend(osstrings(["-progress", "pipe:1"]));

    let filters: Vec<String> = [
        request.fps.map(|fps| format!("fps={fps}")),
        request
            .height
            .map(|h| format!("scale=-2:{h}:flags=lanczos")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !filters.is_empty() {
        args.extend(["-vf".into(), filters.join(",").into()]);
    }

    args.extend(
        video_args(&request.codec, request.quality, &request.container)
            .into_iter()
            .map(OsString::from),
    );
    args.extend(
        audio_args(&request.container, source_audio, request.keep_audio)
            .into_iter()
            .map(OsString::from),
    );
    args.extend(osstrings(if request.container == "mkv" {
        ["-c:s", "copy"]
    } else {
        ["-sn", "-dn"]
    }));
    args.push(output.clone().into());
    Ok((args, output))
}

/// Encodes a video, streaming progress through `task-progress` events.
///
/// # Errors
/// `"Cancelled"`, or the last ffmpeg error line.
#[tauri::command]
pub async fn encode_video(app: AppHandle, request: EncodeRequest) -> Result<String, String> {
    let binaries = app.state::<Binaries>();
    let (ffmpeg, ffprobe) = (binaries.path(Tool::Ffmpeg)?, binaries.path(Tool::Ffprobe)?);

    report(&app, Progress::phase(Phase::Encode, Some(0.0)));
    let source = media::probe(&ffprobe, &request.input_path).await?;
    let (args, output) = encode_args(&request, source.audio_codec.as_deref())?;
    let total_us = source.duration_seconds.map(|s| (s * 1_000_000.0) as u64);
    log(
        &app,
        Level::Info,
        text!(
            format!(
                "Encodage {} → {} ({})",
                file_label(&request.input_path),
                output.display(),
                request.codec
            ),
            format!(
                "Encoding {} → {} ({})",
                file_label(&request.input_path),
                output.display(),
                request.codec
            ),
        ),
    );

    let mut cmd = process::command(ffmpeg);
    cmd.args(args);
    let (mut parser, mut tail) = (FfmpegProgress::default(), Tail::new());
    let outcome = process::run_streaming(
        Some(&app.state::<Jobs>()),
        cmd,
        |line| {
            if let Some(snapshot) = parser.feed(line) {
                report(&app, describe_ffmpeg(Phase::Encode, &snapshot, total_us));
            }
        },
        |line| {
            tail.push(line);
            log(&app, stderr_level(line), line);
        },
    )
    .await?;

    let verdicts = Verdicts {
        cancelled: text!("Encodage annulé.", "Encoding cancelled."),
        failed: text!("Échec de l'encodage", "Encoding failed"),
        done: text!(
            format!("Encodé : {}", output.display()),
            format!("Encoded: {}", output.display())
        ),
    };
    conclude(&app, outcome, &tail, verdicts)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractRequest {
    pub input_path: PathBuf,
    pub output_dir: PathBuf,
    pub format: String,
    /// Position of the single frame to extract, in seconds; every frame when absent.
    pub at: Option<f64>,
}

/// Formats seconds as `00-01-23.456`, safe for file names on every platform.
fn timestamp(seconds: f64) -> String {
    let ms = (seconds.max(0.0) * 1000.0).round() as u64;
    format!(
        "{:02}-{:02}-{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// Builds the ffmpeg command line of a frame extraction job.
///
/// # Returns
/// The arguments and the file or folder receiving the frames.
///
/// # Errors
/// A message for an unknown image format.
pub fn extract_args(request: &ExtractRequest) -> Result<(Vec<OsString>, PathBuf), String> {
    let (codec, extension): (&[&str], &str) = match request.format.as_str() {
        "PNG" => (
            &[
                "-color_trc",
                "2",
                "-colorspace",
                "2",
                "-color_primaries",
                "2",
                "-c:v",
                "png",
                "-pix_fmt",
                "rgb24",
            ],
            "png",
        ),
        "TIFF" => (
            &[
                "-color_trc",
                "1",
                "-colorspace",
                "1",
                "-color_primaries",
                "1",
                "-c:v",
                "tiff",
                "-pix_fmt",
                "rgb24",
                "-compression_algo",
                "deflate",
            ],
            "tiff",
        ),
        "JPEG" => (
            &[
                "-color_trc",
                "2",
                "-colorspace",
                "2",
                "-color_primaries",
                "2",
                "-c:v",
                "mjpeg",
                "-pix_fmt",
                "yuvj420p",
                "-q:v",
                "1",
            ],
            "jpg",
        ),
        other => return Err(format!("Format d'image inconnu : {other}")),
    };
    let stem = request
        .input_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "video".into());

    let mut args: Vec<OsString> =
        osstrings(["-hide_banner", "-nostats", "-loglevel", "warning", "-y"]).collect();
    if let Some(at) = request.at {
        args.extend(["-ss".into(), format!("{:.3}", at.max(0.0)).into()]);
    }
    args.push("-i".into());
    args.push(request.input_path.clone().into());
    args.extend(osstrings([
        "-progress",
        "pipe:1",
        "-sws_flags",
        "spline+accurate_rnd+full_chroma_int",
        "-map",
        "0:v:0",
    ]));
    args.extend(codec.iter().map(OsString::from));

    let target = match request.at {
        Some(at) => {
            args.extend(osstrings(["-frames:v", "1", "-update", "1"]));
            request
                .output_dir
                .join(format!("{stem}_{}.{extension}", timestamp(at)))
        }
        None => {
            args.extend(osstrings(["-start_number", "0"]));
            request.output_dir.join(&stem)
        }
    };
    args.push(
        if request.at.is_some() {
            target.clone()
        } else {
            target.join(format!("%08d.{extension}"))
        }
        .into(),
    );
    Ok((args, target))
}

/// Extracts one frame, or every frame, of a video as images.
///
/// # Errors
/// `"Cancelled"`, a filesystem error, or the last ffmpeg error line.
#[tauri::command]
pub async fn extract_frames(app: AppHandle, request: ExtractRequest) -> Result<String, String> {
    let binaries = app.state::<Binaries>();
    let (ffmpeg, ffprobe) = (binaries.path(Tool::Ffmpeg)?, binaries.path(Tool::Ffprobe)?);
    let (args, target) = extract_args(&request)?;
    let folder = if request.at.is_some() {
        request.output_dir.clone()
    } else {
        target.clone()
    };
    std::fs::create_dir_all(&folder).map_err(|error| {
        text!(
            format!("Impossible de créer {} : {error}", folder.display()),
            format!("Cannot create {}: {error}", folder.display())
        )
    })?;

    report(
        &app,
        Progress::phase(
            Phase::Extract,
            if request.at.is_some() {
                None
            } else {
                Some(0.0)
            },
        ),
    );
    let total_us = match request.at {
        Some(_) => None,
        None => media::probe(&ffprobe, &request.input_path)
            .await?
            .duration_seconds
            .map(|s| (s * 1_000_000.0) as u64),
    };
    log(
        &app,
        Level::Info,
        text!(
            format!("Extraction {} → {}", request.format, target.display()),
            format!("Extracting {} → {}", request.format, target.display())
        ),
    );

    let mut cmd = process::command(ffmpeg);
    cmd.args(args);
    let (mut parser, mut tail) = (FfmpegProgress::default(), Tail::new());
    let outcome = process::run_streaming(
        Some(&app.state::<Jobs>()),
        cmd,
        |line| {
            if let Some(snapshot) = parser.feed(line) {
                report(&app, describe_ffmpeg(Phase::Extract, &snapshot, total_us));
            }
        },
        |line| {
            tail.push(line);
            log(&app, stderr_level(line), line);
        },
    )
    .await?;

    let verdicts = Verdicts {
        cancelled: text!("Extraction annulée.", "Extraction cancelled."),
        failed: text!("Échec de l'extraction", "Extraction failed"),
        done: text!(
            format!("Images enregistrées : {}", target.display()),
            format!("Frames saved: {}", target.display())
        ),
    };
    conclude(&app, outcome, &tail, verdicts)
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Content {
    Both,
    Audio,
    Video,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
    pub url: String,
    pub output_dir: PathBuf,
    pub content: Content,
    pub max_height: Option<u32>,
    /// Raw yt-dlp format selector, overriding `content` and `max_height`.
    pub custom_format: Option<String>,
}

/// Builds the yt-dlp command line of a download job.
///
/// # Arguments
/// * `ffmpeg` - Passed to yt-dlp so merging works with a private FFmpeg install.
///
/// # Errors
/// A message when the URL is not http(s).
pub fn download_args(
    request: &DownloadRequest,
    ffmpeg: Option<&Path>,
) -> Result<Vec<OsString>, String> {
    let url = request.url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(text!(
            "Le lien doit commencer par http:// ou https://.",
            "The link must start with http:// or https://."
        )
        .into());
    }

    let mut args: Vec<OsString> = osstrings([
        "--no-playlist",
        "--newline",
        "--progress-template",
        YTDLP_PROGRESS_TEMPLATE,
    ])
    .collect();
    args.extend([
        "-P".into(),
        request.output_dir.clone().into(),
        "-o".into(),
        "%(title)s.%(ext)s".into(),
    ]);
    if let Some(ffmpeg) = ffmpeg {
        args.extend(["--ffmpeg-location".into(), ffmpeg.into()]);
    }

    let height = request
        .max_height
        .map(|h| format!("[height<={h}]"))
        .unwrap_or_default();
    let custom = request
        .custom_format
        .as_deref()
        .map(str::trim)
        .filter(|f| !f.is_empty());
    match (custom, request.content) {
        (Some(format), _) => {
            args.extend(["-f".into(), format.into()]);
            if format.contains('+') {
                args.extend(osstrings(["--merge-output-format", "mkv"]));
            }
        }
        (None, Content::Both) => {
            args.extend([
                "-f".into(),
                format!("bv*{height}[ext=mp4]+ba[ext=m4a]/bv*{height}+ba/b{height}").into(),
            ]);
            args.extend(osstrings([
                "--merge-output-format",
                "mp4",
                "--embed-chapters",
                "--embed-thumbnail",
                "--add-metadata",
            ]));
        }
        (None, Content::Audio) => {
            args.extend(osstrings([
                "-f",
                "ba/b",
                "-x",
                "--audio-format",
                "mp3",
                "--audio-quality",
                "0",
                "--embed-thumbnail",
                "--add-metadata",
            ]));
        }
        (None, Content::Video) => {
            args.extend([
                "-f".into(),
                format!("bv*{height}[ext=mp4]/bv*{height}").into(),
            ]);
        }
    }

    args.extend(["--".into(), url.into()]);
    Ok(args)
}

/// Downloads a video with yt-dlp.
///
/// # Errors
/// `"Cancelled"`, or yt-dlp's last error line.
#[tauri::command]
pub async fn download_video(app: AppHandle, request: DownloadRequest) -> Result<String, String> {
    let binaries = app.state::<Binaries>();
    let ytdlp = binaries.path(Tool::Ytdlp)?;
    let ffmpeg = binaries.get(Tool::Ffmpeg).map(|resolved| resolved.path);
    let args = download_args(&request, ffmpeg.as_deref())?;

    report(&app, Progress::phase(Phase::Download, None));
    log(
        &app,
        Level::Info,
        text!(
            format!("Téléchargement {}", request.url.trim()),
            format!("Downloading {}", request.url.trim())
        ),
    );

    let mut cmd = process::command(ytdlp);
    cmd.args(args);
    let (mut tail, mut throttle) = (Tail::new(), Throttle::new(Duration::from_millis(150)));
    let outcome = process::run_streaming(
        Some(&app.state::<Jobs>()),
        cmd,
        |line| match parse_ytdlp_progress(line) {
            Some(progress) => {
                if throttle.ready() || progress.percent == Some(100.0) {
                    report(&app, progress);
                }
            }
            None if line.starts_with("[Merger]")
                || line.starts_with("[ExtractAudio]")
                || line.starts_with("[EmbedThumbnail]") =>
            {
                report(&app, Progress::phase(Phase::Postprocess, None));
                log(&app, Level::Info, line);
            }
            None if !line.trim().is_empty() => log(&app, Level::Info, line),
            None => {}
        },
        |line| {
            tail.push(line);
            let level = if line.starts_with("ERROR") {
                Level::Error
            } else {
                Level::Warning
            };
            log(&app, level, line);
        },
    )
    .await?;

    let verdicts = Verdicts {
        cancelled: text!("Téléchargement annulé.", "Download cancelled."),
        failed: text!("Échec du téléchargement", "Download failed"),
        done: text!(
            format!("Téléchargé dans {}", request.output_dir.display()),
            format!("Downloaded to {}", request.output_dir.display())
        ),
    };
    conclude(&app, outcome, &tail, verdicts)
}

/// Lists the formats yt-dlp offers for `url`.
///
/// # Errors
/// yt-dlp's error output.
#[tauri::command]
pub async fn fetch_formats(app: AppHandle, url: String) -> Result<String, String> {
    let ytdlp = app.state::<Binaries>().path(Tool::Ytdlp)?;
    let mut cmd = process::command(ytdlp);
    cmd.args(["--no-playlist", "-F", "--", url.trim()]);
    process::capture(cmd)
        .await
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Stops the running queue job.
#[tauri::command]
pub fn cancel_task(app: AppHandle) -> bool {
    app.state::<Jobs>().cancel()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[OsString]) -> Vec<String> {
        args.iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    fn has(args: &[String], pair: [&str; 2]) -> bool {
        args.windows(2).any(|w| w == pair)
    }

    fn encode_request(container: &str, codec: &str) -> EncodeRequest {
        EncodeRequest {
            input_path: "/in/a.mov".into(),
            output_dir: "/out".into(),
            output_name: " clip ".into(),
            container: container.into(),
            codec: codec.into(),
            quality: Quality::Balanced,
            height: Some(720),
            fps: Some(30),
            keep_audio: true,
        }
    }

    #[test]
    fn parses_ffmpeg_progress_blocks() {
        let mut parser = FfmpegProgress::default();
        let lines = [
            "frame=10",
            "out_time_us=N/A",
            "speed=N/A",
            "progress=continue",
            "out_time_us=30000000",
            "speed=1.5x",
        ];
        let snapshots: Vec<Snapshot> = lines.iter().filter_map(|l| parser.feed(l)).collect();
        assert_eq!(snapshots, [Snapshot::default()]);

        let snapshot = parser.feed("progress=continue").unwrap();
        let progress = describe_ffmpeg(Phase::Encode, &snapshot, Some(60_000_000));
        assert_eq!(progress.percent, Some(50.0));
        assert_eq!(progress.eta_seconds, Some(20.0));
        assert_eq!(progress.speed, Some(1.5));
        assert_eq!(
            describe_ffmpeg(Phase::Encode, &snapshot, None).percent,
            None
        );
    }

    #[test]
    fn parses_ytdlp_progress_template() {
        let progress = parse_ytdlp_progress("[vidmix] 5242880 NA 10485760 1048576.5 5").unwrap();
        assert_eq!(
            (progress.percent, progress.eta_seconds, progress.bytes),
            (Some(50.0), Some(5.0), Some(5_242_880))
        );

        let unknown = parse_ytdlp_progress("[vidmix] 2048 NA NA NA NA").unwrap();
        assert_eq!((unknown.percent, unknown.rate), (None, None));
        assert_eq!(parse_ytdlp_progress("[download] Destination: a.mp4"), None);
    }

    #[test]
    fn builds_encode_command() {
        let (args, output) = encode_args(&encode_request("mp4", "h265"), Some("opus")).unwrap();
        let args = strings(&args);

        assert_eq!(output, Path::new("/out/clip.mp4"));
        assert!(has(&args, ["-vf", "fps=30,scale=-2:720:flags=lanczos"]));
        assert!(has(&args, ["-crf", "20"]));
        assert!(has(&args, ["-tag:v", "hvc1"]));
        assert!(has(&args, ["-c:a", "aac"]));
        assert_eq!(Path::new(args.last().unwrap()), output);

        let mkv = strings(
            &encode_args(&encode_request("mkv", "vp9"), Some("opus"))
                .unwrap()
                .0,
        );
        assert!(has(&mkv, ["-c:a", "copy"]) && has(&mkv, ["-c:s", "copy"]));
        assert!(encode_args(&encode_request("webm", "h264"), None).is_err());
        assert!(encode_args(
            &EncodeRequest {
                output_dir: "/in".into(),
                output_name: "a".into(),
                ..encode_request("mov", "prores")
            },
            None
        )
        .is_err());
    }

    #[test]
    fn builds_extract_commands() {
        let mut request = ExtractRequest {
            input_path: "/in/clip.mkv".into(),
            output_dir: "/out".into(),
            format: "JPEG".into(),
            at: None,
        };
        let (args, target) = extract_args(&request).unwrap();
        assert_eq!(target, Path::new("/out/clip"));
        assert_eq!(
            Path::new(strings(&args).last().unwrap()),
            target.join("%08d.jpg")
        );

        request.at = Some(83.4567);
        let (args, target) = extract_args(&request).unwrap();
        assert_eq!(target, Path::new("/out/clip_00-01-23.457.jpg"));
        assert!(has(&strings(&args), ["-ss", "83.457"]));
    }

    #[test]
    fn builds_download_command() {
        let mut request = DownloadRequest {
            url: " https://example.com/v ".into(),
            output_dir: "/dl".into(),
            content: Content::Both,
            max_height: Some(1080),
            custom_format: Some("  ".into()),
        };
        let args = strings(&download_args(&request, Some(Path::new("/bin/ffmpeg"))).unwrap());
        assert!(has(
            &args,
            [
                "-f",
                "bv*[height<=1080][ext=mp4]+ba[ext=m4a]/bv*[height<=1080]+ba/b[height<=1080]"
            ]
        ));
        assert!(has(&args, ["--ffmpeg-location", "/bin/ffmpeg"]));
        assert_eq!(&args[args.len() - 2..], ["--", "https://example.com/v"]);

        request.custom_format = Some("137+140".into());
        assert!(has(
            &strings(&download_args(&request, None).unwrap()),
            ["--merge-output-format", "mkv"]
        ));

        request.url = "-x".into();
        assert!(download_args(&request, None).is_err());
    }
}
