<p align="center">
  <img src="src-tauri/icons/icon.png" width="112" alt="VidMix icon">
</p>

<h1 align="center">VidMix</h1>

<p align="center">
  Encode videos, download them and extract their frames, in a lightweight desktop app built with Tauri and Rust.
</p>

<p align="center">
  <a href="https://github.com/matth-blt/VidMix-app-electron/releases">Download</a> ·
  <a href="README_FR.md">Français</a>
</p>

![VidMix interface](docs/screenshot-en.png)

## Features

- Encode to H.264, H.265, AV1, VP9, ProRes or FFV1, in MP4, MKV, MOV or WebM, with quality presets, resolution and frame rate options.
- Download videos or audio with yt-dlp, at the best quality or a chosen one.
- Extract the frame shown in the preview, or every frame, as PNG, TIFF or JPEG.
- Preview the source video and read its details (codecs, resolution, bitrate…).
- Run jobs in a queue with progress, remaining time, cancellation and a log.
- Interface in English or French, following the system language.
- macOS, Windows and Linux.

## Installation

Download the installer for your system from the [Releases](https://github.com/matth-blt/VidMix-app-electron/releases) page.

VidMix relies on FFmpeg and yt-dlp. It uses the versions already installed on your system, and offers to download the missing ones on first launch.

On Linux, native playback in the preview needs the GStreamer plugins (`gstreamer1.0-plugins-good` and `gstreamer1.0-libav`); without them, the preview shows still frames.

## Development

Requirements: Node.js 18+, Rust (stable) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```bash
npm install
npm run dev     # run the app in development mode
npm run build   # build the installers
npm test        # run the Rust tests
```

The interface lives in `src/` (HTML, CSS and JavaScript modules, no bundler) and the backend in `src-tauri/` (Rust: FFmpeg and yt-dlp jobs, tool downloads, preview server).

## License

MIT, see [LICENSE](LICENSE).

Built on [FFmpeg](https://ffmpeg.org/), [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [Tauri](https://tauri.app/). Original design inspired by [Enhancr](https://github.com/mafiosnik777/enhancr).
