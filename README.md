![VidMix Banner](https://github.com/user-attachments/assets/8d141f52-8ee2-41f7-9ea7-9eb411d6c8bf)

# 🎬 VidMix

[![Français](https://img.shields.io/badge/lang-Français-blue.svg)](README_FR.md)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?logo=tauri)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-stable-000000?logo=rust)](https://www.rust-lang.org/)

A lightweight desktop app for video encoding, YouTube downloading and frame extraction, built with Tauri 2 and a Rust backend. The interface is available in English and French and follows the system language on Windows, macOS and Linux.

## 📋 Features

- ✅ **Video Encoding** - H.264, H.265, AV1, VP9, ProRes and FFV1, with codecs filtered by container (MP4, MKV, MOV, WebM)
- ✅ **Quality Presets** - Light, balanced or high quality, plus resolution, frame rate and audio options
- ✅ **YouTube Downloading** - Video and audio, audio only (MP3) or video only, capped at 2160p/1080p/720p, or any yt-dlp format ID
- ✅ **Frame Extraction** - The frame at the preview position, or every frame, as PNG, TIFF or JPEG
- ✅ **Preview Player** - Native playback, with a frame-by-frame FFmpeg preview for formats the webview cannot play
- ✅ **Media Info** - Detailed metadata via FFprobe, copyable to the clipboard
- ✅ **Processing Queue** - Jobs run in order, can be cancelled, report speed and remaining time, and keep a log
- ✅ **First-Run Setup** - Detects FFmpeg, FFprobe and yt-dlp, and downloads the missing ones in one click
- ✅ **Cross-Platform** - macOS, Windows and Linux

## 🚀 Installation

### For Users (Installers)
Download the latest release from the [Releases](https://github.com/matth-blt/VidMix-app-electron/releases) page:
- **macOS**: `.dmg`
- **Windows**: `.exe` (NSIS, per-user install) or `.msi`
- **Linux**: `.deb`, `.rpm` or `AppImage`

On Linux, native playback in the preview uses GStreamer: install `gstreamer1.0-plugins-good` and `gstreamer1.0-libav` (the `.deb` recommends them). Without them, VidMix falls back to a frame-by-frame preview.

### For Developers

#### Prerequisites
- **Node.js 18+** and **npm**
- **Rust** (stable toolchain, via [rustup](https://rustup.rs/))
- The [Tauri system dependencies](https://v2.tauri.app/start/prerequisites/) of your platform. On Debian/Ubuntu:
  ```bash
  sudo apt install libwebkit2gtk-4.1-dev build-essential libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```

#### Setup
```bash
git clone https://github.com/matth-blt/VidMix-app-electron.git
cd VidMix-app-electron
npm install
npm run dev
```

## 📦 Project Structure

```
VidMix-app-electron/
├── src/                     # Frontend (plain HTML/CSS/ES modules, no bundler)
│   ├── index.html           # Main window
│   ├── setup.html           # First-run wizard
│   ├── css/                 # app.css, setup.css
│   └── js/
│       ├── app.js           # Entry point: navigation, window, drag and drop
│       ├── api.js           # Wrapper around the Tauri APIs
│       ├── i18n.js          # English and French strings
│       ├── source.js        # Source video, preview player, seeking
│       ├── encode.js        # Export settings
│       ├── frames.js        # Frame extraction
│       ├── info.js          # Media info
│       ├── download.js      # yt-dlp downloads
│       ├── queue.js         # Processing queue and log
│       ├── settings.js      # Tools dialog
│       └── setup.js         # First-run wizard
├── src-tauri/               # Rust backend
│   ├── src/
│   │   ├── lib.rs           # Windows, commands, startup
│   │   ├── binaries.rs      # FFmpeg/FFprobe/yt-dlp detection
│   │   ├── i18n.rs          # System language detection
│   │   ├── process.rs       # Streaming child processes, cancellation
│   │   ├── tasks.rs         # Encode, extract and download jobs
│   │   ├── media.rs         # FFprobe info and preview frames
│   │   ├── media_server.rs  # Loopback HTTP server for the preview player
│   │   └── installer.rs     # Binary downloads and extraction
│   ├── capabilities/        # Window permissions
│   ├── icons/               # icon.svg (macOS) and icon-square.svg (other sizes) are the sources
│   └── tauri.conf.json
└── package.json             # Tauri CLI scripts
```

## 🛠️ Available Scripts

| Command | Description |
|---------|-------------|
| `npm run dev` | Start in development mode |
| `npm run build` | Build the installers for the current platform |
| `npm test` | Run the Rust test suite |
| `npm run tauri -- <args>` | Any other Tauri CLI command |

## 🔧 Required Binaries

VidMix drives these tools:
- **FFmpeg** - Video encoding and frame extraction
- **FFprobe** - Media analysis
- **yt-dlp** - Downloading

A system install (Homebrew, apt, winget…) is used when found in the `PATH`; Homebrew and MacPorts prefixes are also searched on macOS. Otherwise the setup wizard or the Settings dialog downloads them into the app data folder. Binaries previously downloaded by the Electron version of VidMix are reused.

Videos can also be opened by dropping them on the window or by passing a path on the command line (`vidmix video.mp4`).

## 🤝 Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing`)
3. Commit changes (`git commit -m 'Add feature'`)
4. Push to branch (`git push origin feature/amazing`)
5. Open a Pull Request

## 📄 License

MIT License - see [LICENSE](LICENSE) for details.

## 🙏 Acknowledgments

- [FFmpeg](https://ffmpeg.org/) - Video processing
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) - Downloading
- [Tauri](https://tauri.app/) - Desktop framework
- [Enhancr](https://github.com/mafiosnik777/enhancr) - Original UI/UX inspiration
