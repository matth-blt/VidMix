/**
 * Thin wrapper around the Tauri globals, so the rest of the front never touches `window.__TAURI__`.
 */

import { t } from './i18n.js';

const tauri = window.__TAURI__;
const { invoke } = tauri.core;
const appWindow = tauri.window.getCurrentWindow();

export const VIDEO_EXTENSIONS = ['mp4', 'mkv', 'mov', 'm4v', 'm2ts', 'mts', 'webm', 'avi', 'wmv', 'flv', 'mxf', 'ts'];

export const api = {
    platform: () => invoke('get_platform'),
    checkBinaries: () => invoke('check_binaries'),
    binPath: () => invoke('get_bin_path'),
    openBinFolder: () => invoke('open_bin_folder'),
    openMedia: (path) => invoke('open_media', { path }),
    encode: (request) => invoke('encode_video', { request }),
    extract: (request) => invoke('extract_frames', { request }),
    download: (request) => invoke('download_video', { request }),
    fetchFormats: (url) => invoke('fetch_formats', { url }),
    cancelTask: () => invoke('cancel_task'),
    downloadYtdlp: () => invoke('download_ytdlp'),
    downloadFfmpeg: () => invoke('download_ffmpeg'),
    launchMainApp: () => invoke('launch_main_app'),
    initialFile: () => invoke('initial_file'),
    appVersion: () => tauri.app.getVersion(),
    downloadDir: () => tauri.path.downloadDir(),

    /**
     * @param {string} path
     * @param {number} at - Position in seconds.
     * @returns {Promise<Blob>} JPEG preview of that frame.
     */
    previewFrame: async (path, at) => new Blob([await invoke('preview_frame', { path, at })], { type: 'image/jpeg' }),

    /** @returns {Promise<string|null>} Selected video, or null when cancelled. */
    pickVideo: () => tauri.dialog.open({ multiple: false, directory: false, filters: [{ name: t('source.videos'), extensions: VIDEO_EXTENSIONS }] }),

    /** @returns {Promise<string|null>} Selected folder, or null when cancelled. */
    pickFolder: () => tauri.dialog.open({ multiple: false, directory: true }),

    /**
     * @param {string} event - Event emitted by the Rust side.
     * @param {(payload: any) => void} callback
     * @returns {Promise<() => void>} Unlisten function.
     */
    on: (event, callback) => tauri.event.listen(event, (e) => callback(e.payload)),

    /**
     * @param {(payload: {type: string, paths?: string[]}) => void} callback - Receives enter/over/drop/leave events.
     */
    onFileDrop: (callback) => tauri.webview.getCurrentWebview().onDragDropEvent((e) => callback(e.payload)),

    /**
     * Mirrors the queue progress on the taskbar or dock icon, where the platform supports it.
     * @param {?number} percent - Null clears the indicator.
     */
    taskbarProgress: (percent) =>
        appWindow.setProgressBar(percent == null ? { status: 'none' } : { status: 'normal', progress: Math.round(percent) }).catch(() => {}),

    window: appWindow,
};

/**
 * @param {string} path
 * @returns {boolean} Whether the path looks like a video file.
 */
export function isVideo(path) {
    const extension = path.split('.').pop()?.toLowerCase();
    return VIDEO_EXTENSIONS.includes(extension);
}
