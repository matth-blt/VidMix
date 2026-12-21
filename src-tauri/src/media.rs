use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use crate::i18n::text;
use crate::process;

/// Raw media description; the front formats it for display.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub filename: String,
    pub path: String,
    pub size_bytes: Option<u64>,
    pub duration_seconds: Option<f64>,
    pub bitrate: Option<u64>,
    pub width: Option<u64>,
    pub height: Option<u64>,
    pub fps: Option<f64>,
    pub video_codec: Option<String>,
    pub video_profile: Option<String>,
    pub pixel_format: Option<String>,
    pub color_space: Option<String>,
    pub audio_codec: Option<String>,
    pub audio_channels: Option<u64>,
    pub sample_rate: Option<u64>,
}

/// Converts an ffprobe rational such as `30000/1001` to frames per second.
pub fn parse_rate(rate: &str) -> Option<f64> {
    let (num, den) = rate.split_once('/')?;
    let (num, den): (f64, f64) = (num.parse().ok()?, den.parse().ok()?);
    (den != 0.0 && num > 0.0).then(|| num / den)
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|s| !s.is_empty() && *s != "unknown")
        .map(str::to_string)
}

/// Builds a [`MediaInfo`] from `ffprobe -show_format -show_streams -print_format json` output.
///
/// # Errors
/// A message when the JSON cannot be parsed.
pub fn parse_probe(json: &str, path: &Path) -> Result<MediaInfo, String> {
    let data: Value = serde_json::from_str(json).map_err(|error| {
        text!(
            format!("Infos média illisibles : {error}"),
            format!("Unreadable media info: {error}")
        )
    })?;
    let streams = data["streams"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let stream_of = |kind: &str| {
        streams
            .iter()
            .find(|s| s["codec_type"] == kind && s["disposition"]["attached_pic"] != 1)
            .unwrap_or(&Value::Null)
    };
    let (video, audio, format) = (stream_of("video"), stream_of("audio"), &data["format"]);

    Ok(MediaInfo {
        filename: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: path.display().to_string(),
        size_bytes: number(&format["size"]).map(|n| n as u64),
        duration_seconds: number(&format["duration"]).filter(|d| *d > 0.0),
        bitrate: number(&format["bit_rate"]).map(|n| n as u64),
        width: video["width"].as_u64(),
        height: video["height"].as_u64(),
        fps: video["avg_frame_rate"]
            .as_str()
            .and_then(parse_rate)
            .or_else(|| video["r_frame_rate"].as_str().and_then(parse_rate)),
        video_codec: text(&video["codec_name"]),
        video_profile: text(&video["profile"]),
        pixel_format: text(&video["pix_fmt"]),
        color_space: text(&video["color_space"]),
        audio_codec: text(&audio["codec_name"]),
        audio_channels: audio["channels"].as_u64(),
        sample_rate: number(&audio["sample_rate"]).map(|n| n as u64),
    })
}

/// Runs ffprobe on `input` and describes it.
///
/// # Errors
/// ffprobe's message when the file cannot be read.
pub async fn probe(ffprobe: &Path, input: &Path) -> Result<MediaInfo, String> {
    let mut cmd = process::command(ffprobe);
    cmd.args([
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
    ])
    .arg(input);
    let json = process::capture(cmd).await?;
    parse_probe(&String::from_utf8_lossy(&json), input)
}

/// Renders the frame at `at` seconds as a JPEG at most 1280 pixels wide.
///
/// # Errors
/// ffmpeg's message when the frame cannot be decoded.
pub async fn frame(ffmpeg: &Path, input: &Path, at: f64) -> Result<Vec<u8>, String> {
    let mut cmd = process::command(ffmpeg);
    cmd.args(["-v", "error", "-ss", &format!("{:.3}", at.max(0.0)), "-i"])
        .arg(input)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale=w='min(1280,iw)':h=-2",
            "-f",
            "image2pipe",
            "-c:v",
            "mjpeg",
            "-q:v",
            "4",
            "-",
        ]);
    let bytes = process::capture(cmd).await?;
    if bytes.is_empty() {
        Err(text!(
            "Aucune image à cette position.",
            "No frame at this position."
        )
        .into())
    } else {
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rates() {
        assert_eq!(
            parse_rate("30000/1001").map(|f| (f * 100.0).round()),
            Some(2997.0)
        );
        assert_eq!(parse_rate("0/0"), None);
    }

    #[test]
    fn parses_ffprobe_json() {
        let json = r#"{
            "streams": [
                {"codec_type": "video", "codec_name": "mjpeg", "disposition": {"attached_pic": 1}},
                {"codec_type": "audio", "codec_name": "aac", "channels": 2, "sample_rate": "48000"},
                {"codec_type": "video", "codec_name": "prores", "profile": "422 HQ", "width": 1920, "height": 1080,
                 "avg_frame_rate": "25/1", "pix_fmt": "yuv422p10le", "color_space": "unknown"}
            ],
            "format": {"size": "1048576", "duration": "90.0", "bit_rate": "8000000"}
        }"#;

        let info = parse_probe(json, Path::new("/videos/clip.mov")).unwrap();

        assert_eq!(info.filename, "clip.mov");
        assert_eq!((info.width, info.height), (Some(1920), Some(1080)));
        assert_eq!(info.video_codec.as_deref(), Some("prores"));
        assert_eq!(info.video_profile.as_deref(), Some("422 HQ"));
        assert_eq!(info.fps, Some(25.0));
        assert_eq!(info.duration_seconds, Some(90.0));
        assert_eq!(info.size_bytes, Some(1_048_576));
        assert_eq!(info.color_space, None);
        assert_eq!(
            (
                info.audio_codec.as_deref(),
                info.audio_channels,
                info.sample_rate
            ),
            (Some("aac"), Some(2), Some(48_000))
        );
    }
}
