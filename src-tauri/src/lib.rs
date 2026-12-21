mod binaries;
mod i18n;
mod installer;
mod media;
mod media_server;
mod process;
mod tasks;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::ipc::Response;
use tauri::window::Color;
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

use binaries::{Binaries, BinariesReport, Tool};
use i18n::text;
use media::MediaInfo;
use media_server::MediaServer;
use process::Jobs;

const BACKGROUND: Color = Color(16, 16, 16, 255);

/// Exposes the interface language to the page before any of its scripts runs.
fn language_script() -> String {
    format!("window.__VIDMIX_LANG__ = '{}';", i18n::lang())
}

fn open_main_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .initialization_script(language_script())
        .title("VidMix")
        .inner_size(1280.0, 820.0)
        .min_inner_size(900.0, 620.0)
        .background_color(BACKGROUND)
        .center();

    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(16.0, 18.0));

    #[cfg(not(target_os = "macos"))]
    let builder = builder.decorations(false);

    builder.build()
}

fn open_setup_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, "setup", WebviewUrl::App("setup.html".into()))
        .initialization_script(language_script())
        .title("VidMix")
        .inner_size(560.0, 540.0)
        .resizable(false)
        .decorations(false)
        .background_color(BACKGROUND)
        .center()
        .build()
}

/// Video passed on the command line ("Open with VidMix"), handed once to the main window.
#[derive(Default)]
struct InitialFile(Mutex<Option<PathBuf>>);

/// Directory where the former Electron build stored downloaded binaries.
fn legacy_bin_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .config_dir()
        .ok()
        .map(|dir| dir.join("vidmix").join("bin"))
}

#[tauri::command]
fn get_platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
fn check_binaries(binaries: tauri::State<'_, Binaries>) -> BinariesReport {
    binaries.report()
}

#[tauri::command]
fn get_bin_path(binaries: tauri::State<'_, Binaries>) -> String {
    binaries.local_dir().display().to_string()
}

#[tauri::command]
fn open_bin_folder(app: AppHandle) -> Result<(), String> {
    let dir = app.state::<Binaries>().local_dir().to_path_buf();
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|error| error.to_string())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenedMedia {
    #[serde(flatten)]
    info: MediaInfo,
    /// Loopback URL for native playback; absent when the media server could not start.
    stream_url: Option<String>,
}

/// Describes a video and shares it with the preview player.
#[tauri::command]
async fn open_media(app: AppHandle, path: PathBuf) -> Result<OpenedMedia, String> {
    let ffprobe = app.state::<Binaries>().path(Tool::Ffprobe)?;
    let info = media::probe(&ffprobe, &path).await?;
    if info.width.is_none() {
        return Err(text!(
            "Ce fichier ne contient pas de piste vidéo.",
            "This file has no video track."
        )
        .into());
    }
    let stream_url = match app.try_state::<MediaServer>() {
        Some(server) => Some(server.share(&path)?),
        None => None,
    };
    Ok(OpenedMedia { info, stream_url })
}

/// Renders one frame as JPEG bytes, for formats the webview cannot play.
#[tauri::command]
async fn preview_frame(app: AppHandle, path: PathBuf, at: f64) -> Result<Response, String> {
    let ffmpeg = app.state::<Binaries>().path(Tool::Ffmpeg)?;
    media::frame(&ffmpeg, &path, at).await.map(Response::new)
}

#[tauri::command]
fn initial_file(file: tauri::State<'_, InitialFile>) -> Option<PathBuf> {
    file.0
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take()
}

/// Replaces the setup window by the main window.
#[tauri::command]
fn launch_main_app(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    app.state::<Binaries>().refresh();
    if app.get_webview_window("main").is_none() {
        open_main_window(&app).map_err(|error| error.to_string())?;
    }
    window.close().map_err(|error| error.to_string())
}

/// Starts VidMix: the setup wizard when FFmpeg is missing, the main window otherwise.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Jobs::default())
        .manage(InitialFile(Mutex::new(
            std::env::args_os()
                .skip(1)
                .map(PathBuf::from)
                .find(|path| path.is_file()),
        )))
        .setup(|app| {
            let handle = app.handle();
            let local_dir = app.path().app_data_dir()?.join("bin");
            let binaries = Binaries::new(local_dir, legacy_bin_dir(handle));
            let needs_setup = binaries.needs_setup();
            app.manage(binaries);
            match MediaServer::start() {
                Ok(server) => {
                    app.manage(server);
                }
                Err(error) => eprintln!("[VidMix] Native playback unavailable: {error}"),
            }

            if needs_setup {
                open_setup_window(handle)?;
            } else {
                open_main_window(handle)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_platform,
            check_binaries,
            get_bin_path,
            open_bin_folder,
            open_media,
            preview_frame,
            launch_main_app,
            initial_file,
            tasks::encode_video,
            tasks::extract_frames,
            tasks::download_video,
            tasks::fetch_formats,
            tasks::cancel_task,
            installer::download_ytdlp,
            installer::download_ffmpeg,
        ])
        .build(tauri::generate_context!())
        .expect("error while building VidMix")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Jobs>().cancel();
            }
        });
}
